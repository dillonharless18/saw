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
    ALTO_SAX, BARITONE_SAX, BASS, BELL, BRASS, ELECTRIC_PIANO, FLUTE, LEAD, NoteKey, ORGAN, OneNoteSynth, PLUCK, Patch, PolySynth,
    STRINGS, SUB_BASS, SYNTH, TENOR_SAX, WARM_PAD,
};

const COMMAND_QUEUE_CAPACITY: usize = 256;
const HANDED_BACK_QUEUE_CAPACITY: usize = 16;
const FADE_SECONDS: f32 = 0.02;
const LEVEL_GLIDE_SECONDS: f32 = 0.01;
const LEVEL_SLOTS: usize = 64;
const LAST_SLOT: usize = LEVEL_SLOTS - 1;
const NOTHING_HAS_A_PLACE: f64 = 0.0;

#[derive(Debug, Clone, Copy, PartialEq)]
struct SequenceNote {
    key: NoteKey,
    level_slot: usize,
    played: Played,
    start_frame: u64,
    end_frame: u64,
    velocity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Played {
    Held(Patch),
    OneAtATime(Patch),
    Hit(Pad),
}

impl Played {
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
        Some(if sound.plays_one_note_at_a_time() { Played::OneAtATime(patch) } else { Played::Held(patch) })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sequence {
    notes: Vec<SequenceNote>,
    track_levels: Vec<(u32, f32)>,
    loop_start: u64,
    loop_end: u64,
    frames_per_tick: f64,
}

impl Sequence {
    pub fn from_project(project: &Project, sample_rate: u32) -> Self {
        let frame = |tick| project.frame_at_tick(tick, sample_rate);
        let track_levels: Vec<(u32, f32)> = project.track_levels().iter().map(|(id, level)| (id.0, *level)).collect();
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
            frames_per_tick: NOTHING_HAS_A_PLACE,
        }
    }

    fn has_no_places(&self) -> bool {
        self.frames_per_tick <= 0.0
    }

    fn place_of(&self, key: NoteKey) -> Option<(u64, usize, Patch)> {
        let first_starting_with_it = self.notes.partition_point(|n| n.key.start_tick < key.start_tick);
        self.notes[first_starting_with_it..]
            .iter()
            .take_while(|n| n.key.start_tick == key.start_tick)
            .filter(|n| n.key == key)
            .find_map(|n| match n.played {
                Played::Held(patch) | Played::OneAtATime(patch) => Some((n.end_frame, n.level_slot, patch)),
                Played::Hit(_) => None,
            })
    }

    fn level_for(&self, slot: usize) -> f32 {
        self.track_levels.get(slot).map_or(SILENT, |(_, level)| *level)
    }

    fn is_silent(&self, slot: usize) -> bool {
        self.level_for(slot) == SILENT
    }

    fn carried_from(&self, old: &Sequence, frame: u64) -> u64 {
        let same_tempo = old.frames_per_tick == self.frames_per_tick;
        if same_tempo || old.has_no_places() {
            return frame;
        }
        (frame as f64 / old.frames_per_tick * self.frames_per_tick).round() as u64
    }

    fn reachable(&self, frame: u64) -> u64 {
        if frame < self.loop_end { frame } else { self.loop_start }
    }

    fn tick_at(&self, frame: u64) -> u64 {
        if self.has_no_places() {
            return 0;
        }
        (frame as f64 / self.frames_per_tick).floor() as u64
    }

