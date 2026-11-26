//! SAW audio engine: transport, scheduling, instruments and rendering.
//! The audio thread never locks, allocates, frees or touches the project model.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use rtrb::{Consumer, Producer, RingBuffer};
use saw_core::{Pad, Project, Sound};

mod drums;
pub mod output;
mod synth;

use drums::DrumKit;
use synth::{
    ALTO_SAX, BARITONE_SAX, BASS, BELL, BRASS, ELECTRIC_PIANO, FLUTE, LEAD, NoteKey, ORGAN, PLUCK, Patch, PolySynth, STRINGS,
    SUB_BASS, SYNTH, TENOR_SAX, WARM_PAD,
};

const COMMAND_QUEUE_CAPACITY: usize = 256;
const GARBAGE_QUEUE_CAPACITY: usize = 16;
/// Start/stop fade length; long enough to avoid clicks, short enough to feel instant.
const FADE_SECONDS: f32 = 0.02;
/// How long a track's level takes to get most of the way to a new one: a
/// mute or a move of a fader is eased in, not switched.
const LEVEL_GLIDE_SECONDS: f32 = 0.01;
/// The most tracks that each have a level of their own. Any beyond share
/// the last one: fixed, so that the audio thread never allocates.
const LEVEL_SLOTS: usize = 64;

/// A note in sample frames, ready for the audio thread.
#[derive(Debug, Clone, Copy, PartialEq)]
struct SequenceNote {
    /// What names the note, whatever the tempo: a sounding voice is matched to it by this.
    key: NoteKey,
    /// Which of the sequence's track levels is its track's.
    level_slot: usize,
    /// What it is played with: its track's sound.
    played: Played,
    start_frame: u64,
    end_frame: u64,
    velocity: u8,
}

/// What a note is played with.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Played {
    /// A voice in this sound, held for the note's length.
    Held(Patch),
    /// The drum kit: a hit on this pad.
    Hit(Pad),
}

impl Played {
    /// What a note of `pitch` on a track playing `sound` is played with:
    /// `None` for a note on a drum track that is on no pad (from a file
    /// made by hand), which is left out. Every sound the core lists has its
    /// voice here.
    fn of(sound: Sound, pitch: u8) -> Option<Played> {
        let patch = match sound {
            Sound::DrumKit => return Pad::at_pitch(pitch).map(Played::Hit),
            Sound::Synth => SYNTH,
            Sound::Bass => BASS,
            Sound::SubBass => SUB_BASS,
            Sound::ElectricPiano => ELECTRIC_PIANO,
            Sound::Organ => ORGAN,
            Sound::Bell => BELL,
            Sound::WarmPad => WARM_PAD,
            Sound::Strings => STRINGS,
            Sound::Pluck => PLUCK,
            Sound::Lead => LEAD,
            Sound::Brass => BRASS,
            Sound::Flute => FLUTE,
            Sound::AltoSax => ALTO_SAX,
            Sound::TenorSax => TENOR_SAX,
            Sound::BaritoneSax => BARITONE_SAX,
        };
        Some(Played::Held(patch))
    }
}

/// A render-ready snapshot of the project: notes in frames, sorted by start,
/// plus the loop region. Built on the UI side, never on the audio thread.
#[derive(Debug, Clone, PartialEq)]
pub struct Sequence {
    notes: Vec<SequenceNote>,
    /// Each track (by its id) with how loud it is to play: 1 as written, 0
    /// silent. A track's place here is its level slot.
    track_levels: Vec<(u32, f32)>,
    loop_start: u64,
    loop_end: u64,
    /// How many frames one tick lasts at this sequence's tempo, so that a
    /// position can be carried over to a sequence at another tempo.
    frames_per_tick: f64,
}

impl Sequence {
    pub fn from_project(project: &Project, sample_rate: u32) -> Self {
        let frame = |tick| project.frame_at_tick(tick, sample_rate);
        let track_levels: Vec<(u32, f32)> = project.track_levels().iter().map(|(id, level)| (id.0, *level)).collect();
        // Every note's track is in the list: the levels are of the same project.
        let slots = slots_of(&track_levels);
        let slot_of = |track: u32| slots.get(&track).copied().unwrap_or(0);
        let notes = project
            .timeline_notes()
            .iter()
            .filter_map(|n| Some((n, Played::of(n.sound, n.pitch)?)))
            .map(|(n, played)| SequenceNote {
                key: NoteKey {
                    track: n.track.0,
                    pitch: n.pitch,
                    start_tick: n.start_tick,
                },
                level_slot: slot_of(n.track.0),
                played,
                start_frame: frame(n.start_tick),
                end_frame: frame(n.start_tick.saturating_add(n.duration_ticks)),
                velocity: n.velocity,
            })
            .collect();
        let (loop_start, loop_end) = project.loop_range();
        Self {
            notes,
            track_levels,
            loop_start: frame(loop_start),
            loop_end: frame(loop_end),
            frames_per_tick: project.frames_per_tick(sample_rate),
        }
    }

