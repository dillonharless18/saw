use saw_plugin_host::audio_unit::{AudioUnitPlugin, Clock, callbacks_for};
use saw_plugin_host::host_time::{Asked, Meter, Span, Transport};
use saw_plugin_host::{Frame, Plugin, Setup};

use crate::common::counting::allocations_and_frees_while;
use crate::common::{MOST_FRAMES_A_BLOCK, SAMPLE_RATE};

const NO_ERROR: i32 = 0;
const DLS_CODES: &str = "aumu:dls :appl";
const DELAY_CODES: &str = "aufx:dely:appl";
const SIX_EIGHT: Meter = Meter { beats_a_bar: 6, note_value: 8 };
const LOOPING_FROM_BEAT_2_TO_BEAT_8: Span = Span { start: 48_000, end: 192_000 };
const PLAYING_AT_120: Transport = Transport { playing: true, sample: 120_000, tempo: 120.0, meter: Meter::FOUR_FOUR, cycle: None };

struct Told {
    playing: u8,
    changed: u8,
    sample: f64,
    cycle: (u8, f64, f64),
}

fn transport_of(clock: &Clock) -> Told {
    let callbacks = callbacks_for(clock);
    let (mut playing, mut changed, mut sample, mut cycling, mut start, mut end) = (9, 9, -1.0, 9, -1.0, -1.0);
    let status = unsafe { callbacks.transportStateProc.unwrap()(callbacks.hostUserData, &mut playing, &mut changed, &mut sample, &mut cycling, &mut start, &mut end) };
    assert_eq!(status, NO_ERROR);
    Told { playing, changed, sample, cycle: (cycling, start, end) }
}

fn beat_and_tempo_of(clock: &Clock) -> (f64, f64) {
    let callbacks = callbacks_for(clock);
    let (mut beat, mut tempo) = (-1.0, -1.0);
    assert_eq!(unsafe { callbacks.beatAndTempoProc.unwrap()(callbacks.hostUserData, &mut beat, &mut tempo) }, NO_ERROR);
    (beat, tempo)
}

fn musical_time_of(clock: &Clock) -> (u32, f32, u32, f64) {
    let callbacks = callbacks_for(clock);
    let (mut to_next_beat, mut beats_a_bar, mut note_value, mut downbeat) = (9, 0.0, 0, -1.0);
    assert_eq!(unsafe { callbacks.musicalTimeLocationProc.unwrap()(callbacks.hostUserData, &mut to_next_beat, &mut beats_a_bar, &mut note_value, &mut downbeat) }, NO_ERROR);
    (to_next_beat, beats_a_bar, note_value, downbeat)
}

fn told_and_rendered(clock: &Clock, now: Transport, frames: usize) {
    clock.tell(now);
    clock.rendered(frames);
}

#[test]
fn a_playing_clock_tells_the_beat_tempo_bar_and_sample_it_was_told_and_counts_each_ask() {
    let clock = Clock::new(SAMPLE_RATE);
    clock.tell(PLAYING_AT_120);
    assert_eq!(beat_and_tempo_of(&clock), (5.0, 120.0));
    assert_eq!(musical_time_of(&clock), (0, 4.0, 4, 4.0));
    let told = transport_of(&clock);
    assert_eq!((told.playing, told.changed, told.sample, told.cycle), (1, 1, 120_000.0, (0, 0.0, 0.0)));
    let callbacks = callbacks_for(&clock);
    let (mut playing, mut recording, mut changed, mut sample, mut cycling, mut start, mut end) = (0, 1, 1, 0.0, 1, 1.0, 1.0);
    assert_eq!(unsafe { callbacks.transportStateProc2.unwrap()(callbacks.hostUserData, &mut playing, &mut recording, &mut changed, &mut sample, &mut cycling, &mut start, &mut end) }, NO_ERROR);
    assert_eq!((playing, recording, changed, sample), (1, 0, 0, 120_000.0));
    assert_eq!(clock.asked(), Asked { beat_and_tempo: 1, musical_time: 1, transport: 1, transport_2: 1 });
}

#[test]
fn a_stopped_clock_says_not_playing_at_the_playhead() {
    let clock = Clock::new(SAMPLE_RATE);
    clock.tell(Transport { playing: false, ..PLAYING_AT_120 });
    let told = transport_of(&clock);
    assert_eq!((told.playing, told.sample), (0, 120_000.0));
}

