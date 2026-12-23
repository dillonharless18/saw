use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use saw_core::{Clip, Command, Note, Output, Project, Sound, TimeSignature, TrackId, TrackSetting};

use crate::each_track_on_its_own_strip::{
    BEAT, C4, E4, FIRST, Frame, HALF_A_SECOND, LOUD, PAST_THE_FADE_IN, ROUNDING, SAMPLE_RATE, SECOND, TURNED_DOWN, apart, frames,
    on_two_channels, peak, sequence_of,
};
use crate::effect::{Effect, ScaledAndRaised};
use crate::midi::KeyEvent;
use crate::pan::{Pan, PanLaw};
use crate::stereo::Stereo;
use crate::{AudioProcessor, EngineHandle, Instrument, LiveKeys, NoteEvent, SinePerNote, create_engine};

pub(super) const TWO_BARS: u64 = 8 * BEAT;
const FRAMES_A_BEAT: usize = SAMPLE_RATE as usize / 2;
const A_SECOND: usize = SAMPLE_RATE as usize;
const TOWARDS_THE_RIGHT: f32 = 0.5;
const AFTER_THE_FADE_OUT: usize = SAMPLE_RATE as usize / 10;
const BLOCK_FRAMES: usize = 512;
pub(super) const A_FEW_FRAMES: usize = 100;

pub(super) fn project_playing(notes: Vec<Note>, loop_end: u64) -> (Project, TrackId) {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.set_loop(0, loop_end);
    let clip = p.add_clip(Clip::midi(TWO_BARS, notes));
    let track = p.add_track_playing("Track", Sound::Synth);
    p.place_clip(track, clip, 0);
    (p, track)
}

#[derive(Clone, Default)]
pub(super) struct WhatItHeard {
    events: Arc<Mutex<Vec<NoteEvent>>>,
    sounding: Arc<AtomicUsize>,
}

impl WhatItHeard {
    pub(super) fn events(&self) -> Vec<NoteEvent> {
        self.events.lock().unwrap().clone()
    }

    fn sounding(&self) -> usize {
        self.sounding.load(Ordering::Relaxed)
    }
}

struct Overheard {
    sines: SinePerNote,
    heard: WhatItHeard,
}

impl Overheard {
    fn count_what_sounds(&self) {
        self.heard.sounding.store(self.sines.sounding(), Ordering::Relaxed);
    }
}

impl Instrument for Overheard {
    fn hear(&mut self, at: usize, event: NoteEvent) {
        self.heard.events.lock().unwrap().push(event);
        self.sines.hear(at, event);
        self.count_what_sounds();
    }

    fn process(&mut self, out: &mut [Stereo]) {
        self.sines.process(out);
        self.count_what_sounds();
    }

    fn reset(&mut self) {
        self.sines.reset();
        self.count_what_sounds();
    }

    fn latency_frames(&self) -> u32 {
        self.sines.latency_frames()
    }
}

fn played_through_sines(p: &Project, track: TrackId, pan: Pan) -> (EngineHandle, AudioProcessor) {
    played_through(p, track, pan, Box::new(SinePerNote::new(SAMPLE_RATE)))
}

fn played_through_what_hears(p: &Project, track: TrackId) -> (EngineHandle, AudioProcessor, WhatItHeard) {
    let heard = WhatItHeard::default();
    let overheard = Overheard { sines: SinePerNote::new(SAMPLE_RATE), heard: heard.clone() };
    let (handle, processor) = played_through(p, track, Pan::CENTRE, Box::new(overheard));
    (handle, processor, heard)
}

fn played_through(p: &Project, track: TrackId, pan: Pan, instrument: Box<dyn Instrument>) -> (EngineHandle, AudioProcessor) {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.play_through(track, instrument);
    handle.load(sequence_of(p).panned(track, pan));
    handle.play();
    processor.apply_pending_commands();
    (handle, processor)
}

fn sines_alone(events: &[NoteEvent], count: usize) -> Vec<Stereo> {
    let mut sines = SinePerNote::new(SAMPLE_RATE);
    events.iter().for_each(|event| sines.hear(0, *event));
    let mut out = vec![Stereo::SILENCE; count];
    sines.process(&mut out);
    out
}

pub(super) fn strip(frames: &[Frame]) -> impl Iterator<Item = Stereo> + '_ {
    frames.iter().map(|frame| frame.strips[FIRST])
}

fn a_long_c4() -> Vec<Note> {
    vec![Note::new(C4, 0, TWO_BARS, LOUD)]
}