    fn empty() -> Self {
        Self {
            notes: Vec::new(),
            track_levels: Vec::new(),
            loop_start: 0,
            loop_end: u64::MAX,
            // Nothing has a place in an empty sequence; see `carried_from`.
            frames_per_tick: 0.0,
        }
    }

    /// The frame at which the held note `key` ends, its track's level slot and its sound, if the sequence has it.
    fn place_of(&self, key: NoteKey) -> Option<(u64, usize, Patch)> {
        // Notes are sorted by start frame, and so by start tick.
        let from = self.notes.partition_point(|n| n.key.start_tick < key.start_tick);
        self.notes[from..]
            .iter()
            .take_while(|n| n.key.start_tick == key.start_tick)
            .filter(|n| n.key == key)
            .find_map(|n| match n.played {
                Played::Held(patch) => Some((n.end_frame, n.level_slot, patch)),
                Played::Hit(_) => None,
            })
    }

    /// The level each slot is to reach: its track's, or silence for a slot no track has.
    fn level_for(&self, slot: usize) -> f32 {
        self.track_levels.get(slot).map_or(0.0, |(_, level)| *level)
    }

    /// The frame in this sequence at the same musical position as `frame`
    /// was in `old`: the same frame unless the tempo differs.
    fn carried_from(&self, old: &Sequence, frame: u64) -> u64 {
        let same_tempo = old.frames_per_tick == self.frames_per_tick;
        if same_tempo || old.frames_per_tick <= 0.0 {
            return frame;
        }
        (frame as f64 / old.frames_per_tick * self.frames_per_tick).round() as u64
    }

    /// Where the playhead goes when asked for `frame`: there, unless that is
    /// at or past the loop's end, where playback could only wrap at once, so
    /// it goes to the loop's start instead. Before the loop is fine: playback
    /// runs on into it.
    fn reachable(&self, frame: u64) -> u64 {
        if frame < self.loop_end { frame } else { self.loop_start }
    }

    /// The tick `frame` falls in (0 in an empty sequence, where nothing has a place).
    fn tick_at(&self, frame: u64) -> u64 {
        if self.frames_per_tick <= 0.0 {
            return 0;
        }
        (frame as f64 / self.frames_per_tick).floor() as u64
    }

    /// Index of the first note starting at or after `frame`.
    fn first_note_at_or_after(&self, frame: u64) -> usize {
        self.notes.partition_point(|n| n.start_frame < frame)
    }
}

/// The level slot of `track` among `track_levels`: its place in the list,
/// or the last slot for any track beyond the slots there are. `None` for a
/// track that is not in the list.
fn slot_among(track_levels: &[(u32, f32)], track: u32) -> Option<usize> {
    let place = track_levels.iter().position(|(id, _)| *id == track)?;
    Some(place.min(LEVEL_SLOTS - 1))
}

fn slots_of(track_levels: &[(u32, f32)]) -> HashMap<u32, usize> {
    let mut slots = HashMap::with_capacity(track_levels.len());
    for (place, (track, _)) in track_levels.iter().enumerate() {
        slots.entry(*track).or_insert(place.min(LEVEL_SLOTS - 1));
    }
    slots
}

/// Nearer than this to the level it is going to, a level is put there: so
/// that a muted track arrives at silence, and is not left a hair above it
/// being multiplied in for ever.
const LEVEL_ARRIVED: f32 = 1e-5;

/// The levels a pad struck by itself is heard at: every one as written.
const AS_WRITTEN: [f32; LEVEL_SLOTS] = [1.0; LEVEL_SLOTS];
/// What a pad struck by itself is struck for: no note of the music's.
const AUDITION: NoteKey = NoteKey {
    track: 0,
    pitch: 0,
    start_tick: 0,
};

/// Commands sent from the UI side to the audio thread.
enum Command {
    Play,
    Stop,
    Load(Box<Sequence>),
    /// Move the playhead to this frame.
    Seek(u64),
    /// Strike this pad by itself, this hard: to hear what it is.
    Audition(Pad, u8),
}

