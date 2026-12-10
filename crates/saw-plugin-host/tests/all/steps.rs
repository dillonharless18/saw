use std::time::{Duration, Instant};

use saw_plugin_host::{Edit, QUIET_CLOSES_A_STEP, Steps};

const A_MOMENT: Duration = Duration::from_millis(10);

struct Clock(Instant);

impl Clock {
    fn now(&self) -> Instant {
        self.0
    }

    fn after(&mut self, wait: Duration) -> Instant {
        self.0 += wait;
        self.0
    }
}

fn started() -> (Steps, Clock) {
    (Steps::default(), Clock(Instant::now()))
}

#[test]
fn a_change_opens_a_step_that_an_end_closes() {
    let (mut steps, clock) = started();
    assert!(!steps.heard(Edit::Began, clock.now()));
    assert!(!steps.heard(Edit::Changed, clock.now()));
    assert!(steps.heard(Edit::Ended, clock.now()));
}

#[test]
fn a_change_with_no_end_closes_after_the_quiet() {
    let (mut steps, mut clock) = started();
    steps.heard(Edit::Changed, clock.now());
    assert!(!steps.quiet_by(clock.after(QUIET_CLOSES_A_STEP - A_MOMENT)));
    assert!(steps.quiet_by(clock.after(A_MOMENT)));
    assert!(!steps.quiet_by(clock.after(QUIET_CLOSES_A_STEP)), "a step closes once");
}

#[test]
fn each_change_starts_the_quiet_again() {
    let (mut steps, mut clock) = started();
    steps.heard(Edit::Changed, clock.now());
    steps.heard(Edit::Changed, clock.after(QUIET_CLOSES_A_STEP - A_MOMENT));
    assert!(!steps.quiet_by(clock.after(QUIET_CLOSES_A_STEP - A_MOMENT)));
    assert!(steps.quiet_by(clock.after(A_MOMENT)));
}

#[test]
fn changes_to_several_controls_ended_one_after_another_are_one_step() {
    let (mut steps, clock) = started();
    steps.heard(Edit::Changed, clock.now());
    steps.heard(Edit::Changed, clock.now());
    assert!(steps.heard(Edit::Ended, clock.now()));
    assert!(!steps.heard(Edit::Ended, clock.now()));
}

#[test]
fn an_end_with_no_change_before_it_closes_nothing() {
    let (mut steps, clock) = started();
    assert!(!steps.heard(Edit::Ended, clock.now()));
}

#[test]
fn a_whole_state_change_is_a_step_at_once_and_takes_in_one_open() {
    let (mut steps, mut clock) = started();
    assert!(steps.heard(Edit::Replaced, clock.now()));
    steps.heard(Edit::Changed, clock.now());
    assert!(steps.heard(Edit::Replaced, clock.now()));
    assert!(!steps.quiet_by(clock.after(QUIET_CLOSES_A_STEP)), "the knob's step closed with it");
}

#[test]
fn settling_closes_an_open_step_at_once() {
    let (mut steps, mut clock) = started();
    assert!(!steps.settled());
    steps.heard(Edit::Changed, clock.now());
    assert!(steps.settled());
    assert!(!steps.quiet_by(clock.after(QUIET_CLOSES_A_STEP)));
}