#[test]
fn a_track_played_through_an_instrument_sounds_its_notes_in_its_own_strip_at_its_level_and_pan() {
    let (mut p, track) = project_playing(a_long_c4(), TWO_BARS);
    p.set_track_setting(track, TrackSetting::Volume(TURNED_DOWN)).unwrap();
    let pan = Pan::new(TOWARDS_THE_RIGHT);
    let (_handle, mut processor) = played_through_sines(&p, track, pan);

    let played = frames(&mut processor, HALF_A_SECOND);

    assert!(processor.sources.synth.is_silent() && processor.sources.one_note.is_silent(), "the built-in sound is not played");
    let level = processor.sequence.level_for(FIRST, 0);
    assert!(0.0 < level && level < 1.0, "the track's fader is turned down");
    let gains = PanLaw::ConstantPower.gains(pan) * level;
    let alone = sines_alone(&[NoteEvent::On { pitch: C4, velocity: LOUD }], HALF_A_SECOND);
    assert!(peak(alone.iter().copied()) > 0.1);
    for (at, (frame, sine)) in played.iter().zip(&alone).enumerate().skip(PAST_THE_FADE_IN) {
        let expected = *sine * gains;
        assert!((frame.strips[FIRST].left - expected.left).abs() <= ROUNDING, "left at frame {at}");
        assert!((frame.strips[FIRST].right - expected.right).abs() <= ROUNDING, "right at frame {at}");
        assert_eq!(frame.strips[SECOND], Stereo::SILENCE);
        assert_eq!(frame.out, frame.strips[FIRST], "frame {at} is the strip alone");
    }
}

fn three_notes_starting_and_ending_inside_blocks() -> Vec<Note> {
    vec![Note::new(C4, 0, TWO_BARS, LOUD), Note::new(E4, BEAT / 2 + 7, BEAT, LOUD), Note::new(E4 + 3, BEAT + 1, BEAT / 3, LOUD / 2)]
}

#[test]
fn an_instrument_played_in_blocks_sounds_each_note_on_the_frame_it_does_played_frame_by_frame() {
    let (p, track) = project_playing(three_notes_starting_and_ending_inside_blocks(), BEAT * 3 + 11);
    let by_frame = frames(&mut played_through_sines(&p, track, Pan::CENTRE).1, 2 * A_SECOND);
    let mut in_blocks = played_through_sines(&p, track, Pan::CENTRE).1;
    let by_block: Vec<Stereo> = (0..2 * A_SECOND / BLOCK_FRAMES).flat_map(|_| on_two_channels(&mut in_blocks, BLOCK_FRAMES)).collect();

    assert!(peak(by_block.iter().copied()) > 0.1);
    for (at, (frame, block)) in by_frame.iter().zip(&by_block).enumerate() {
        assert_eq!(frame.out, *block, "frame {at}");
    }
}

#[test]
fn an_instrument_note_ends_at_its_note_off() {
    let (p, track) = project_playing(vec![Note::new(C4, 0, BEAT, LOUD)], TWO_BARS);
    let played = frames(&mut played_through_sines(&p, track, Pan::CENTRE).1, A_SECOND);

    assert!(peak(strip(&played[PAST_THE_FADE_IN..FRAMES_A_BEAT])) > 0.1);
    assert_eq!(peak(strip(&played[FRAMES_A_BEAT..])), 0.0);
}

#[test]
fn the_cycle_wrap_ends_an_instrument_note_held_past_the_cycles_end_until_it_starts_again() {
    let (p, track) = project_playing(vec![Note::new(E4, BEAT / 2, TWO_BARS, LOUD)], BEAT);
    let played = frames(&mut played_through_sines(&p, track, Pan::CENTRE).1, 2 * FRAMES_A_BEAT);
    let half = FRAMES_A_BEAT / 2;

    assert_eq!(peak(strip(&played[..half])), 0.0, "before the note");
    assert!(peak(strip(&played[half..FRAMES_A_BEAT])) > 0.1, "the note");
    assert_eq!(peak(strip(&played[FRAMES_A_BEAT..FRAMES_A_BEAT + half])), 0.0, "after the wrap, before the note again");
    assert!(peak(strip(&played[FRAMES_A_BEAT + half..])) > 0.1, "the note again");
}

#[test]
fn stop_ends_an_instrument_tracks_notes_as_it_ends_the_synths() {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.set_loop(0, TWO_BARS);
    let tracks = [Sound::Synth, Sound::Synth].map(|sound| {
        let clip = p.add_clip(Clip::midi(TWO_BARS, a_long_c4()));
        let track = p.add_track_playing("Track", sound);
        p.place_clip(track, clip, 0);
        track
    });
    let (mut handle, mut processor, heard) = played_through_what_hears(&p, tracks[SECOND]);
    let before = frames(&mut processor, HALF_A_SECOND);
    assert!(before[PAST_THE_FADE_IN..].iter().all(|frame| frame.strips[FIRST] != Stereo::SILENCE && frame.strips[SECOND] != Stereo::SILENCE));
    assert_eq!(heard.sounding(), 1);

    handle.stop();
    processor.apply_pending_commands();
    let after = frames(&mut processor, AFTER_THE_FADE_OUT);

    assert!(after[AFTER_THE_FADE_OUT / 2..].iter().all(|frame| frame.out == Stereo::SILENCE));
    assert!(processor.sources.synth.is_silent(), "the synth holds nothing");
    assert_eq!(heard.sounding(), 0, "the instrument sounds nothing");
}