/// Held by the UI side; sends commands to the audio thread.
pub struct EngineHandle {
    commands: Producer<Command>,
    /// Sequences the audio thread has finished with, freed here instead.
    garbage: Consumer<Box<Sequence>>,
    playhead: Arc<AtomicU64>,
    playhead_tick: Arc<AtomicU64>,
    /// The transport state this handle last requested.
    playing: bool,
}

/// Owned by the audio thread; renders one block per driver callback.
pub struct AudioProcessor {
    commands: Consumer<Command>,
    garbage: Producer<Box<Sequence>>,
    playhead: Arc<AtomicU64>,
    /// The playhead in ticks, by the tempo of the sequence being played.
    playhead_tick: Arc<AtomicU64>,
    sequence: Box<Sequence>,
    next_note: usize,
    position: u64,
    /// Where the playhead was last put: playback starts here and returns
    /// here when stopped. `None` means the loop start.
    cue: Option<u64>,
    synth: PolySynth,
    drums: DrumKit,
    /// A kit apart from the music's, for pads struck by themselves to be
    /// heard: it sounds whether or not the transport is playing.
    auditioned: DrumKit,
    /// How loud each track is being played right now, by level slot: on
    /// its way to the level the sequence asks for.
    levels: [f32; LEVEL_SLOTS],
    /// The levels as they stood before the sequence last changed, by the
    /// slots of the sequence before: what a note dies away at if its track
    /// went with that change.
    levels_before: [f32; LEVEL_SLOTS],
    /// How much of the way to its target a level goes each sample.
    level_glide: f32,
    playing: bool,
    /// Current fade gain in 0..=1, ramping toward 1 while playing and 0 when stopped.
    gain: f32,
    gain_step: f32,
}

/// Create a connected handle/processor pair for the given sample rate.
pub fn create_engine(sample_rate: u32) -> (EngineHandle, AudioProcessor) {
    let (command_tx, command_rx) = RingBuffer::new(COMMAND_QUEUE_CAPACITY);
    let (garbage_tx, garbage_rx) = RingBuffer::new(GARBAGE_QUEUE_CAPACITY);
    let playhead = Arc::new(AtomicU64::new(0));
    let playhead_tick = Arc::new(AtomicU64::new(0));
    (
        EngineHandle {
            commands: command_tx,
            garbage: garbage_rx,
            playhead: Arc::clone(&playhead),
            playhead_tick: Arc::clone(&playhead_tick),
            playing: false,
        },
        AudioProcessor {
            commands: command_rx,
            garbage: garbage_tx,
            playhead,
            playhead_tick,
            sequence: Box::new(Sequence::empty()),
            next_note: 0,
            position: 0,
            cue: None,
            synth: PolySynth::new(sample_rate),
            drums: DrumKit::new(sample_rate),
            auditioned: DrumKit::new(sample_rate),
            levels: [0.0; LEVEL_SLOTS],
            levels_before: [0.0; LEVEL_SLOTS],
            level_glide: 1.0 - (-1.0 / (LEVEL_GLIDE_SECONDS * sample_rate as f32)).exp(),
            playing: false,
            gain: 0.0,
            gain_step: 1.0 / (FADE_SECONDS * sample_rate as f32),
        },
    )
}

impl EngineHandle {
    pub fn play(&mut self) {
        self.playing = true;
        self.send(Command::Play);
    }

    pub fn stop(&mut self) {
        self.playing = false;
        self.send(Command::Stop);
    }

    /// Start if stopped, stop if playing; returns whether it is now playing.
    pub fn toggle(&mut self) -> bool {
        if self.playing {
            self.stop();
        } else {
            self.play();
        }
        self.playing
    }

    /// Replace what the engine plays. Takes effect at the next audio block,
    /// and is heard from there: notes no longer present fade out, and notes
    /// already under way in the new sequence fade in.
    pub fn load(&mut self, sequence: Sequence) {
        self.send(Command::Load(Box::new(sequence)));
    }

    /// Move the playhead to `frame` (or to the loop's start, if `frame` is
    /// at or past the loop's end). While playing, playback carries on from there; while
    /// stopped, that is where it will start. Either way it is also where the
    /// playhead returns on stop.
    pub fn seek(&mut self, frame: u64) {
        self.send(Command::Seek(frame));
    }

    /// Strike `pad` by itself, to hear what it is: at once, whether or not
    /// the transport is playing, and at full level whatever any track's
    /// fader or mute. The music is left as it is.
    pub fn audition(&mut self, pad: Pad, velocity: u8) {
        self.send(Command::Audition(pad, velocity));
    }