#[test]
fn the_loop_is_told_with_its_start_and_end_in_beats() {
    let clock = Clock::new(SAMPLE_RATE);
    clock.tell(Transport { cycle: Some(LOOPING_FROM_BEAT_2_TO_BEAT_8), ..PLAYING_AT_120 });
    assert_eq!(transport_of(&clock).cycle, (1, 2.0, 8.0));
}

#[test]
fn a_time_signature_and_a_tempo_change_read_on_the_next_render() {
    let clock = Clock::new(SAMPLE_RATE);
    told_and_rendered(&clock, PLAYING_AT_120, 512);
    clock.tell(Transport { tempo: 90.0, meter: SIX_EIGHT, sample: 120_512, ..PLAYING_AT_120 });
    assert_eq!(beat_and_tempo_of(&clock).1, 90.0);
    let (_, beats_a_bar, note_value, _) = musical_time_of(&clock);
    assert_eq!((beats_a_bar, note_value), (6.0, 8));
}

#[test]
fn changed_is_told_once_after_a_start_a_seek_a_loop_wrap_or_a_stop_and_not_while_playing_on() {
    let clock = Clock::new(SAMPLE_RATE);
    let changed_after = |now: Transport| {
        told_and_rendered(&clock, now, 512);
        transport_of(&clock).changed
    };
    assert_eq!(changed_after(Transport { playing: false, ..PLAYING_AT_120 }), 1, "the first render");
    assert_eq!(changed_after(PLAYING_AT_120), 1, "started");
    assert_eq!(transport_of(&clock).changed, 0, "told once");
    assert_eq!(changed_after(Transport { sample: 120_512, ..PLAYING_AT_120 }), 0, "played on");
    assert_eq!(changed_after(Transport { sample: 48_000, ..PLAYING_AT_120 }), 1, "a seek or a loop wrap");
    assert_eq!(changed_after(Transport { playing: false, sample: 48_512, ..PLAYING_AT_120 }), 1, "stopped");
    assert_eq!(changed_after(Transport { playing: false, sample: 48_512, ..PLAYING_AT_120 }), 0, "still stopped");
}

#[test]
fn a_loop_wrap_on_a_runs_last_frame_is_told_as_changed() {
    let clock = Clock::new(SAMPLE_RATE);
    let looping = Transport { cycle: Some(LOOPING_FROM_BEAT_2_TO_BEAT_8), sample: 192_000 - 512, ..PLAYING_AT_120 };
    told_and_rendered(&clock, looping, 512);
    transport_of(&clock);
    clock.tell(Transport { sample: 48_000, ..looping });
    assert_eq!(transport_of(&clock).changed, 1);
}

#[test]
fn changed_is_kept_until_asked_even_across_renders() {
    let clock = Clock::new(SAMPLE_RATE);
    told_and_rendered(&clock, PLAYING_AT_120, 512);
    told_and_rendered(&clock, Transport { sample: 120_512, ..PLAYING_AT_120 }, 512);
    assert_eq!(transport_of(&clock).changed, 1);
}

fn loaded(codes: &str) -> AudioUnitPlugin {
    AudioUnitPlugin::load(codes, Setup { sample_rate: SAMPLE_RATE, most_frames_a_block: MOST_FRAMES_A_BLOCK }).unwrap()
}

#[test]
fn every_apple_instrument_and_effect_loaded_is_given_saws_clock() {
    assert!(loaded(DLS_CODES).takes_saws_clock());
    assert!(loaded(DELAY_CODES).takes_saws_clock());
}

#[test]
fn a_plugin_told_the_time_before_a_render_holds_it_on_its_clock() {
    let mut plugin = loaded(DLS_CODES);
    plugin.told(PLAYING_AT_120);
    let mut block = vec![Frame::SILENCE; MOST_FRAMES_A_BLOCK];
    plugin.render(&[], &mut block);
    assert_eq!(plugin.clock().told(), PLAYING_AT_120);
    assert_eq!(plugin.clock().asked(), Asked::default(), "Apple's synth asks nothing of it");
}

#[test]
fn telling_the_clock_and_asking_it_allocates_nothing() {
    let clock = Clock::new(SAMPLE_RATE);
    let counted = allocations_and_frees_while(|| {
        told_and_rendered(&clock, Transport { cycle: Some(LOOPING_FROM_BEAT_2_TO_BEAT_8), ..PLAYING_AT_120 }, 512);
        beat_and_tempo_of(&clock);
        musical_time_of(&clock);
        transport_of(&clock);
    });
    assert_eq!(counted, 0);
}