#[test]
fn a_note_starting_on_a_pitch_already_held_lets_the_held_one_go_first() {
    let overlapping = vec![Note::new(C4, 0, BEAT, LOUD), Note::new(C4, BEAT / 2, BEAT, LOUD)];
    let (p, track) = project_playing(overlapping, TWO_BARS);
    let (_handle, mut processor, heard) = played_through_what_hears(&p, track);
    frames(&mut processor, 2 * A_SECOND);

    let on = NoteEvent::On { pitch: C4, velocity: LOUD };
    let off = NoteEvent::Off { pitch: C4 };
    assert_eq!(heard.events(), vec![on, off, on, off]);
}

#[test]
fn a_track_given_a_second_instrument_while_playing_plays_the_note_held_through_the_new_one_and_hands_the_old_one_back() {
    let (p, track) = project_playing(a_long_c4(), TWO_BARS);
    let (mut handle, mut processor) = played_through_sines(&p, track, Pan::CENTRE);
    frames(&mut processor, PAST_THE_FADE_IN);

    handle.play_through(track, Box::new(SinePerNote::new(SAMPLE_RATE)));
    processor.apply_pending_commands();

    assert_eq!(processor.instruments.len(), 1);
    assert!(handle.handed_back.instruments.pop().is_ok(), "the old instrument is handed back to be freed");
    assert_eq!(processor.instruments[0].ends_held().count(), 1, "the new instrument holds the note under the playhead");
    assert!(peak(strip(&frames(&mut processor, A_FEW_FRAMES))) > 0.0);
}

struct LateBy {
    sines: SinePerNote,
    line: VecDeque<Stereo>,
}

impl LateBy {
    fn frames(latency: usize, sample_rate: u32) -> Self {
        Self { sines: SinePerNote::new(sample_rate), line: VecDeque::from(vec![Stereo::SILENCE; latency]) }
    }
}

impl Instrument for LateBy {
    fn hear(&mut self, at: usize, event: NoteEvent) {
        self.sines.hear(at, event);
    }

    fn process(&mut self, out: &mut [Stereo]) {
        self.sines.process(out);
        for frame in out {
            self.line.push_back(*frame);
            *frame = self.line.pop_front().unwrap_or(Stereo::SILENCE);
        }
    }

    fn reset(&mut self) {
        self.sines.reset();
        self.line.iter_mut().for_each(|frame| *frame = Stereo::SILENCE);
    }

    fn latency_frames(&self) -> u32 {
        self.line.len() as u32
    }
}

const A_PLUGINS_LATENCY: usize = 300;

fn notes_after_the_first_beat() -> Vec<Note> {
    vec![Note::new(C4, BEAT, BEAT, LOUD), Note::new(E4, BEAT + BEAT / 3 + 5, BEAT / 2, LOUD), Note::new(C4, 2 * BEAT + 1, BEAT, LOUD / 2)]
}

fn played_in_blocks(p: &Project, track: TrackId, instrument: Box<dyn Instrument>, count: usize) -> Vec<Stereo> {
    let mut processor = played_through(p, track, Pan::CENTRE, instrument).1;
    (0..count / BLOCK_FRAMES).flat_map(|_| on_two_channels(&mut processor, BLOCK_FRAMES)).collect()
}

#[test]
fn an_instrument_reporting_latency_is_sent_its_notes_early_so_they_sound_on_the_frames_they_would_with_none() {
    let (p, track) = project_playing(notes_after_the_first_beat(), TWO_BARS);

    let late = played_in_blocks(&p, track, Box::new(LateBy::frames(A_PLUGINS_LATENCY, SAMPLE_RATE)), 3 * FRAMES_A_BEAT);
    let on_time = played_in_blocks(&p, track, Box::new(SinePerNote::new(SAMPLE_RATE)), 3 * FRAMES_A_BEAT);

    assert!(peak(on_time.iter().copied()) > 0.1);
    for (at, (late, on_time)) in late.iter().zip(&on_time).enumerate() {
        assert!((late.left - on_time.left).abs() <= ROUNDING && (late.right - on_time.right).abs() <= ROUNDING, "frame {at}");
    }
}

#[test]
fn an_offline_render_makes_up_for_an_instruments_latency_too() {
    let (p, track) = project_playing(notes_after_the_first_beat(), TWO_BARS);

    let late = crate::render_to_the_end_through(&p, &[], crate::PlayingThrough::instruments(vec![(track, Box::new(LateBy::frames(A_PLUGINS_LATENCY, crate::RENDER_SAMPLE_RATE)))]));
    let on_time = crate::render_to_the_end_through(&p, &[], crate::PlayingThrough::instruments(vec![(track, Box::new(SinePerNote::new(crate::RENDER_SAMPLE_RATE)))]));

    assert!(peak(on_time.frames.iter().copied()) > 0.1);
    assert_eq!(late.frames.len(), on_time.frames.len());
    for (at, (late, on_time)) in late.frames.iter().zip(&on_time.frames).enumerate() {
        assert!((late.left - on_time.left).abs() <= ROUNDING && (late.right - on_time.right).abs() <= ROUNDING, "frame {at}");
    }
}

#[test]
fn a_cycle_wrap_never_sends_an_instrument_early_a_note_from_past_the_cycles_end() {
    let past_the_end = vec![Note::new(C4, BEAT, BEAT, LOUD)];
    let (p, track) = project_playing(past_the_end, BEAT);
    let (_handle, mut processor, heard) = played_through_what_hears_late(&p, track);

    frames(&mut processor, 3 * FRAMES_A_BEAT);

    assert_eq!(heard.events(), Vec::new());
}

