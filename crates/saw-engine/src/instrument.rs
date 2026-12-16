use std::f32::consts::TAU;

use crate::SequenceNote;
use crate::cycle::Cycle;
use crate::midi::{Control, Pedal, SUSTAIN_PEDAL};
use crate::route::Route;
use crate::stereo::Stereo;
use crate::synth::NoteKey;
use crate::transport::Transport;

pub const MOST_FRAMES_A_BLOCK: usize = 512;
const PEDAL_LET_GO: Control = Control { controller: SUSTAIN_PEDAL, value: 0 };
const PITCHES: usize = 128;
const HEARD_AFTER_A_RUN: usize = 2 * PITCHES;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteEvent {
    On { pitch: u8, velocity: u8 },
    Off { pitch: u8 },
    Control { controller: u8, value: u8 },
}

impl From<Control> for NoteEvent {
    fn from(control: Control) -> NoteEvent {
        NoteEvent::Control { controller: control.controller, value: control.value }
    }
}

pub trait Instrument: Send {
    fn hear(&mut self, event: NoteEvent);
    fn told(&mut self, _now: Transport) {}
    fn will_process(&mut self, _frames: usize) {}
    fn process(&mut self, out: &mut [Stereo]);
    fn reset(&mut self);
    fn latency_frames(&self) -> u32;
}

#[derive(Clone, Copy)]
struct Sine {
    phase: f32,
    step: f32,
    gain: f32,
}

pub struct SinePerNote {
    sines: [Option<Sine>; PITCHES],
    sample_rate: f32,
}

const A4_HZ: f32 = 440.0;
const A4_PITCH: f32 = 69.0;
const SEMITONES_AN_OCTAVE: f32 = 12.0;
const LOUDEST_SINE: f32 = 0.25;
const MOST_VELOCITY: f32 = 127.0;

impl SinePerNote {
    pub fn new(sample_rate: u32) -> Self {
        Self { sines: [None; PITCHES], sample_rate: sample_rate as f32 }
    }

    pub fn sounding(&self) -> usize {
        self.sines.iter().flatten().count()
    }

    fn sine_of(&self, pitch: u8, velocity: u8) -> Sine {
        let hz = A4_HZ * 2f32.powf((f32::from(pitch) - A4_PITCH) / SEMITONES_AN_OCTAVE);
        Sine { phase: 0.0, step: hz / self.sample_rate, gain: LOUDEST_SINE * f32::from(velocity) / MOST_VELOCITY }
    }

    fn next_sample(&mut self) -> f32 {
        let mut sum = 0.0;
        for sine in self.sines.iter_mut().flatten() {
            sum += (sine.phase * TAU).sin() * sine.gain;
            sine.phase = (sine.phase + sine.step).fract();
        }
        sum
    }
}

impl Instrument for SinePerNote {
    fn hear(&mut self, event: NoteEvent) {
        match event {
            NoteEvent::On { pitch, velocity } => {
                let sine = self.sine_of(pitch, velocity);
                if let Some(held) = self.sines.get_mut(usize::from(pitch)) {
                    *held = Some(sine);
                }
            }
            NoteEvent::Off { pitch } => {
                if let Some(held) = self.sines.get_mut(usize::from(pitch)) {
                    *held = None;
                }
            }
            NoteEvent::Control { .. } => {}
        }
    }

    fn process(&mut self, out: &mut [Stereo]) {
        for frame in out {
            *frame = Stereo::centred(self.next_sample());
        }
    }

    fn reset(&mut self) {
        self.sines = [None; PITCHES];
    }

    fn latency_frames(&self) -> u32 {
        0
    }
}

pub fn frames_of_the_next_run(position: u64, frames_left: usize, changes_at: impl IntoIterator<Item = u64>) -> usize {
    let until_a_change = changes_at.into_iter().map(|frame| frame.saturating_sub(position)).min().unwrap_or(u64::MAX);
    let most = frames_left.min(MOST_FRAMES_A_BLOCK);
    usize::try_from(until_a_change).map_or(most, |until| until.clamp(1, most.max(1)))
}

