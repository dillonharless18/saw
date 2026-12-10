use std::time::Duration;

use saw_plugin_host::Deadline;

const SAMPLE_RATE: u32 = 48_000;

#[test]
fn the_helper_is_given_half_the_runs_time_to_answer() {
    assert_eq!(Deadline::HalfTheRun.for_run(512, SAMPLE_RATE), Duration::from_nanos(5_333_333));
    assert_eq!(Deadline::HalfTheRun.for_run(4_800, SAMPLE_RATE), Duration::from_millis(50));
}

#[test]
fn the_helper_is_given_at_least_a_millisecond_however_short_the_run() {
    assert_eq!(Deadline::HalfTheRun.for_run(1, SAMPLE_RATE), Duration::from_millis(1));
    assert_eq!(Deadline::HalfTheRun.for_run(96, SAMPLE_RATE), Duration::from_millis(1));
    assert_eq!(Deadline::HalfTheRun.for_run(512, 0), Duration::from_millis(1));
}

#[test]
fn a_fixed_deadline_is_the_same_for_every_run() {
    let a_second = Duration::from_secs(1);
    assert_eq!(Deadline::Fixed(a_second).for_run(1, SAMPLE_RATE), a_second);
    assert_eq!(Deadline::Fixed(a_second).for_run(512, SAMPLE_RATE), a_second);
}