    fn first_note_at_or_after(&self, frame: u64) -> usize {
        self.notes.partition_point(|n| n.start_frame < frame)
    }
}

fn slot_among(track_levels: &[(u32, f32)], track: u32) -> Option<usize> {
    let place = track_levels.iter().position(|(id, _)| *id == track)?;
    Some(place.min(LAST_SLOT))
}

fn slots_of(track_levels: &[(u32, f32)]) -> HashMap<u32, usize> {
    let mut slots = HashMap::with_capacity(track_levels.len());
    for (place, (track, _)) in track_levels.iter().enumerate() {
        slots.entry(*track).or_insert(place.min(LAST_SLOT));
    }
    slots
}

const LEVEL_ARRIVED: f32 = 1e-5;
const SILENT: f32 = 0.0;

const AS_WRITTEN: [f32; LEVEL_SLOTS] = [1.0; LEVEL_SLOTS];
const AUDITION_SLOT: usize = 0;
const AUDITION: NoteKey = NoteKey {
    track: 0,
    pitch: 0,
    start_tick: 0,
};

enum Command {
    Play,
    Stop,
    Load(Box<Sequence>),
    Seek(u64),
    Audition(Pad, u8),
}

pub struct EngineHandle {
    commands: Producer<Command>,
    handed_back: Consumer<Box<Sequence>>,
    playhead: Arc<AtomicU64>,
    playhead_tick: Arc<AtomicU64>,
    asked_to_play: bool,
}

pub struct AudioProcessor {
    commands: Consumer<Command>,
    handed_back: Producer<Box<Sequence>>,
    playhead: Arc<AtomicU64>,
    playhead_tick: Arc<AtomicU64>,
    sequence: Box<Sequence>,
    next_note: usize,
    position: u64,
    cue: Option<u64>,
    synth: PolySynth,
    one_note: OneNoteSynth<LEVEL_SLOTS>,
    drums: DrumKit,
    auditioned: DrumKit,
    levels: [f32; LEVEL_SLOTS],
    levels_before: [f32; LEVEL_SLOTS],
    level_glide: f32,
    playing: bool,
    fade_gain: f32,
    fade_step: f32,
}

pub fn create_engine(sample_rate: u32) -> (EngineHandle, AudioProcessor) {
    let (command_tx, command_rx) = RingBuffer::new(COMMAND_QUEUE_CAPACITY);
    let (handed_back_tx, handed_back_rx) = RingBuffer::new(HANDED_BACK_QUEUE_CAPACITY);
    let playhead = Arc::new(AtomicU64::new(0));
    let playhead_tick = Arc::new(AtomicU64::new(0));
    (
        EngineHandle {
            commands: command_tx,
            handed_back: handed_back_rx,
            playhead: Arc::clone(&playhead),
            playhead_tick: Arc::clone(&playhead_tick),
            asked_to_play: false,
        },
        AudioProcessor {
            commands: command_rx,
            handed_back: handed_back_tx,
            playhead,
            playhead_tick,
            sequence: Box::new(Sequence::empty()),
            next_note: 0,
            position: 0,
            cue: None,
            synth: PolySynth::new(sample_rate),
            one_note: OneNoteSynth::new(sample_rate),
            drums: DrumKit::new(sample_rate),
            auditioned: DrumKit::new(sample_rate),
            levels: [0.0; LEVEL_SLOTS],
            levels_before: [0.0; LEVEL_SLOTS],
            level_glide: 1.0 - (-1.0 / (LEVEL_GLIDE_SECONDS * sample_rate as f32)).exp(),
            playing: false,
            fade_gain: 0.0,
            fade_step: 1.0 / (FADE_SECONDS * sample_rate as f32),
        },
    )
}

impl EngineHandle {
    pub fn play(&mut self) {
        self.asked_to_play = true;
        self.send(Command::Play);
    }

    pub fn stop(&mut self) {
        self.asked_to_play = false;
        self.send(Command::Stop);
    }

    pub fn toggle(&mut self) -> bool {
        if self.asked_to_play {
            self.stop();
        } else {
            self.play();
        }
        self.asked_to_play
    }

    pub fn load(&mut self, sequence: Sequence) {
        self.send(Command::Load(Box::new(sequence)));
    }

    pub fn seek(&mut self, frame: u64) {
        self.send(Command::Seek(frame));
    }

    pub fn audition(&mut self, pad: Pad, velocity: u8) {
        self.send(Command::Audition(pad, velocity));
    }

    pub fn playhead_frame(&self) -> u64 {
        self.playhead.load(Ordering::Relaxed)
    }

    pub fn playhead_tick(&self) -> u64 {
        self.playhead_tick.load(Ordering::Relaxed)
    }

    fn send(&mut self, command: Command) {
        self.free_what_the_audio_thread_handed_back();
        let _dropped_if_the_audio_thread_has_stalled = self.commands.push(command);
    }

    fn free_what_the_audio_thread_handed_back(&mut self) {
        while self.handed_back.pop().is_ok() {}
    }
}

impl AudioProcessor {
    pub fn process(&mut self, out: &mut [f32], channels: usize) {
        self.apply_pending_commands();

        for frame in out.chunks_mut(channels) {
            self.advance_fade();
            let music = if self.fade_gain > 0.0 {
                self.next_sequence_sample() * self.fade_gain
            } else {
                self.rewind_when_silent();
                0.0
            };
            let auditioned = self.auditioned.next_sample(&AS_WRITTEN);
            frame.fill(music + auditioned);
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
            Command::Audition(pad, velocity) => self.auditioned.strike(pad, AUDITION, AUDITION_SLOT, velocity),
            Command::Seek(frame) => self.seek(frame),
        }
    }

    fn play(&mut self) {
        if self.playing {
            return;
        }
        self.playing = true;
        if self.nothing_is_sounding() {
            self.settle_levels();
        }
        self.sound_the_new_sequence_now();
    }

