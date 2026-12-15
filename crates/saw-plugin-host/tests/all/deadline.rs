use std::time::Duration;

use saw_plugin_host::{Deadline, InACallback};

const SAMPLE_RATE: u32 = 48_000;

#[test]
fn the_helper_is_given_half_the_runs_time_to_answer() {
    assert_eq!(Deadline::HalfTheCallback.for_run(512, SAMPLE_RATE), Duration::from_nanos(5_333_333));
    assert_eq!(Deadline::HalfTheCallback.for_run(4_800, SAMPLE_RATE), Duration::from_millis(50));
}

#[test]
fn the_helper_is_given_at_least_a_millisecond_however_short_the_run() {
    assert_eq!(Deadline::HalfTheCallback.for_run(1, SAMPLE_RATE), Duration::from_millis(1));
    assert_eq!(Deadline::HalfTheCallback.for_run(96, SAMPLE_RATE), Duration::from_millis(1));
    assert_eq!(Deadline::HalfTheCallback.for_run(512, 0), Duration::from_millis(1));
}

#[test]
fn a_fixed_deadline_is_the_same_for_every_run() {
    let a_second = Duration::from_secs(1);
    assert_eq!(Deadline::Fixed(a_second).for_run(1, SAMPLE_RATE), a_second);
    assert_eq!(Deadline::Fixed(a_second).for_run(512, SAMPLE_RATE), a_second);
}

const A_RUN: usize = 512;
const HALF_A_RUN: Duration = Duration::from_nanos(5_333_333);

fn into_a_callback_of(frames: usize, elapsed: Duration) -> Option<InACallback> {
    Some(InACallback { frames, elapsed })
}

#[test]
fn outside_a_callback_a_run_is_given_its_own_half() {
    assert_eq!(Deadline::HalfTheCallback.left_for_a_run(A_RUN, SAMPLE_RATE, None), Some(HALF_A_RUN));
}

#[test]
fn early_in_a_callback_a_run_is_given_its_own_half() {
    assert_eq!(Deadline::HalfTheCallback.left_for_a_run(A_RUN, SAMPLE_RATE, into_a_callback_of(A_RUN, Duration::ZERO)), Some(HALF_A_RUN));
}

#[test]
fn later_in_a_callback_a_run_is_given_what_is_left_of_half_the_callback() {
    let spent = Duration::from_millis(4);
    assert_eq!(Deadline::HalfTheCallback.left_for_a_run(A_RUN, SAMPLE_RATE, into_a_callback_of(A_RUN, spent)), Some(HALF_A_RUN - spent));
}

#[test]
fn once_half_the_callback_is_spent_a_run_is_given_nothing() {
    for spent in [HALF_A_RUN, Duration::from_millis(9)] {
        assert_eq!(Deadline::HalfTheCallback.left_for_a_run(A_RUN, SAMPLE_RATE, into_a_callback_of(A_RUN, spent)), None);
    }
}

#[test]
fn a_run_in_a_longer_callback_is_given_at_most_its_own_half() {
    let spent = Duration::from_millis(2);
    assert_eq!(Deadline::HalfTheCallback.left_for_a_run(A_RUN, SAMPLE_RATE, into_a_callback_of(4 * A_RUN, spent)), Some(HALF_A_RUN));
    let later = Duration::from_millis(20);
    assert_eq!(Deadline::HalfTheCallback.left_for_a_run(A_RUN, SAMPLE_RATE, into_a_callback_of(4 * A_RUN, later)), Some(Duration::from_nanos(21_333_333) - later));
}

#[test]
fn a_fixed_deadline_is_given_whatever_the_callback_has_spent() {
    let a_second = Duration::from_secs(1);
    assert_eq!(Deadline::Fixed(a_second).left_for_a_run(A_RUN, SAMPLE_RATE, into_a_callback_of(A_RUN, Duration::from_secs(5))), Some(a_second));
}
