use std::thread;
use std::time::Duration;

use saw_plugin_host::Frame;
use saw_plugin_host::link::{Asker, MOST_FRAMES};

use crate::common::{LONG_ENOUGH_FOR_A_BUSY_MACHINE, a_ramp_apart_on_each_side, an_effect_in_a_helper};

const THE_QUIETER_FAKES_FIRST_LEVEL: f32 = 0.5;
const NO_TIME_AT_ALL: Duration = Duration::ZERO;
const A_MOMENT: Duration = Duration::from_millis(1);

fn answered_through(asker: &mut Asker, input: impl IntoIterator<Item = Frame>) -> Vec<Frame> {
    asker.ask_through(input, LONG_ENOUGH_FOR_A_BUSY_MACHINE).expect("an answer in time").frames().collect()
}

fn halved(frames: impl Iterator<Item = Frame>) -> Vec<Frame> {
    frames.map(|frame| Frame { left: frame.left * THE_QUIETER_FAKES_FIRST_LEVEL, right: frame.right * THE_QUIETER_FAKES_FIRST_LEVEL }).collect()
}

#[test]
fn the_fake_effect_in_the_helper_answers_its_audio_in_halved_on_each_side() {
    let (_helper, mut asker) = an_effect_in_a_helper();
    assert_eq!(answered_through(&mut asker, a_ramp_apart_on_each_side(MOST_FRAMES)), halved(a_ramp_apart_on_each_side(MOST_FRAMES)));
}

#[test]
fn each_run_through_the_helper_is_worked_on_its_own_audio_in() {
    let (_helper, mut asker) = an_effect_in_a_helper();
    let loud = || std::iter::repeat_n(Frame::centred(0.8), 100);
    answered_through(&mut asker, a_ramp_apart_on_each_side(MOST_FRAMES));
    assert_eq!(answered_through(&mut asker, loud()), halved(loud()));
}

#[test]
fn a_run_asked_with_no_audio_in_reaches_the_effect_as_silence() {
    let (_helper, mut asker) = an_effect_in_a_helper();
    answered_through(&mut asker, a_ramp_apart_on_each_side(MOST_FRAMES));
    let answer: Vec<Frame> = asker.ask(MOST_FRAMES, LONG_ENOUGH_FOR_A_BUSY_MACHINE).expect("an answer in time").frames().collect();
    assert_eq!(answer, vec![Frame::SILENCE; MOST_FRAMES]);
}

#[test]
fn audio_in_past_the_most_a_run_holds_is_left_out() {
    let (_helper, mut asker) = an_effect_in_a_helper();
    assert_eq!(answered_through(&mut asker, a_ramp_apart_on_each_side(2 * MOST_FRAMES)), halved(a_ramp_apart_on_each_side(2 * MOST_FRAMES).take(MOST_FRAMES)));
}

#[test]
fn a_run_asked_after_one_given_up_on_is_worked_on_its_own_audio_in() {
    let (_helper, mut asker) = an_effect_in_a_helper();
    let loud = || std::iter::repeat_n(Frame::centred(0.8), 100);
    let _given_up_on_at_once = asker.ask_through(a_ramp_apart_on_each_side(MOST_FRAMES), NO_TIME_AT_ALL).is_some();
    while asker.is_answering() {
        thread::sleep(A_MOMENT);
    }
    assert_eq!(answered_through(&mut asker, loud()), halved(loud()));
}
