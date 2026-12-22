use std::time::{Duration, Instant};

use saw_plugin_host::{HOLDING_CHECKED_AFTER, Holding, HoldingAct};

const GIVEN: &[u8] = b"the sung part";
const REWORDED: &[u8] = b"the Sung Part";
const EMPTIED: &[u8] = b"empty";
const A_MOMENT: Duration = Duration::from_millis(10);

fn watching() -> (Holding, Instant) {
    let at = Instant::now();
    (Holding::given(GIVEN, GIVEN, at), at)
}

#[test]
fn contents_given_are_checked_only_once_the_plugin_has_had_time_to_load() {
    let (holding, at) = watching();
    assert!(!holding.due(at + HOLDING_CHECKED_AFTER - A_MOMENT));
    assert!(holding.due(at + HOLDING_CHECKED_AFTER));
}

#[test]
fn a_plugin_that_holds_its_contents_is_watched_no_more() {
    let (holding, at) = watching();
    let (holding, act) = holding.checked(GIVEN, at + HOLDING_CHECKED_AFTER);
    assert_eq!(act, None);
    assert_eq!(holding, Holding::Done);
}

#[test]
fn contents_the_same_length_but_written_differently_are_held() {
    let (holding, at) = watching();
    assert_eq!(holding.checked(REWORDED, at + HOLDING_CHECKED_AFTER), (Holding::Done, None));
}

#[test]
fn contents_at_the_length_the_plugin_wrote_them_back_as_it_took_them_are_held() {
    let at = Instant::now();
    let written_back = b"the sung part, as the plugin writes it";
    let holding = Holding::given(GIVEN, written_back, at);
    assert_eq!(holding.checked(written_back, at + HOLDING_CHECKED_AFTER), (Holding::Done, None));
}

#[test]
fn contents_not_held_are_given_again_once_and_checked_after_the_same_wait() {
    let (holding, at) = watching();
    let checked_at = at + HOLDING_CHECKED_AFTER;
    let (holding, act) = holding.checked(EMPTIED, checked_at);
    assert_eq!(act, Some(HoldingAct::GiveAgain(GIVEN.to_vec())));
    assert!(!holding.due(checked_at + HOLDING_CHECKED_AFTER - A_MOMENT));
    assert!(holding.due(checked_at + HOLDING_CHECKED_AFTER));
    assert_eq!(holding.checked(GIVEN, checked_at + HOLDING_CHECKED_AFTER), (Holding::Done, None));
}

#[test]
fn contents_still_not_held_after_being_given_again_are_told_of_once() {
    let (holding, at) = watching();
    let (holding, _) = holding.checked(EMPTIED, at + HOLDING_CHECKED_AFTER);
    let (holding, act) = holding.checked(EMPTIED, at + 2 * HOLDING_CHECKED_AFTER);
    assert_eq!(act, Some(HoldingAct::TellNotHeld));
    assert_eq!(holding, Holding::Done);
    assert_eq!(holding.checked(EMPTIED, at + 3 * HOLDING_CHECKED_AFTER), (Holding::Done, None));
}

#[test]
fn no_contents_given_is_nothing_to_watch() {
    let holding = Holding::given(&[], &[], Instant::now());
    assert_eq!(holding, Holding::Done);
    assert!(!holding.due(Instant::now() + HOLDING_CHECKED_AFTER));
}