    /// The frame the engine has rendered up to, within the loop.
    pub fn playhead_frame(&self) -> u64 {
        self.playhead.load(Ordering::Relaxed)
    }

    /// The tick the engine has rendered up to. Read this, not a conversion
    /// of `playhead_frame`, to say where the playhead is in the music: the
    /// engine takes up a new tempo a moment after it is loaded, and until
    /// then its frames are still counted in the old one.
    pub fn playhead_tick(&self) -> u64 {
        self.playhead_tick.load(Ordering::Relaxed)
    }

    fn send(&mut self, command: Command) {
        while self.garbage.pop().is_ok() {}
        // A full queue means the audio thread has stalled; dropping a
        // command is preferable to blocking the UI.
        let _ = self.commands.push(command);
    }
}

impl AudioProcessor {
    /// Fill `out` (interleaved, `channels` per frame) with the next block.
    pub fn process(&mut self, out: &mut [f32], channels: usize) {
        self.apply_pending_commands();

        for frame in out.chunks_mut(channels) {
            self.advance_fade();
            let music = if self.gain > 0.0 {
                self.next_sequence_sample() * self.gain
            } else {
                self.rewind_when_silent();
                0.0
            };
            // A pad struck by itself is heard over the music, or over silence.
            frame.fill(music + self.auditioned.next_sample(&AS_WRITTEN));
        }
        self.playhead.store(self.position, Ordering::Relaxed);
        self.playhead_tick.store(self.sequence.tick_at(self.position), Ordering::Relaxed);
    }

    fn apply_pending_commands(&mut self) {
        while let Ok(command) = self.commands.pop() {
            self.apply(command);
        }
    }

    fn apply(&mut self, command: Command) {
        match command {
            Command::Play => self.play(),
            Command::Stop => self.playing = false,
            Command::Load(sequence) => self.load(sequence),
            Command::Audition(pad, velocity) => self.auditioned.strike(pad, AUDITION, 0, velocity),
            Command::Seek(frame) => self.seek(frame),
        }
    }

    fn play(&mut self) {
        if self.playing {
            return;
        }
        self.playing = true;
        // From silence there is nothing to ease: every track starts at its level.
        if self.gain == 0.0 {
            self.settle_levels();
        }
        // Starting part-way through a note (after a seek) should sound it.
        self.sound_the_new_sequence_now();
    }

    fn load(&mut self, sequence: Box<Sequence>) {
        let old = std::mem::replace(&mut self.sequence, sequence);
        self.carry_levels_over_from(&old);
        // A new tempo moves every frame: stay at the same bar and beat.
        self.position = self.sequence.carried_from(&old, self.position);
        self.cue = self.cue.map(|cue| self.sequence.carried_from(&old, cue));
        self.hand_back_to_be_freed(old);
        self.next_note = self.sequence.first_note_at_or_after(self.position);
        self.sound_the_new_sequence_now();
    }

    fn hand_back_to_be_freed(&mut self, old: Box<Sequence>) {
        if let Err(rtrb::PushError::Full(old)) = self.garbage.push(old) {
            // Never free on the audio thread; leaking is the lesser evil.
            std::mem::forget(old);
        }
    }

    fn seek(&mut self, frame: u64) {
        let frame = self.sequence.reachable(frame);
        self.cue = Some(frame);
        self.move_to(frame);
        if self.playing {
            self.sound_the_new_sequence_now();
        }
    }

    /// Make a freshly loaded sequence audible from this very frame, so a
    /// change (an edit, or flipping between an original and a proposal) is
    /// heard at once: notes that are no longer there are released, and notes
    /// that began earlier and are still running are started. A note in both
    /// the old and the new sequence plays on untouched. A drum hit is
    /// neither: one that is ringing rings on, and one already past is past.
    /// No allocation.
    fn sound_the_new_sequence_now(&mut self) {
        let (seq, position) = (&self.sequence, self.position);
        self.synth.retain(
            |key| seq.place_of(key),
            |track| slot_among(&seq.track_levels, track),
            &self.levels_before,
        );
        self.drums
            .retain(|track| slot_among(&seq.track_levels, track), &self.levels_before);
        for note in &seq.notes[..self.next_note] {
            let Played::Held(patch) = note.played else { continue };
            let running = note.start_frame < position && position < note.end_frame;
            if running && !self.synth.holds(note.key, patch) {
                self.synth.note_on(note.key, patch, note.level_slot, note.velocity, note.end_frame);
            }
        }
    }