fn played_through_what_hears_late(p: &Project, track: TrackId) -> (EngineHandle, AudioProcessor, WhatItHeard) {
    let heard = WhatItHeard::default();
    let overheard = Overheard { sines: SinePerNote::new(SAMPLE_RATE), heard: heard.clone() };
    let (handle, processor) = played_through(p, track, Pan::CENTRE, Box::new(Reporting { latency: A_PLUGINS_LATENCY as u32, inner: overheard }));
    (handle, processor, heard)
}

struct Reporting<I> {
    latency: u32,
    inner: I,
}

impl<I: Instrument> Instrument for Reporting<I> {
    fn hear(&mut self, at: usize, event: NoteEvent) {
        self.inner.hear(at, event);
    }

    fn process(&mut self, out: &mut [Stereo]) {
        self.inner.process(out);
    }

    fn reset(&mut self) {
        self.inner.reset();
    }

    fn latency_frames(&self) -> u32 {
        self.latency
    }
}

pub(super) fn overhearing() -> (Box<dyn Instrument>, WhatItHeard) {
    let heard = WhatItHeard::default();
    (Box::new(Overheard { sines: SinePerNote::new(SAMPLE_RATE), heard: heard.clone() }), heard)
}

pub(super) fn stopped_and_played_through_what_hears(p: &Project, track: TrackId) -> (EngineHandle, AudioProcessor, WhatItHeard, LiveKeys) {
    let (overheard, heard) = overhearing();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.play_through(track, overheard);
    handle.load(sequence_of(p));
    let keys = handle.take_live_keys().expect("the live keys");
    processor.apply_pending_commands();
    (handle, processor, heard, keys)
}

#[test]
fn a_live_key_on_a_track_played_through_an_instrument_plays_the_instrument_while_stopped_and_not_the_built_in_sound() {
    let (p, track) = project_playing(Vec::new(), TWO_BARS);
    let (_handle, mut processor, heard, mut keys) = stopped_and_played_through_what_hears(&p, track);
    let on = NoteEvent::On { pitch: C4, velocity: LOUD };

    keys.key(track, KeyEvent::Down { pitch: C4, velocity: LOUD });
    processor.apply_pending_commands();
    let held = frames(&mut processor, A_FEW_FRAMES);

    assert_eq!(heard.events(), vec![on]);
    assert!(processor.live.is_silent(), "the built-in sound is not played");
    assert!(peak(strip(&held)) > 0.0, "the instrument sounds while stopped");

    keys.key(track, KeyEvent::Up { pitch: C4 });
    processor.apply_pending_commands();
    let let_go = frames(&mut processor, A_FEW_FRAMES);

    assert_eq!(heard.events(), vec![on, NoteEvent::Off { pitch: C4 }]);
    assert_eq!(peak(strip(&let_go[1..])), 0.0);
}

#[test]
fn all_keys_up_lets_go_of_every_live_note_on_an_instrument() {
    let (p, track) = project_playing(Vec::new(), TWO_BARS);
    let (_handle, mut processor, heard, mut keys) = stopped_and_played_through_what_hears(&p, track);
    keys.key(track, KeyEvent::Down { pitch: C4, velocity: LOUD });
    keys.key(track, KeyEvent::Down { pitch: E4, velocity: LOUD });
    processor.apply_pending_commands();
    frames(&mut processor, A_FEW_FRAMES);
    assert_eq!(heard.sounding(), 2);

    keys.all_keys_up();
    processor.apply_pending_commands();
    frames(&mut processor, A_FEW_FRAMES);

    assert_eq!(heard.sounding(), 0);
}

#[test]
fn a_live_note_held_on_an_instrument_is_not_cut_when_playback_stops_and_rewinds() {
    let (p, track) = project_playing(Vec::new(), TWO_BARS);
    let (mut handle, mut processor, heard, mut keys) = stopped_and_played_through_what_hears(&p, track);
    handle.play();
    processor.apply_pending_commands();
    frames(&mut processor, HALF_A_SECOND);
    keys.key(track, KeyEvent::Down { pitch: C4, velocity: LOUD });
    processor.apply_pending_commands();

    handle.stop();
    processor.apply_pending_commands();
    frames(&mut processor, AFTER_THE_FADE_OUT);

    assert_eq!(heard.events(), vec![NoteEvent::On { pitch: C4, velocity: LOUD }]);
    assert_eq!(heard.sounding(), 1);
}