    fn load(&mut self, sequence: Box<Sequence>) {
        let old = std::mem::replace(&mut self.sequence, sequence);
        self.carry_levels_over_from(&old);
        self.position = self.sequence.carried_from(&old, self.position);
        self.cue = self.cue.map(|cue| self.sequence.carried_from(&old, cue));
        self.hand_back_to_be_freed(old);
        self.next_note = self.sequence.first_note_at_or_after(self.position);
        self.sound_the_new_sequence_now();
    }

    fn hand_back_to_be_freed(&mut self, old: Box<Sequence>) {
        if let Err(rtrb::PushError::Full(old)) = self.handed_back.push(old) {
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

    fn sound_the_new_sequence_now(&mut self) {
        self.keep_what_is_still_there();
        self.start_the_notes_running_under_the_playhead();
    }

    fn keep_what_is_still_there(&mut self) {
        let seq = &self.sequence;
        self.synth.retain(
            |key| seq.place_of(key),
            |track| slot_among(&seq.track_levels, track),
            &self.levels_before,
        );
        self.one_note.retain(
            |key| seq.place_of(key),
            |track| slot_among(&seq.track_levels, track),
            &self.levels_before,
        );
        self.drums
            .retain(|track| slot_among(&seq.track_levels, track), &self.levels_before);
    }

    fn start_the_notes_running_under_the_playhead(&mut self) {
        let (seq, position) = (&self.sequence, self.position);
        let running = seq.notes[..self.next_note]
            .iter()
            .filter(|note| note.start_frame < position && position < note.end_frame);
        for note in running {
            match note.played {
                Played::Held(patch) if !self.synth.holds(note.key, patch) => {
                    self.synth.note_on(note.key, patch, note.level_slot, note.velocity, note.end_frame)
                }
                Played::OneAtATime(patch) => self.one_note.note_on(note.key, patch, note.level_slot, note.velocity, note.end_frame),
                Played::Held(_) | Played::Hit(_) => {}
            }
        }
    }

    fn carry_levels_over_from(&mut self, old: &Sequence) {
        let was = self.levels;
        self.levels_before = was;
        let nothing_sounding = self.nothing_is_sounding();
        for slot in 0..LEVEL_SLOTS {
            let target = self.sequence.level_for(slot);
            let before = self.sequence.track_levels.get(slot).and_then(|(track, _)| level_it_had(old, &was, *track));
            self.levels[slot] = if nothing_sounding { target } else { before.unwrap_or(target) };
        }
    }

    fn nothing_is_sounding(&self) -> bool {
        self.fade_gain == 0.0
    }

    fn settle_levels(&mut self) {
        for slot in 0..LEVEL_SLOTS {
            self.levels[slot] = self.sequence.level_for(slot);
        }
    }

    fn move_to(&mut self, frame: u64) {
        self.position = frame;
        self.next_note = self.sequence.first_note_at_or_after(frame);
        self.release_every_held_note();
    }

    fn release_every_held_note(&mut self) {
        self.synth.release_all();
        self.one_note.release_all();
    }

    fn home(&self) -> u64 {
        let seq = &self.sequence;
        self.cue.map_or(seq.loop_start, |cue| seq.reachable(cue))
    }

    fn advance_fade(&mut self) {
        let target = if self.playing { 1.0 } else { 0.0 };
        if self.fade_gain < target {
            self.fade_gain = (self.fade_gain + self.fade_step).min(target);
        } else if self.fade_gain > target {
            self.fade_gain = (self.fade_gain - self.fade_step).max(target);
        }
    }

    fn next_sequence_sample(&mut self) -> f32 {
        self.start_due_notes();
        self.glide_levels();
        let sample = self.synth.next_sample(self.position, &self.levels)
            + self.one_note.next_sample(self.position, &self.levels)
            + self.drums.next_sample(&self.levels);
        self.step_on_and_wrap_at_the_loop_end();
        sample
    }

    fn start_due_notes(&mut self) {
        while let Some(&note) = self.sequence.notes.get(self.next_note) {
            if note.start_frame > self.position {
                break;
            }
            if note.start_frame == self.position {
                self.start_note(note);
            }
            self.next_note += 1;
        }
    }

    fn start_note(&mut self, note: SequenceNote) {
        match note.played {
            Played::Hit(_) if self.sequence.is_silent(note.level_slot) => {}
            Played::Hit(pad) => self.drums.strike(pad, note.key, note.level_slot, note.velocity),
            Played::Held(patch) if self.synth.holds(note.key, patch) => {}
            Played::Held(patch) => self.synth.note_on(note.key, patch, note.level_slot, note.velocity, note.end_frame),
            Played::OneAtATime(patch) => self.one_note.note_on(note.key, patch, note.level_slot, note.velocity, note.end_frame),
        }
    }

    fn glide_levels(&mut self) {
        let seq = &self.sequence;
        let slots = seq.track_levels.len().min(LEVEL_SLOTS);
        for (slot, level) in self.levels[..slots].iter_mut().enumerate() {
            *level = glided(*level, seq.level_for(slot), self.level_glide);
        }
    }

    fn step_on_and_wrap_at_the_loop_end(&mut self) {
        self.position += 1;
        if self.position >= self.sequence.loop_end {
            self.position = self.sequence.loop_start;
            self.next_note = self.sequence.first_note_at_or_after(self.sequence.loop_start);
            self.release_every_held_note();
        }
    }

    fn rewind_when_silent(&mut self) {
        let home = self.home();
        if !self.playing && self.position != home {
            self.position = home;
            self.next_note = self.sequence.first_note_at_or_after(home);
            self.synth.reset();
            self.one_note.reset();
            self.drums.reset();
        }
    }
}

fn level_it_had(old: &Sequence, was: &[f32; LEVEL_SLOTS], track: u32) -> Option<f32> {
    let old_slot = old.track_levels.iter().position(|(id, _)| *id == track)?;
    (old_slot < LEVEL_SLOTS).then(|| was[old_slot])
}

fn glided(level: f32, target: f32, glide: f32) -> f32 {
    let apart = target - level;
    if apart.abs() < LEVEL_ARRIVED { target } else { level + apart * glide }
}

#[cfg(test)]
mod tests {
    use super::*;
    use saw_core::{PADS, SOUNDS};

    #[test]
    fn every_sound_the_core_lists_is_played_with_a_voice_or_a_pad() {
        for sound in SOUNDS {
            let pitch = if sound == Sound::DrumKit { Pad::Kick.pitch() } else { 60 };
            assert!(Played::of(sound, pitch).is_some(), "{sound:?}");
        }
        for pad in PADS {
            assert_eq!(Played::of(Sound::DrumKit, pad.pitch()), Some(Played::Hit(pad)));
        }
    }

    #[test]
    fn a_drum_tracks_note_on_no_pad_is_left_out() {
        assert_eq!(Played::of(Sound::DrumKit, Pad::Kick.pitch() - 1), None);
        assert_eq!(Played::of(Sound::DrumKit, Pad::OpenHat.pitch() + 1), None);
    }

    #[test]
    fn a_level_glides_by_its_share_of_the_way_and_arrives_once_nearer_than_the_threshold() {
        assert_eq!(glided(1.0, 0.0, 0.25), 0.75);
        assert_eq!(glided(LEVEL_ARRIVED, 0.0, 0.25), LEVEL_ARRIVED * 0.75);
        assert_eq!(glided(LEVEL_ARRIVED / 2.0, 0.0, 0.25), 0.0);
    }

    #[test]
    fn every_track_beyond_the_last_level_slot_shares_it() {
        let track_levels: Vec<(u32, f32)> = (0..LEVEL_SLOTS as u32 + 3).map(|id| (id + 10, 1.0)).collect();
        let slots = slots_of(&track_levels);
        assert_eq!(slot_among(&track_levels, 10), Some(0));
        assert_eq!(slot_among(&track_levels, 10 + LEVEL_SLOTS as u32 + 2), Some(LAST_SLOT));
        assert_eq!(slots[&(10 + LEVEL_SLOTS as u32 + 2)], LAST_SLOT);
        assert_eq!(slot_among(&track_levels, 3), None);
    }

    fn at(frames_per_tick: f64) -> Sequence {
        Sequence { frames_per_tick, loop_start: 100, loop_end: 1_000, ..Sequence::empty() }
    }

    #[test]
    fn a_frame_is_carried_to_the_same_tick_at_a_new_tempo_and_kept_from_an_empty_sequence() {
        assert_eq!(at(50.0).carried_from(&at(25.0), 1_000), 2_000);
        assert_eq!(at(25.0).carried_from(&at(25.0), 1_001), 1_001);
        assert_eq!(at(50.0).carried_from(&Sequence::empty(), 1_001), 1_001);
    }

    #[test]
    fn an_empty_sequence_puts_every_frame_at_tick_zero() {
        assert_eq!(Sequence::empty().tick_at(123_456), 0);
        assert_eq!(at(25.0).tick_at(1_249), 49);
    }

    #[test]
    fn a_frame_at_or_past_the_loops_end_is_reached_at_its_start() {
        assert_eq!(at(25.0).reachable(999), 999);
        assert_eq!(at(25.0).reachable(1_000), 100);
        assert_eq!(at(25.0).reachable(10), 10);
    }
}
