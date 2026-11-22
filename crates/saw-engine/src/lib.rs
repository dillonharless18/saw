//! SAW audio engine: transport, scheduling, instruments and rendering.
//! The audio thread never locks, allocates, frees or touches the project model.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use rtrb::{Consumer, Producer, RingBuffer};
use saw_core::Project;

pub mod output;
mod synth;

use synth::PolySynth;

const COMMAND_QUEUE_CAPACITY: usize = 256;
const GARBAGE_QUEUE_CAPACITY: usize = 16;
/// Start/stop fade length; long enough to avoid clicks, short enough to feel instant.
const FADE_SECONDS: f32 = 0.02;

/// A note in sample frames, ready for the audio thread.
#[derive(Debug, Clone, Copy, PartialEq)]
struct SequenceNote {
    /// Where the note starts in musical time. With its pitch this names the
    /// note, whatever the tempo: a sounding voice is matched to it by these.
    start_tick: u64,
    start_frame: u64,
    end_frame: u64,
    pitch: u8,
    velocity: u8,
}

/// A render-ready snapshot of the project: notes in frames, sorted by start,
/// plus the loop region. Built on the UI side, never on the audio thread.
#[derive(Debug, Clone, PartialEq)]
pub struct Sequence {
    notes: Vec<SequenceNote>,
    loop_start: u64,
    loop_end: u64,
    /// How many frames one tick lasts at this sequence's tempo, so that a
    /// position can be carried over to a sequence at another tempo.
    frames_per_tick: f64,
}

impl Sequence {
    pub fn from_project(project: &Project, sample_rate: u32) -> Self {
        let frame = |tick| project.frame_at_tick(tick, sample_rate);
        let notes = project
            .timeline_notes()
            .iter()
            .map(|n| SequenceNote {
                start_tick: n.start_tick,
                start_frame: frame(n.start_tick),
                end_frame: frame(n.start_tick + n.duration_ticks),
                pitch: n.pitch,
                velocity: n.velocity,
            })
            .collect();
        let (loop_start, loop_end) = project.loop_range();
        Self {
            notes,
            loop_start: frame(loop_start),
            loop_end: frame(loop_end),
            frames_per_tick: project.frames_per_tick(sample_rate),
        }
    }

    fn empty() -> Self {
        Self {
            notes: Vec::new(),
            loop_start: 0,
            loop_end: u64::MAX,
            // Nothing has a place in an empty sequence; see `carried_from`.
            frames_per_tick: 0.0,
        }
    }

    /// The frame at which the note with this pitch and start tick ends, if
    /// the sequence has it.
    fn end_of(&self, pitch: u8, start_tick: u64) -> Option<u64> {
        // Notes are sorted by start frame, and so by start tick.
        let from = self.notes.partition_point(|n| n.start_tick < start_tick);
        self.notes[from..]
            .iter()
            .take_while(|n| n.start_tick == start_tick)
            .find(|n| n.pitch == pitch)
            .map(|n| n.end_frame)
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

/// Commands sent from the UI side to the audio thread.
enum Command {
    Play,
    Stop,
    Load(Box<Sequence>),
    /// Move the playhead to this frame.
    Seek(u64),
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
            let sample = if self.gain > 0.0 {
                self.next_sequence_sample() * self.gain
            } else {
                self.rewind_when_silent();
                0.0
            };
            frame.fill(sample);
        }
        self.playhead.store(self.position, Ordering::Relaxed);
        self.playhead_tick.store(self.sequence.tick_at(self.position), Ordering::Relaxed);
    }

    fn apply_pending_commands(&mut self) {
        while let Ok(command) = self.commands.pop() {
            match command {
                Command::Play => {
                    if !self.playing {
                        self.playing = true;
                        // Starting part-way through a note (after a seek) should sound it.
                        self.sound_the_new_sequence_now();
                    }
                }
                Command::Stop => self.playing = false,
                Command::Load(sequence) => {
                    let old = std::mem::replace(&mut self.sequence, sequence);
                    // A new tempo moves every frame: stay at the same bar and beat.
                    self.position = self.sequence.carried_from(&old, self.position);
                    self.cue = self.cue.map(|cue| self.sequence.carried_from(&old, cue));
                    if let Err(rtrb::PushError::Full(old)) = self.garbage.push(old) {
                        // Never free on the audio thread; leaking is the lesser evil.
                        std::mem::forget(old);
                    }
                    self.next_note = self.sequence.first_note_at_or_after(self.position);
                    self.sound_the_new_sequence_now();
                }
                Command::Seek(frame) => {
                    let frame = self.sequence.reachable(frame);
                    self.cue = Some(frame);
                    self.move_to(frame);
                    if self.playing {
                        self.sound_the_new_sequence_now();
                    }
                }
            }
        }
    }

    /// Make a freshly loaded sequence audible from this very frame, so a
    /// change (an edit, or flipping between an original and a proposal) is
    /// heard at once: notes that are no longer there are released, and notes
    /// that began earlier and are still running are started. A note in both
    /// the old and the new sequence plays on untouched. No allocation.
    fn sound_the_new_sequence_now(&mut self) {
        let (seq, position) = (&self.sequence, self.position);
        self.synth.retain(|pitch, start_tick| seq.end_of(pitch, start_tick));
        for note in &seq.notes[..self.next_note] {
            let running = note.start_frame < position && position < note.end_frame;
            if running && !self.synth.holds(note.pitch, note.start_tick) {
                self.synth.note_on(note.pitch, note.velocity, note.start_tick, note.end_frame);
            }
        }
    }

    /// Put the playhead at `frame`. What was sounding belongs to where it
    /// was, so it is released (not cut: no click).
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
        let seq = &self.sequence;
        while let Some(note) = seq.notes.get(self.next_note) {
            if note.start_frame > self.position {
                break;
            }
            // A note already held was carried over a tempo change that
            // landed the playhead exactly on its start: it is not struck again.
            if note.start_frame == self.position && !self.synth.holds(note.pitch, note.start_tick) {
                self.synth.note_on(note.pitch, note.velocity, note.start_tick, note.end_frame);
            }
            self.next_note += 1;
        }

        let sample = self.synth.next_sample(self.position);

        self.position += 1;
        if self.position >= seq.loop_end {
            self.position = seq.loop_start;
            self.next_note = seq.first_note_at_or_after(seq.loop_start);
            self.synth.release_all();
        }
        sample
    }

    /// Once fully stopped, return home so the next play begins there.
    fn rewind_when_silent(&mut self) {
        let home = self.home();
        if !self.playing && self.position != home {
            self.position = home;
            self.next_note = self.sequence.first_note_at_or_after(home);
            self.synth.reset();
        }
    }
}
