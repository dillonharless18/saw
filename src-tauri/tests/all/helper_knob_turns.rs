use saw_core::PluginRef;
use saw_engine::{Effect, Stereo};
use saw_lib::plugin_helper::EffectInAHelper;
use saw_lib::plugin_helpers::{HelperStart, PLUGINS_START_WITHIN};
use saw_plugin_host::Deadline;
use saw_plugin_host::link::{Helper, MOST_FRAMES};

use crate::common::{LONG_ENOUGH_FOR_A_BUSY_MACHINE, SAMPLE_RATE, the_fake_helper};

const FAKE_SWEPT: &str = "fake:swept";
const LEVEL: u32 = 0;
const CUTOFF: u32 = 1;
const LEVEL_AT_FIRST: f32 = 1.0;
const CUTOFF_AT_FIRST: f32 = 1_000.0;

fn swept_in_a_helper() -> (Helper, EffectInAHelper) {
    let start = HelperStart { program: the_fake_helper().to_path_buf(), sample_rate: SAMPLE_RATE, deadline: Deadline::Fixed(LONG_ENOUGH_FOR_A_BUSY_MACHINE), starts_within: PLUGINS_START_WITHIN };
    start.started_effect(&PluginRef { id: FAKE_SWEPT.to_string(), state: Vec::new() }).expect("the swept fake starts")
}

fn held_from(start: usize, value: f32, until: usize) -> Vec<f32> {
    vec![value; until - start]
}

fn levels(frames: &[Stereo]) -> Vec<f32> {
    frames.iter().map(|frame| frame.left).collect()
}

fn cutoffs(frames: &[Stereo]) -> Vec<f32> {
    frames.iter().map(|frame| frame.right).collect()
}

fn played(effect: &mut EffectInAHelper, frames: usize) -> Vec<Stereo> {
    let mut audio = vec![Stereo::SILENCE; frames];
    effect.will_process(&audio);
    effect.process(&mut audio);
    audio
}

fn rendered_offline(effect: &mut EffectInAHelper, frames: usize) -> Vec<Stereo> {
    let mut audio = vec![Stereo::SILENCE; frames];
    effect.process(&mut audio);
    audio
}

#[test]
fn in_playback_a_runs_turns_land_on_their_frames_through_the_helper() {
    let (_helper, mut effect) = swept_in_a_helper();
    effect.turn(0, LEVEL, 0.25);
    effect.turn(64, LEVEL, 0.5);
    effect.turn(128, CUTOFF, 400.0);
    let heard = played(&mut effect, MOST_FRAMES);
    assert_eq!(levels(&heard), [held_from(0, 0.25, 64), held_from(64, 0.5, MOST_FRAMES)].concat());
    assert_eq!(cutoffs(&heard), [held_from(0, CUTOFF_AT_FIRST, 128), held_from(128, 400.0, MOST_FRAMES)].concat());
}

#[test]
fn in_playback_turns_given_out_of_order_land_in_frame_order_and_the_later_given_of_one_frame_wins() {
    let (_helper, mut effect) = swept_in_a_helper();
    effect.turn(300, LEVEL, 0.75);
    effect.turn(100, LEVEL, 0.25);
    effect.turn(300, LEVEL, 0.125);
    let heard = played(&mut effect, MOST_FRAMES);
    assert_eq!(levels(&heard), [held_from(0, LEVEL_AT_FIRST, 100), held_from(100, 0.25, 300), held_from(300, 0.125, MOST_FRAMES)].concat());
}

#[test]
fn offline_a_run_longer_than_the_helper_takes_at_once_still_lands_each_turn_on_its_frame() {
    let (_helper, mut effect) = swept_in_a_helper();
    let frames = 3 * MOST_FRAMES;
    effect.turn(100, CUTOFF, 200.0);
    effect.turn(MOST_FRAMES, CUTOFF, 300.0);
    effect.turn(2 * MOST_FRAMES + 7, CUTOFF, 500.0);
    let heard = cutoffs(&rendered_offline(&mut effect, frames));
    let expected = [held_from(0, CUTOFF_AT_FIRST, 100), held_from(100, 200.0, MOST_FRAMES), held_from(MOST_FRAMES, 300.0, 2 * MOST_FRAMES + 7), held_from(2 * MOST_FRAMES + 7, 500.0, frames)].concat();
    assert_eq!(heard, expected);
}

#[test]
fn turns_are_given_once_and_the_next_run_hears_the_knob_where_they_left_it() {
    let (_helper, mut effect) = swept_in_a_helper();
    effect.turn(10, LEVEL, 0.5);
    played(&mut effect, MOST_FRAMES);
    assert_eq!(levels(&played(&mut effect, MOST_FRAMES)), vec![0.5; MOST_FRAMES]);
}

#[test]
fn a_reset_drops_turns_not_yet_given() {
    let (_helper, mut effect) = swept_in_a_helper();
    effect.turn(10, LEVEL, 0.5);
    effect.reset();
    assert_eq!(levels(&played(&mut effect, MOST_FRAMES)), vec![LEVEL_AT_FIRST; MOST_FRAMES]);
}