#[test]
fn a_track_let_go_of_its_instrument_plays_its_built_in_sound_again_and_hands_the_instrument_back() {
    let (p, track) = project_playing(a_long_c4(), TWO_BARS);
    let (mut handle, mut processor) = played_through_sines(&p, track, Pan::CENTRE);
    frames(&mut processor, PAST_THE_FADE_IN);
    assert!(processor.sources.synth.is_silent());

    handle.play_built_in(track);
    processor.apply_pending_commands();

    assert!(processor.instruments.is_empty());
    assert!(handle.handed_back.instruments.pop().is_ok(), "the instrument is handed back to be freed");
    frames(&mut processor, A_FEW_FRAMES);
    assert!(!processor.sources.synth.is_silent(), "the built-in sound takes up the note under the playhead");
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Told {
    WillProcess(usize, usize),
    Processed(usize, usize),
}

struct TellsWhatItIsTold {
    which: usize,
    told: Arc<Mutex<Vec<Told>>>,
}

impl Instrument for TellsWhatItIsTold {
    fn hear(&mut self, _at: usize, _event: NoteEvent) {}

    fn will_process(&mut self, frames: usize) {
        self.told.lock().unwrap().push(Told::WillProcess(self.which, frames));
    }

    fn process(&mut self, out: &mut [Stereo]) {
        self.told.lock().unwrap().push(Told::Processed(self.which, out.len()));
    }

    fn reset(&mut self) {}

    fn latency_frames(&self) -> u32 {
        0
    }
}

fn first_runs_told(playing: bool) -> Vec<Told> {
    let (mut p, first) = project_playing(a_long_c4(), TWO_BARS);
    let second = p.add_track_playing("Second", Sound::Synth);
    let told = Arc::new(Mutex::new(Vec::new()));
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    for (which, track) in [first, second].into_iter().enumerate() {
        handle.play_through(track, Box::new(TellsWhatItIsTold { which, told: Arc::clone(&told) }));
    }
    handle.load(sequence_of(&p));
    if playing {
        handle.play();
    }
    on_two_channels(&mut processor, BLOCK_FRAMES);
    let told = told.lock().unwrap();
    told.iter().copied().take(4).collect()
}

fn as_processed(told: Told) -> Told {
    match told {
        Told::WillProcess(which, frames) | Told::Processed(which, frames) => Told::Processed(which, frames),
    }
}

#[test]
fn every_instrument_is_told_its_run_before_any_is_asked_to_process_it() {
    for playing in [true, false] {
        let told = first_runs_told(playing);
        assert!(matches!(told[..2], [Told::WillProcess(0, _), Told::WillProcess(1, _)]), "playing {playing}: {told:?}");
        assert_eq!(told[2..], told[..2].iter().copied().map(as_processed).collect::<Vec<_>>()[..], "playing {playing}: each processes the run it was told of");
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    InstrumentProcessed,
    EffectTold,
    EffectProcessed,
}

type AskedLog = Arc<Mutex<Vec<Asked>>>;

struct InstrumentAsked {
    asked: AskedLog,
}

impl Instrument for InstrumentAsked {
    fn hear(&mut self, _at: usize, _event: NoteEvent) {}

    fn process(&mut self, _out: &mut [Stereo]) {
        self.asked.lock().unwrap().push(Asked::InstrumentProcessed);
    }

    fn reset(&mut self) {}

    fn latency_frames(&self) -> u32 {
        0
    }
}

struct EffectAsked {
    asked: AskedLog,
}

impl Effect for EffectAsked {
    fn will_process(&mut self, _audio: &[Stereo]) {
        self.asked.lock().unwrap().push(Asked::EffectTold);
    }

    fn process(&mut self, _audio: &mut [Stereo]) {
        self.asked.lock().unwrap().push(Asked::EffectProcessed);
    }

    fn reset(&mut self) {}

    fn latency_frames(&self) -> u32 {
        0
    }
}

fn asked_in_the_first_callback(effect_on_the_instruments_track: bool) -> Vec<Asked> {
    let (mut p, instrument_track) = project_playing(a_long_c4(), TWO_BARS);
    let other_track = p.add_track_playing("Other", Sound::Synth);
    let asked = AskedLog::default();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.play_through(instrument_track, Box::new(InstrumentAsked { asked: Arc::clone(&asked) }));
    let effect_track = if effect_on_the_instruments_track { instrument_track } else { other_track };
    handle.put_effects_on(effect_track, vec![Box::new(EffectAsked { asked: Arc::clone(&asked) })]);
    handle.load(sequence_of(&p));
    handle.play();
    on_two_channels(&mut processor, BLOCK_FRAMES);
    let asked = asked.lock().unwrap();
    asked.iter().copied().take(2).collect()
}

#[test]
fn an_effect_on_a_track_with_no_instrument_is_told_its_run_before_an_instrument_on_another_track_is_asked_to_process() {
    assert_eq!(asked_in_the_first_callback(false), [Asked::EffectTold, Asked::InstrumentProcessed]);
}

const THE_MOST_INSTRUMENTS_BESIDE_AN_EFFECT_TRACK: usize = crate::INSTRUMENTS_AT_ONCE - 1;
const CALLBACKS_PAST_TWO_CYCLE_WRAPS: [usize; 7] = [700, 512, 33, 1500, 512, 1024, 512];
const PASSES_OF_THOSE_CALLBACKS: usize = 32;

fn asked_over_two_cycle_wraps(instruments: usize) -> (Vec<Asked>, usize) {
    let (mut p, first) = project_playing(three_notes_starting_and_ending_inside_blocks(), BEAT * 3 + 11);
    let clip = p.add_clip(Clip::midi(TWO_BARS, three_notes_starting_and_ending_inside_blocks()));
    let others: Vec<_> = (1..instruments as u64).map(|nth| (nth, p.add_track_playing("Another", Sound::Synth))).collect();
    for &(nth, track) in &others {
        p.place_clip(track, clip, nth * 13);
    }
    let effect_track = p.add_track_playing("Effect", Sound::Synth);
    let asked = AskedLog::default();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    for track in std::iter::once(first).chain(others.iter().map(|&(_, track)| track)) {
        handle.play_through(track, Box::new(InstrumentAsked { asked: Arc::clone(&asked) }));
    }
    handle.put_effects_on(effect_track, vec![Box::new(EffectAsked { asked: Arc::clone(&asked) })]);
    handle.load(sequence_of(&p));
    handle.play();
    let mut callbacks = 0;
    for _ in 0..PASSES_OF_THOSE_CALLBACKS {
        for callback in CALLBACKS_PAST_TWO_CYCLE_WRAPS {
            on_two_channels(&mut processor, callback);
            callbacks += 1;
        }
    }
    let asked = asked.lock().unwrap().clone();
    (asked, callbacks)
}

fn instruments_processed_with_no_effect_run_told(asked: &[Asked]) -> usize {
    let mut told = 0_usize;
    let mut processed_untold = 0;
    for asked in asked {
        match asked {
            Asked::EffectTold => told += 1,
            Asked::EffectProcessed => told = told.saturating_sub(1),
            Asked::InstrumentProcessed => processed_untold += usize::from(told == 0),
        }
    }
    processed_untold
}

#[test]
fn an_instrument_whose_run_ends_or_hears_a_wrap_mid_callback_processes_while_an_effect_on_another_track_renders() {
    for instruments in [1, THE_MOST_INSTRUMENTS_BESIDE_AN_EFFECT_TRACK] {
        let (asked, callbacks) = asked_over_two_cycle_wraps(instruments);

        let processed = asked.iter().filter(|asked| **asked == Asked::InstrumentProcessed).count();
        assert!(processed > callbacks * instruments, "{instruments} instruments: runs end inside callbacks ({processed} runs in {callbacks} callbacks)");
        let untold = instruments_processed_with_no_effect_run_told(&asked);
        assert_eq!(untold, 0, "{instruments} instruments: {untold} of {processed} runs were processed before the effect was told its run");
    }
}

#[test]
fn an_effect_on_an_instruments_own_track_is_told_its_run_only_once_the_instrument_has_processed_it() {
    assert_eq!(asked_in_the_first_callback(true), [Asked::InstrumentProcessed, Asked::EffectTold]);
}

fn passed_through() -> Box<dyn Effect> {
    Box::new(ScaledAndRaised { scaled_by: 1.0, then_raised_by: 0.0 })
}

fn played_beside_another_track(effects_on: &[usize]) -> (Vec<Stereo>, Vec<f32>) {
    let (mut p, instrument_track) = project_playing(three_notes_starting_and_ending_inside_blocks(), BEAT * 3 + 11);
    let clip = p.add_clip(Clip::midi(TWO_BARS, vec![Note::new(E4, 0, TWO_BARS, LOUD)]));
    let other_track = p.add_track_playing("Other", Sound::Synth);
    p.place_clip(other_track, clip, 0);
    let tracks = [instrument_track, other_track];
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.play_through(instrument_track, Box::new(SinePerNote::new(SAMPLE_RATE)));
    for &which in effects_on {
        handle.put_effects_on(tracks[which], vec![passed_through()]);
    }
    handle.load(sequence_of(&p));
    handle.play();
    let mut heard = Vec::new();
    let mut peaks = Vec::new();
    for callback in [700, 512, 33, 1500, 512, 1024, 512] {
        heard.extend(on_two_channels(&mut processor, callback));
        let levels = handle.take_levels();
        peaks.extend(tracks.iter().map(|&track| levels.iter().filter(|level| level.track == track).fold(0.0_f32, |loudest, level| loudest.max(level.peak))));
    }
    (heard, peaks)
}

#[test]
fn an_instrument_beside_effects_on_either_track_is_heard_and_metered_as_with_no_effects() {
    let (alone, alone_peaks) = played_beside_another_track(&[]);
    assert!(peak(alone.iter().copied()) > 0.1);
    assert!(alone_peaks.iter().all(|&peak| peak > 0.0), "{alone_peaks:?}");

    for effects_on in [&[0][..], &[1], &[0, 1]] {
        let (heard, peaks) = played_beside_another_track(effects_on);
        for (at, (frame, alone)) in heard.iter().zip(&alone).enumerate() {
            assert!(apart(*frame, *alone) <= ROUNDING, "effects on {effects_on:?}, frame {at}: {frame:?} not {alone:?}");
        }
        for (peak, alone) in peaks.iter().zip(&alone_peaks) {
            assert!((peak - alone).abs() <= ROUNDING, "effects on {effects_on:?}: peaks {peaks:?} not {alone_peaks:?}");
        }
    }
}

fn more_instruments_than_the_owed_buffer_holds() -> (Project, Vec<TrackId>) {
    let (mut p, first) = project_playing(three_notes_starting_and_ending_inside_blocks(), BEAT * 3 + 11);
    let clip = p.add_clip(Clip::midi(TWO_BARS, three_notes_starting_and_ending_inside_blocks()));
    let others: Vec<_> = (1..crate::INSTRUMENTS_AT_ONCE).map(|_| p.add_track_playing("Another", Sound::Synth)).collect();
    for &track in &others {
        p.place_clip(track, clip, 0);
    }
    (p, std::iter::once(first).chain(others).collect())
}

fn all_played_through_sines(p: &Project, tracks: &[TrackId]) -> AudioProcessor {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    for &track in tracks {
        handle.play_through(track, Box::new(SinePerNote::new(SAMPLE_RATE)));
    }
    handle.load(sequence_of(p));
    handle.play();
    processor.apply_pending_commands();
    processor
}

#[test]
fn the_most_instruments_the_engine_holds_sound_in_blocks_as_they_do_frame_by_frame() {
    let (p, tracks) = more_instruments_than_the_owed_buffer_holds();
    let by_frame: Vec<Stereo> = frames(&mut all_played_through_sines(&p, &tracks), A_SECOND).into_iter().map(|frame| frame.out).collect();
    let mut in_blocks = all_played_through_sines(&p, &tracks);
    let by_block: Vec<Stereo> = (0..A_SECOND / BLOCK_FRAMES).flat_map(|_| on_two_channels(&mut in_blocks, BLOCK_FRAMES)).collect();

    assert!(peak(by_block.iter().copied()) > 0.1);
    for (at, (frame, block)) in by_frame.iter().zip(&by_block).enumerate() {
        assert!(apart(*frame, *block) <= ROUNDING, "frame {at}: {frame:?} not {block:?}");
    }
}

fn through_a_bus_beside_an_effect_on_another_track() -> (Vec<Stereo>, f32) {
    let (mut p, instrument_track) = project_playing(a_long_c4(), TWO_BARS);
    let other_track = p.add_track_playing("Other", Sound::Synth);
    p.apply(Command::AddBus { name: "Bus".into() }).unwrap();
    let bus = p.buses()[0].id;
    p.apply(Command::RouteTrack { track: instrument_track, output: Output::Bus(bus) }).unwrap();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.play_through(instrument_track, Box::new(SinePerNote::new(SAMPLE_RATE)));
    handle.put_effects_on(other_track, vec![passed_through()]);
    handle.load(sequence_of(&p));
    handle.play();
    let mut heard = Vec::new();
    let mut bus_peak = 0.0_f32;
    for callback in [700, 512, 33, 1500, 512] {
        heard.extend(on_two_channels(&mut processor, callback));
        bus_peak = handle.take_bus_levels().iter().filter(|level| level.bus.0 == bus.0).fold(bus_peak, |loudest, level| loudest.max(level.peak));
    }
    (heard, bus_peak)
}

#[test]
fn an_instrument_routed_to_a_bus_beside_an_effect_on_another_track_is_heard_through_the_bus() {
    let (heard, bus_peak) = through_a_bus_beside_an_effect_on_another_track();

    assert!(peak(heard.iter().copied()) > 0.1, "the instrument is heard through the bus");
    assert!(bus_peak > 0.1, "the bus meter reads the instrument: {bus_peak}");
}

const TICKS_BETWEEN_AN_INSTRUMENTS_NOTES: u64 = 20;
const TICKS_EACH_INSTRUMENT_STARTS_AFTER_THE_LAST: u64 = 2;
const CALLBACKS_OF_STAGGERED_NOTES: usize = 40;

fn notes_starting_after_the_last_instruments(nth_instrument: u64) -> Vec<Note> {
    (0..TWO_BARS / TICKS_BETWEEN_AN_INSTRUMENTS_NOTES - 1)
        .map(|nth| Note::new(C4, nth * TICKS_BETWEEN_AN_INSTRUMENTS_NOTES + nth_instrument * TICKS_EACH_INSTRUMENT_STARTS_AFTER_THE_LAST, 1, LOUD))
        .collect()
}

fn effect_runs_beside_instruments_whose_notes_start_on_different_frames(instruments: usize) -> usize {
    let (mut p, effect_track) = project_playing(a_long_c4(), TWO_BARS);
    let instrument_tracks: Vec<_> = (0..instruments as u64)
        .map(|nth| {
            let track = p.add_track_playing("Staggered", Sound::Synth);
            let clip = p.add_clip(Clip::midi(TWO_BARS, notes_starting_after_the_last_instruments(nth)));
            p.place_clip(track, clip, 0);
            track
        })
        .collect();
    let asked = AskedLog::default();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    for &track in &instrument_tracks {
        handle.play_through(track, Box::new(InstrumentAsked { asked: Arc::clone(&asked) }));
    }
    handle.put_effects_on(effect_track, vec![Box::new(EffectAsked { asked: Arc::clone(&asked) })]);
    handle.load(sequence_of(&p));
    handle.play();
    for _ in 0..CALLBACKS_OF_STAGGERED_NOTES {
        on_two_channels(&mut processor, BLOCK_FRAMES);
    }
    let asked = asked.lock().unwrap();
    asked.iter().filter(|asked| **asked == Asked::EffectTold).count()
}

#[test]
fn instruments_whose_notes_start_and_end_on_different_frames_of_a_callback_leave_an_effect_on_another_track_one_run_a_callback() {
    let instruments = crate::INSTRUMENT_RUNS_OWED_AT_FIRST;
    let frames_a_tick = FRAMES_A_BEAT as u64 / BEAT;
    assert!(instruments as u64 * TICKS_EACH_INSTRUMENT_STARTS_AFTER_THE_LAST * frames_a_tick < BLOCK_FRAMES as u64, "every instrument's note starts inside one callback");

    let effect_runs = effect_runs_beside_instruments_whose_notes_start_on_different_frames(instruments);

    assert_eq!(effect_runs, CALLBACKS_OF_STAGGERED_NOTES, "the effect was asked {effect_runs} times in {CALLBACKS_OF_STAGGERED_NOTES} callbacks");
}

#[test]
fn many_instruments_whose_notes_start_on_different_frames_leave_an_effect_on_another_track_one_run_a_callback() {
    for instruments in [20, crate::INSTRUMENTS_AT_ONCE] {
        let effect_runs = effect_runs_beside_instruments_whose_notes_start_on_different_frames(instruments);

        assert_eq!(effect_runs, CALLBACKS_OF_STAGGERED_NOTES, "beside {instruments} instruments, the effect was asked {effect_runs} times in {CALLBACKS_OF_STAGGERED_NOTES} callbacks");
    }
}

type HeardAtLog = Arc<Mutex<Vec<(usize, NoteEvent)>>>;

struct HeardAt {
    heard: HeardAtLog,
    processed: Arc<Mutex<Vec<usize>>>,
}

impl Instrument for HeardAt {
    fn hear(&mut self, at: usize, event: NoteEvent) {
        self.heard.lock().unwrap().push((at, event));
    }

    fn process(&mut self, out: &mut [Stereo]) {
        self.processed.lock().unwrap().push(out.len());
    }

    fn reset(&mut self) {}

    fn latency_frames(&self) -> u32 {
        0
    }
}

const TICKS_TO_A_NOTE_INSIDE_THE_SECOND_CALLBACK: u64 = 120;

#[test]
fn an_instrument_hears_a_note_starting_inside_a_callback_at_its_frame_in_the_callbacks_one_run() {
    let start_frame = TICKS_TO_A_NOTE_INSIDE_THE_SECOND_CALLBACK as usize * FRAMES_A_BEAT / BEAT as usize;
    assert!(BLOCK_FRAMES < start_frame && start_frame < 2 * BLOCK_FRAMES, "the note starts inside the second callback");
    let (p, track) = project_playing(vec![Note::new(E4, TICKS_TO_A_NOTE_INSIDE_THE_SECOND_CALLBACK, BEAT, LOUD)], TWO_BARS);
    let (heard, processed) = (HeardAtLog::default(), Arc::default());
    let (_handle, mut processor) = played_through(&p, track, Pan::CENTRE, Box::new(HeardAt { heard: Arc::clone(&heard), processed: Arc::clone(&processed) }));

    on_two_channels(&mut processor, BLOCK_FRAMES);
    assert_eq!(*heard.lock().unwrap(), [], "nothing is heard in the first callback");
    on_two_channels(&mut processor, BLOCK_FRAMES);

    assert_eq!(*heard.lock().unwrap(), [(start_frame - BLOCK_FRAMES, NoteEvent::On { pitch: E4, velocity: LOUD })]);
    assert_eq!(*processed.lock().unwrap(), [BLOCK_FRAMES, BLOCK_FRAMES], "one run a callback");
}

#[test]
fn a_note_on_a_pitch_ending_as_it_starts_inside_a_callback_is_heard_after_the_one_let_go_at_the_same_frame() {
    let start_frame = TICKS_TO_A_NOTE_INSIDE_THE_SECOND_CALLBACK as usize * FRAMES_A_BEAT / BEAT as usize;
    let notes = vec![Note::new(E4, 0, TICKS_TO_A_NOTE_INSIDE_THE_SECOND_CALLBACK, LOUD), Note::new(E4, TICKS_TO_A_NOTE_INSIDE_THE_SECOND_CALLBACK, BEAT, LOUD / 2)];
    let (p, track) = project_playing(notes, TWO_BARS);
    let (heard, processed) = (HeardAtLog::default(), Arc::default());
    let (_handle, mut processor) = played_through(&p, track, Pan::CENTRE, Box::new(HeardAt { heard: Arc::clone(&heard), processed: Arc::clone(&processed) }));

    on_two_channels(&mut processor, 2 * BLOCK_FRAMES);

    let at = start_frame - BLOCK_FRAMES;
    assert_eq!(
        *heard.lock().unwrap(),
        [(0, NoteEvent::On { pitch: E4, velocity: LOUD }), (at, NoteEvent::Off { pitch: E4 }), (at, NoteEvent::On { pitch: E4, velocity: LOUD / 2 })]
    );
}
