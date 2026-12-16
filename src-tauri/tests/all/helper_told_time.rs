use saw_core::{PluginRef, TimeSignature};
use saw_engine::{Effect, Instrument, Looped, Stereo, Transport};
use saw_lib::plugin_helper::as_the_plugin_is_told;
use saw_lib::plugin_helpers::{HelperStart, PLUGINS_START_WITHIN};
use saw_plugin_host::Deadline;
use saw_plugin_host::fake::told_time_frame;
use saw_plugin_host::host_time::{self, Meter, Span};

use crate::common::{BLOCK_FRAMES, LONG_ENOUGH_FOR_A_BUSY_MACHINE, SAMPLE_RATE, in_a_helper, the_fake_helper};

const FAKE_TOLD_TIME: &str = "fake:told-time";
const LONGER_THAN_THE_LINK_CARRIES: usize = 2 * BLOCK_FRAMES + 100;
const PLAYING_IN_SIX_EIGHT: Transport = Transport {
    playing: true,
    frame: 96_000,
    tempo_bpm: 90.0,
    meter: TimeSignature { numerator: 6, denominator: 8 },
    looped: Some(Looped { start: 48_000, end: 480_000 }),
};

fn as_heard(now: host_time::Transport) -> Stereo {
    let frame = told_time_frame(now);
    Stereo { left: frame.left, right: frame.right }
}

fn told_from(now: Transport, frames: usize) -> Vec<Stereo> {
    (0..frames).map(|offset| as_heard(as_the_plugin_is_told(now).after(offset))).collect()
}

#[test]
fn the_plugin_is_told_saws_transport_as_the_engine_has_it() {
    assert_eq!(
        as_the_plugin_is_told(PLAYING_IN_SIX_EIGHT),
        host_time::Transport { playing: true, sample: 96_000, tempo: 90.0, meter: Meter { beats_a_bar: 6, note_value: 8 }, cycle: Some(Span { start: 48_000, end: 480_000 }) }
    );
}

#[test]
fn an_instrument_in_a_helper_tells_its_plugin_where_the_run_asked_ahead_begins() {
    let (_helper, mut instrument) = in_a_helper(FAKE_TOLD_TIME);
    let mut out = [Stereo::SILENCE; BLOCK_FRAMES];
    instrument.told(PLAYING_IN_SIX_EIGHT);
    instrument.will_process(BLOCK_FRAMES);
    instrument.process(&mut out);
    assert_eq!(out.to_vec(), told_from(PLAYING_IN_SIX_EIGHT, BLOCK_FRAMES));
}

#[test]
fn a_run_asked_for_in_pieces_tells_each_piece_where_it_begins() {
    let (_helper, mut instrument) = in_a_helper(FAKE_TOLD_TIME);
    let mut out = vec![Stereo::SILENCE; LONGER_THAN_THE_LINK_CARRIES];
    instrument.told(PLAYING_IN_SIX_EIGHT);
    instrument.process(&mut out);
    assert_eq!(out, told_from(PLAYING_IN_SIX_EIGHT, LONGER_THAN_THE_LINK_CARRIES));
}

#[test]
fn stopped_the_plugin_is_told_not_playing_at_the_playhead_on_every_run() {
    let (_helper, mut instrument) = in_a_helper(FAKE_TOLD_TIME);
    let stopped = Transport { playing: false, ..PLAYING_IN_SIX_EIGHT };
    let mut out = [Stereo::SILENCE; BLOCK_FRAMES];
    for _ in 0..2 {
        instrument.told(stopped);
        instrument.process(&mut out);
        assert!(out.iter().all(|frame| *frame == Stereo { left: 96_000.0, right: 0.0 }));
    }
}

#[test]
fn an_effect_in_a_helper_tells_its_plugin_where_the_run_begins() {
    let start = HelperStart { program: the_fake_helper().to_path_buf(), sample_rate: SAMPLE_RATE, deadline: Deadline::Fixed(LONG_ENOUGH_FOR_A_BUSY_MACHINE), starts_within: PLUGINS_START_WITHIN };
    let (_helper, mut effect) = start.started_effect(&PluginRef { id: FAKE_TOLD_TIME.to_string(), state: Vec::new() }).expect("the effect starts");
    let mut audio = [Stereo::SILENCE; BLOCK_FRAMES];
    effect.told(PLAYING_IN_SIX_EIGHT);
    effect.will_process(&audio);
    effect.process(&mut audio);
    assert_eq!(audio.to_vec(), told_from(PLAYING_IN_SIX_EIGHT, BLOCK_FRAMES));
}