pub fn frames_of_the_engines_run(most: usize, left_in_each_run_past_the_first_frame: impl IntoIterator<Item = usize>) -> usize {
    left_in_each_run_past_the_first_frame.into_iter().min().map_or(most, |left| left.saturating_add(1)).min(most)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct HeldNote {
    key: NoteKey,
    heard_until: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sampled {
    Heard(Stereo),
    Owed(usize),
}

pub struct PlayedThrough {
    track: u32,
    route: Route,
    instrument: Box<dyn Instrument>,
    latency: u64,
    ahead_for_effects: u64,
    next_note: usize,
    held: [Option<HeldNote>; PITCHES],
    live: [bool; PITCHES],
    pedal_down: bool,
    rendered: [Stereo; MOST_FRAMES_A_BLOCK],
    run: usize,
    next: usize,
    unrendered: bool,
    heard_after_the_run: [NoteEvent; HEARD_AFTER_A_RUN],
    heard_after_the_run_count: usize,
}

impl PlayedThrough {
    pub fn new(track: u32, route: Route, instrument: Box<dyn Instrument>) -> Self {
        Self {
            track,
            route,
            latency: u64::from(instrument.latency_frames()),
            ahead_for_effects: 0,
            instrument,
            next_note: 0,
            held: [None; PITCHES],
            live: [false; PITCHES],
            pedal_down: false,
            rendered: [Stereo::SILENCE; MOST_FRAMES_A_BLOCK],
            run: 0,
            next: 0,
            unrendered: false,
            heard_after_the_run: [NoteEvent::Off { pitch: 0 }; HEARD_AFTER_A_RUN],
            heard_after_the_run_count: 0,
        }
    }

    pub fn plays(&self, track: u32) -> bool {
        self.track == track
    }

    pub fn swapped_for(&mut self, instrument: Box<dyn Instrument>) -> Box<dyn Instrument> {
        self.let_go_of_every_note();
        self.let_go_of_every_live_note();
        self.render_the_run_begun();
        self.instrument.reset();
        self.run_out();
        self.latency = u64::from(instrument.latency_frames());
        std::mem::replace(&mut self.instrument, instrument)
    }

    pub fn ahead_also_by(&mut self, effects_latency: u64) {
        self.ahead_for_effects = effects_latency;
    }

    fn lead(&self) -> u64 {
        self.latency + self.ahead_for_effects
    }

    pub fn handed_back(mut self) -> Box<dyn Instrument> {
        self.let_go_of_every_note();
        self.let_go_of_every_live_note();
        self.render_the_run_begun();
        self.instrument
    }

    pub fn placed_at(&mut self, next_note: usize) {
        self.next_note = next_note;
    }

    pub fn live_on(&mut self, pitch: u8, velocity: u8, route: Route) {
        let Some(live) = self.live.get_mut(usize::from(pitch)) else { return };
        self.route = route;
        if std::mem::replace(live, true) {
            self.hears(NoteEvent::Off { pitch });
        }
        self.hears(NoteEvent::On { pitch, velocity });
    }

    pub fn live_off(&mut self, pitch: u8) {
        let Some(live) = self.live.get_mut(usize::from(pitch)) else { return };
        if std::mem::replace(live, false) {
            self.hears(NoteEvent::Off { pitch });
        }
    }

    pub fn live_control(&mut self, control: Control) {
        if let Some(pedal) = control.pedal() {
            self.pedal_down = pedal == Pedal::Down;
        }
        self.hears(NoteEvent::from(control));
    }

    pub fn let_go_of_every_live_note(&mut self) {
        for (pitch, place) in (0..PITCHES).filter_map(|place| Some((u8::try_from(place).ok()?, place))) {
            if std::mem::replace(&mut self.live[place], false) {
                self.hears(NoteEvent::Off { pitch });
            }
        }
        if self.pedal_down {
            self.live_control(PEDAL_LET_GO);
        }
    }

    pub fn note_on(&mut self, key: NoteKey, velocity: u8, heard_until: u64, route: Route) {
        let Some(held) = self.held.get_mut(usize::from(key.pitch)) else { return };
        if held.is_some_and(|held| held.key == key) {
            return;
        }
        if held.replace(HeldNote { key, heard_until }).is_some() {
            self.hears(NoteEvent::Off { pitch: key.pitch });
        }
        self.route = route;
        self.hears(NoteEvent::On { pitch: key.pitch, velocity });
    }

    pub fn ends_held(&self) -> impl Iterator<Item = u64> + '_ {
        self.held.iter().flatten().map(|held| held.heard_until)
    }

    pub fn let_go_of_every_note(&mut self) {
        self.let_go_where(|_| true);
    }

    pub fn keep(&mut self, heard_until_of: impl Fn(NoteKey) -> Option<u64>, rerouted: impl Fn(Route, u32) -> Route) {
        self.route = rerouted(self.route, self.track);
        for place in 0..PITCHES {
            let Some(note) = self.held[place] else { continue };
            self.held[place] = heard_until_of(note.key).map(|heard_until| HeldNote { heard_until, ..note });
            if self.held[place].is_none() {
                self.hears(NoteEvent::Off { pitch: note.key.pitch });
            }
        }
    }

    pub fn run_out(&mut self) {
        self.next = self.run;
    }

    pub fn needs_a_run(&self) -> bool {
        self.next == self.run
    }

    pub fn let_go_of_the_notes_ended_by(&mut self, position: u64) {
        self.let_go_where(|held| held.heard_until <= position);
    }

    pub fn play_a_run_of(&mut self, notes: &[SequenceNote], now: Transport, cycle: Cycle, frames_left: usize) {
        let position = now.frame;
        self.hear_the_notes_reached_at(notes, cycle.heard_ahead(position, self.lead()));
        let frames = frames_of_the_next_run(position, frames_left, self.next_changes(notes).chain(cycle.next_change_after(position)));
        let lead = i64::try_from(self.lead()).unwrap_or(i64::MAX);
        self.begin_a_run(frames, now.moved_by(lead));
    }

    fn hear_the_notes_reached_at(&mut self, notes: &[SequenceNote], heard_ahead: u64) {
        self.let_go_of_the_notes_ended_by(heard_ahead);
        while let Some(note) = notes.get(self.next_note).copied().filter(|note| note.start_frame <= heard_ahead) {
            if note.key.track == self.track && note.heard_until > note.start_frame {
                self.note_on(note.key, note.velocity, note.heard_until, Route::Track(note.level_slot));
            }
            self.next_note += 1;
        }
    }

    fn next_changes<'a>(&'a self, notes: &[SequenceNote]) -> impl Iterator<Item = u64> + 'a {
        let next_start = notes.get(self.next_note).map(|note| note.start_frame);
        next_start.into_iter().chain(self.ends_held()).map(|frame| frame.saturating_sub(self.lead()))
    }

    pub fn begin_a_run(&mut self, frames: usize, now: Transport) {
        self.render_the_run_begun();
        self.run = frames.min(MOST_FRAMES_A_BLOCK);
        self.next = 0;
        self.unrendered = true;
        self.instrument.told(now);
        self.instrument.will_process(self.run);
    }

    pub fn render_the_run_begun(&mut self) {
        if std::mem::take(&mut self.unrendered) {
            self.instrument.process(&mut self.rendered[..self.run]);
        }
        for event in &self.heard_after_the_run[..std::mem::take(&mut self.heard_after_the_run_count)] {
            self.instrument.hear(*event);
        }
    }

    pub fn frames_left_in_its_run(&self) -> usize {
        self.run - self.next
    }

    pub fn next_sample(&mut self) -> (Route, Sampled) {
        let at = self.next;
        self.next = (self.next + 1).min(self.run);
        let sampled = if self.unrendered { Sampled::Owed(at) } else { Sampled::Heard(self.rendered(at)) };
        (self.route, sampled)
    }

    pub fn rendered(&self, at: usize) -> Stereo {
        self.rendered.get(at).copied().unwrap_or(Stereo::SILENCE)
    }

    fn hears(&mut self, event: NoteEvent) {
        match self.heard_after_the_run.get_mut(self.heard_after_the_run_count).filter(|_| self.unrendered) {
            Some(after_the_run) => {
                *after_the_run = event;
                self.heard_after_the_run_count += 1;
            }
            None => {
                self.render_the_run_begun();
                self.instrument.hear(event);
            }
        }
    }

    fn let_go_where(&mut self, ended: impl Fn(&HeldNote) -> bool) {
        for place in 0..PITCHES {
            if let Some(note) = self.held[place].filter(|note| ended(note)) {
                self.held[place] = None;
                self.hears(NoteEvent::Off { pitch: note.key.pitch });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RATE: u32 = 48_000;
    const A4: u8 = 69;
    const C5: u8 = 72;
    const LOUD: u8 = 127;

    fn played_in_blocks(sizes: &[usize]) -> Vec<Stereo> {
        let mut sines = SinePerNote::new(SAMPLE_RATE);
        sines.hear(NoteEvent::On { pitch: A4, velocity: LOUD });
        sines.hear(NoteEvent::On { pitch: C5, velocity: LOUD / 2 });
        let mut out = vec![Stereo::SILENCE; sizes.iter().sum()];
        let mut from = 0;
        for size in sizes {
            sines.process(&mut out[from..from + size]);
            from += size;
        }
        out
    }

    #[test]
    fn the_test_instrument_plays_the_same_frames_whatever_the_blocks_it_is_asked_for() {
        assert_eq!(played_in_blocks(&[512, 512]), played_in_blocks(&[128, 333, 1, 50, 512]));
    }

    #[test]
    fn the_test_instrument_sounds_a_sine_at_each_notes_pitch_and_velocity_until_its_note_off() {
        let mut sines = SinePerNote::new(SAMPLE_RATE);
        sines.hear(NoteEvent::On { pitch: A4, velocity: LOUD });
        let mut out = [Stereo::SILENCE; 200];
        sines.process(&mut out);
        let peak = out.iter().fold(0.0f32, |peak, frame| peak.max(frame.left.abs()));
        assert!(LOUDEST_SINE * 0.99 < peak && peak <= LOUDEST_SINE, "{peak}");
        let crossings = out.windows(2).filter(|pair| pair[0].left < 0.0 && pair[1].left >= 0.0).count();
        assert_eq!(crossings, 1, "200 frames at 48 kHz hold one rising crossing of 440 Hz");
        assert!(out.iter().all(|frame| frame.left == frame.right));
        sines.hear(NoteEvent::Off { pitch: A4 });
        sines.process(&mut out);
        assert!(out.iter().all(|frame| *frame == Stereo::SILENCE));
    }

    #[test]
    fn the_test_instrument_sounds_no_pitch_past_midis_highest() {
        let mut sines = SinePerNote::new(SAMPLE_RATE);
        sines.hear(NoteEvent::On { pitch: 128, velocity: LOUD });
        sines.hear(NoteEvent::On { pitch: u8::MAX, velocity: LOUD });
        assert_eq!(sines.sounding(), 0);
    }

    #[test]
    fn the_test_instrument_is_silent_after_a_reset() {
        let mut sines = SinePerNote::new(SAMPLE_RATE);
        sines.hear(NoteEvent::On { pitch: A4, velocity: LOUD });
        sines.reset();
        assert_eq!(sines.sounding(), 0);
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Called {
        Heard(NoteEvent),
        Told(Transport),
        Processed(usize),
        Reset,
    }

    const PLAYING: Transport = Transport { playing: true, frame: 900, tempo_bpm: 120.0, meter: saw_core::TimeSignature { numerator: 4, denominator: 4 }, looped: None };
    const STOPPED: Transport = Transport { playing: false, ..PLAYING };

    struct SaysWhatItIsCalled(std::sync::Arc<std::sync::Mutex<Vec<Called>>>);

    impl Instrument for SaysWhatItIsCalled {
        fn hear(&mut self, event: NoteEvent) {
            self.0.lock().unwrap().push(Called::Heard(event));
        }

        fn told(&mut self, now: Transport) {
            self.0.lock().unwrap().push(Called::Told(now));
        }

        fn process(&mut self, out: &mut [Stereo]) {
            self.0.lock().unwrap().push(Called::Processed(out.len()));
        }

        fn reset(&mut self) {
            self.0.lock().unwrap().push(Called::Reset);
        }

        fn latency_frames(&self) -> u32 {
            0
        }
    }

    const A_RUN: usize = 64;

    fn holding_a4_in_a_run_begun() -> (PlayedThrough, std::sync::Arc<std::sync::Mutex<Vec<Called>>>) {
        let called = std::sync::Arc::default();
        let mut through = PlayedThrough::new(0, Route::Track(0), Box::new(SaysWhatItIsCalled(std::sync::Arc::clone(&called))));
        through.note_on(NoteKey { track: 0, pitch: A4, start_tick: 0 }, LOUD, u64::MAX, Route::Track(0));
        through.begin_a_run(A_RUN, STOPPED);
        through.next_sample();
        called.lock().unwrap().clear();
        (through, called)
    }

    #[test]
    fn a_note_let_go_inside_a_run_begun_is_heard_only_once_the_run_is_rendered_and_after_it() {
        let (mut through, called) = holding_a4_in_a_run_begun();

        through.let_go_of_every_note();
        assert_eq!(*called.lock().unwrap(), [], "letting go does not wait for the run");
        assert_eq!(through.next_sample().1, Sampled::Owed(1));

        through.render_the_run_begun();
        assert_eq!(*called.lock().unwrap(), [Called::Processed(A_RUN), Called::Heard(NoteEvent::Off { pitch: A4 })]);
    }

    #[test]
    fn the_next_run_begins_only_once_the_last_is_rendered_and_what_it_held_is_heard() {
        let (mut through, called) = holding_a4_in_a_run_begun();
        through.let_go_of_every_note();

        through.begin_a_run(A_RUN, STOPPED);

        assert_eq!(*called.lock().unwrap(), [Called::Processed(A_RUN), Called::Heard(NoteEvent::Off { pitch: A4 }), Called::Told(STOPPED)]);
    }

    fn told_for_a_run_at(now: Transport, cycle: Cycle, ahead_for_effects: u64) -> Vec<Called> {
        let called = std::sync::Arc::default();
        let mut through = PlayedThrough::new(0, Route::Track(0), Box::new(SaysWhatItIsCalled(std::sync::Arc::clone(&called))));
        through.ahead_also_by(ahead_for_effects);
        through.play_a_run_of(&[], now, cycle, A_RUN);
        called.lock().unwrap().clone()
    }

    #[test]
    fn an_instrument_is_told_the_frame_its_notes_are_taken_from_before_it_hears_of_the_run() {
        assert_eq!(told_for_a_run_at(PLAYING, Cycle::OFF, 0), [Called::Told(PLAYING)]);
        assert_eq!(told_for_a_run_at(PLAYING, Cycle::OFF, 40), [Called::Told(Transport { frame: 940, ..PLAYING })]);
    }

    #[test]
    fn an_instrument_led_past_the_end_of_a_loop_is_told_the_frame_after_the_wrap() {
        let looped = Transport { looped: Cycle::between(100, 1_000).looped(), ..PLAYING };
        assert_eq!(told_for_a_run_at(looped, Cycle::between(100, 1_000), 150), [Called::Told(Transport { frame: 150, ..looped })]);
    }

    #[test]
    fn an_instrument_swapped_out_inside_a_run_renders_it_and_hears_what_it_held_before_it_is_reset() {
        let (mut through, called) = holding_a4_in_a_run_begun();

        through.swapped_for(Box::new(SinePerNote::new(SAMPLE_RATE)));

        assert_eq!(*called.lock().unwrap(), [Called::Processed(A_RUN), Called::Heard(NoteEvent::Off { pitch: A4 }), Called::Reset]);
    }

    #[test]
    fn an_instrument_handed_back_inside_a_run_has_rendered_it_and_heard_what_it_held() {
        let (through, called) = holding_a4_in_a_run_begun();

        drop(through.handed_back());

        assert_eq!(*called.lock().unwrap(), [Called::Processed(A_RUN), Called::Heard(NoteEvent::Off { pitch: A4 })]);
    }

    #[test]
    fn a_run_lasts_until_the_next_change_and_never_past_the_frames_left_or_the_largest_block() {
        assert_eq!(frames_of_the_next_run(1_000, 512, [1_100, 1_300]), 100);
        assert_eq!(frames_of_the_next_run(1_000, 50, [1_100]), 50);
        assert_eq!(frames_of_the_next_run(1_000, 4_096, []), MOST_FRAMES_A_BLOCK);
        assert_eq!(frames_of_the_next_run(1_000, 4_096, [u64::MAX]), MOST_FRAMES_A_BLOCK);
    }

    #[test]
    fn the_engines_run_holds_its_first_frame_and_ends_where_the_first_instruments_run_ends() {
        assert_eq!(frames_of_the_engines_run(512, [100, 40, 511]), 41);
        assert_eq!(frames_of_the_engines_run(512, [0, 300]), 1);
        assert_eq!(frames_of_the_engines_run(200, [511]), 200);
        assert_eq!(frames_of_the_engines_run(200, []), 200);
    }

    #[test]
    fn a_run_is_at_least_a_frame_when_a_change_is_due_now_or_already_past() {
        assert_eq!(frames_of_the_next_run(1_000, 512, [1_000]), 1);
        assert_eq!(frames_of_the_next_run(1_000, 512, [900]), 1);
    }
}
