use std::time::Instant;

use saw_plugin_host::{Edited, Host, QUIET_CLOSES_A_STEP, Reply, Request};

use crate::common::{FAKE_TONE, loaded};

const FAKE_KNOB: &str = "fake:knob";
const FULL: [u8; 4] = 1.0f32.to_le_bytes();
const HALF: [u8; 4] = 0.5f32.to_le_bytes();
const QUARTER: [u8; 4] = 0.25f32.to_le_bytes();

fn open_window(host: &mut Host) -> Reply {
    host.answer(Request::OpenWindow { title: "Piano".to_string() })
}

fn states(host: &mut Host) -> Vec<Vec<u8>> {
    host.take_edited().into_iter().map(|edited| edited.state).collect()
}

fn ticked(host: &mut Host) -> Vec<Vec<u8>> {
    host.tick(Instant::now());
    states(host)
}

#[test]
fn a_plugin_with_no_window_says_so() {
    let Reply::Refused { reason } = open_window(&mut loaded(FAKE_TONE)) else {
        panic!("refused")
    };
    assert!(reason.contains("no window"), "{reason}");
}

#[test]
fn a_change_made_in_the_window_is_an_edit_holding_the_whole_state_after_it() {
    let mut host = loaded(FAKE_KNOB);
    assert_eq!(ticked(&mut host), Vec::<Vec<u8>>::new());
    assert_eq!(open_window(&mut host), Reply::WindowOpened);
    assert_eq!(ticked(&mut host), vec![HALF.to_vec()]);
    assert_eq!(ticked(&mut host), Vec::<Vec<u8>>::new(), "an edit is taken once");
}

#[test]
fn each_change_in_the_window_is_its_own_edit() {
    let mut host = loaded(FAKE_KNOB);
    open_window(&mut host);
    host.tick(Instant::now());
    open_window(&mut host);
    host.tick(Instant::now());
    assert_eq!(states(&mut host), vec![HALF.to_vec(), QUARTER.to_vec()]);
}

#[test]
fn a_state_set_from_outside_makes_no_edit() {
    let mut host = loaded(FAKE_KNOB);
    open_window(&mut host);
    ticked(&mut host);
    assert_eq!(host.answer(Request::SetState { state: FULL.to_vec() }), Reply::StateSet);
    assert_eq!(ticked(&mut host), Vec::<Vec<u8>>::new());
    host.tick(Instant::now() + QUIET_CLOSES_A_STEP);
    assert_eq!(states(&mut host), Vec::<Vec<u8>>::new());
}

#[test]
fn settling_makes_an_edit_of_a_change_not_yet_taken_and_nothing_when_there_is_none() {
    let mut host = loaded(FAKE_KNOB);
    assert_eq!(host.answer(Request::Settle), Reply::Settled);
    assert_eq!(states(&mut host), Vec::<Vec<u8>>::new());
    open_window(&mut host);
    assert_eq!(host.answer(Request::Settle), Reply::Settled);
    assert_eq!(host.take_edited(), vec![Edited { state: HALF.to_vec(), latency_frames: 0, tail_frames: 0 }]);
}

#[test]
fn settling_with_no_plugin_loaded_is_refused() {
    assert!(matches!(crate::common::host_with_the_fake().answer(Request::Settle), Reply::Refused { .. }));
}