    /// A new sequence has just replaced `old`: give each of its tracks the
    /// level that track was playing at, in the slot it now has, so that the
    /// level glides on from there. A track that is new starts at its own
    /// level; and with nothing sounding, every track does (there is nothing
    /// to ease). No allocation.
    fn carry_levels_over_from(&mut self, old: &Sequence) {
        let was = self.levels;
        self.levels_before = was;
        let silent = self.gain == 0.0;
        for slot in 0..LEVEL_SLOTS {
            let target = self.sequence.level_for(slot);
            let before = self.sequence.track_levels.get(slot).and_then(|(track, _)| {
                let old_slot = old.track_levels.iter().position(|(id, _)| id == track)?;
                (old_slot < LEVEL_SLOTS).then(|| was[old_slot])
            });
            self.levels[slot] = if silent { target } else { before.unwrap_or(target) };
        }
    }

    /// Put every track at the level the sequence asks for, at once.
    fn settle_levels(&mut self) {
        for slot in 0..LEVEL_SLOTS {
            self.levels[slot] = self.sequence.level_for(slot);
        }
    }

    /// Put the playhead at `frame`. What was sounding belongs to where it
    /// was, so it is released (not cut: no click). Drum hits ring out.
    fn move_to(&mut self, frame: u64) {
        self.position = frame;
        self.next_note = self.sequence.first_note_at_or_after(frame);
        self.synth.release_all();
    }

    /// Where playback starts from and returns to: the cue if one was set
    /// and playback from it still reaches the loop, otherwise the loop start.
    fn home(&self) -> u64 {
        let seq = &self.sequence;
        self.cue.map_or(seq.loop_start, |cue| seq.reachable(cue))
    }

    /// Move the fade gain one sample toward 1 (playing) or 0 (stopped).
    fn advance_fade(&mut self) {
        let target = if self.playing { 1.0 } else { 0.0 };
        if self.gain < target {
            self.gain = (self.gain + self.gain_step).min(target);
        } else if self.gain > target {
            self.gain = (self.gain - self.gain_step).max(target);
        }
    }

    /// The sound source: trigger due notes, render the synth, advance the
    /// transport and wrap at the loop end.
    fn next_sequence_sample(&mut self) -> f32 {
        self.start_due_notes();
        self.glide_levels();
        let sample = self.synth.next_sample(self.position, &self.levels) + self.drums.next_sample(&self.levels);
        self.advance_position();
        sample
    }

    fn start_due_notes(&mut self) {
        while let Some(&note) = self.sequence.notes.get(self.next_note) {
            if note.start_frame > self.position {
                break;
            }
            if note.start_frame == self.position {
                self.start(note);
            }
            self.next_note += 1;
        }
    }

    fn start(&mut self, note: SequenceNote) {
        match note.played {
            // A silent track's hits are not struck: they would take the places of hits that are heard.
            Played::Hit(_) if self.sequence.level_for(note.level_slot) == 0.0 => {}
            Played::Hit(pad) => self.drums.strike(pad, note.key, note.level_slot, note.velocity),
            // A note already held was carried over a tempo change that
            // landed the playhead exactly on its start: it is not struck again.
            Played::Held(patch) if self.synth.holds(note.key, patch) => {}
            Played::Held(patch) => self.synth.note_on(note.key, patch, note.level_slot, note.velocity, note.end_frame),
        }
    }

    fn glide_levels(&mut self) {
        let seq = &self.sequence;
        let slots = seq.track_levels.len().min(LEVEL_SLOTS);
        for (slot, level) in self.levels[..slots].iter_mut().enumerate() {
            *level = glided(*level, seq.level_for(slot), self.level_glide);
        }
    }

    fn advance_position(&mut self) {
        self.position += 1;
        if self.position >= self.sequence.loop_end {
            self.position = self.sequence.loop_start;
            self.next_note = self.sequence.first_note_at_or_after(self.sequence.loop_start);
            // The synth's notes end with the loop; the kit's hits ring out over its start.
            self.synth.release_all();
        }
    }

    /// Once fully stopped, return home so the next play begins there.
    fn rewind_when_silent(&mut self) {
        let home = self.home();
        if !self.playing && self.position != home {
            self.position = home;
            self.next_note = self.sequence.first_note_at_or_after(home);
            self.synth.reset();
            self.drums.reset();
        }
    }
}

fn glided(level: f32, target: f32, glide: f32) -> f32 {
    let apart = target - level;
    if apart.abs() < LEVEL_ARRIVED { target } else { level + apart * glide }
}
