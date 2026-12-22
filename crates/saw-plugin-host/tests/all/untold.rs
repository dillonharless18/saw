use std::time::{Duration, Instant};

use saw_plugin_host::fake::FORGOTTEN;
use saw_plugin_host::{Edit, Format, Frame, HOLDING_CHECKED_AFTER, Host, NoteAt, Plugin, Refused, Reply, Request, Setup, no_pump};

use crate::common::{loaded, loaded_with};

const FORGETFUL: &str = "fake:forgetful";
const FORGETFUL_TOLD: &str = "fake:forgetful-told";
const NEVER_HOLDS: &str = "fake:never-holds";
const SLOW_TO_TAKE: &str = "fake:slow-to-take";
const SUNG: &[u8] = b"a sung part, with every word of its lyrics and every note";
const A_MOMENT: Duration = Duration::from_millis(10);

fn given(id: &str) -> (Host, Instant) {
    let mut host = loaded(id);
    assert_eq!(host.answer(Request::SetState { state: SUNG.to_vec() }), Reply::StateSet);
    let at = Instant::now();
    host.tick(at);
    (host, at)
}

fn settled_edits(host: &mut Host) -> Vec<Vec<u8>> {
    assert_eq!(host.answer(Request::Settle), Reply::Settled);
    host.take_edited().into_iter().map(|edited| edited.state).collect()
}

fn contents(host: &mut Host) -> Vec<u8> {
    match host.answer(Request::GetState) {
        Reply::State { state } => state,
        other => panic!("a state, not {other:?}"),
    }
}

fn opened(host: &mut Host) {
    assert_eq!(host.answer(Request::OpenWindow { title: "Vocal".to_string() }), Reply::WindowOpened);
}

#[test]
fn a_plugin_that_forgets_its_contents_without_a_word_makes_no_edit_when_settled() {
    let (mut host, _) = given(FORGETFUL);
    assert_eq!(contents(&mut host), FORGOTTEN, "the fake forgot");
    assert_eq!(settled_edits(&mut host), Vec::<Vec<u8>>::new());
}

#[test]
fn a_plugin_that_forgets_its_contents_and_says_its_state_was_replaced_makes_no_edit() {
    let (mut host, _) = given(FORGETFUL_TOLD);
    host.tick(Instant::now() + A_MOMENT);
    assert_eq!(host.take_edited(), Vec::new());
    assert_eq!(settled_edits(&mut host), Vec::<Vec<u8>>::new());
}

#[test]
fn a_plugin_slow_to_take_its_contents_makes_no_edit_when_it_takes_them() {
    let (mut host, _) = given(SLOW_TO_TAKE);
    assert_eq!(contents(&mut host), SUNG, "the fake took them late");
    assert_eq!(settled_edits(&mut host), Vec::<Vec<u8>>::new());
}

#[test]
fn opening_the_window_after_the_plugin_forgot_takes_nothing_until_a_change_is_made_in_it() {
    let (mut host, _) = given(FORGETFUL);
    opened(&mut host);
    assert_eq!(settled_edits(&mut host), Vec::<Vec<u8>>::new());
}

#[test]
fn a_change_in_the_window_of_a_plugin_given_its_contents_is_still_an_edit() {
    let mut host = loaded("fake:knob");
    assert_eq!(host.answer(Request::SetState { state: 1.0f32.to_le_bytes().to_vec() }), Reply::StateSet);
    opened(&mut host);
    assert_eq!(settled_edits(&mut host), vec![0.5f32.to_le_bytes().to_vec()]);
}

#[test]
fn a_plugin_that_forgot_its_contents_is_given_them_again_once_it_has_had_time_to_load() {
    let (mut host, at) = given(FORGETFUL);
    host.tick(at + HOLDING_CHECKED_AFTER - A_MOMENT);
    assert_eq!(contents(&mut host), FORGOTTEN, "not given again too soon");
    host.tick(at + HOLDING_CHECKED_AFTER);
    host.tick(at + HOLDING_CHECKED_AFTER + A_MOMENT);
    assert_eq!(contents(&mut host), SUNG);
    host.tick(at + 2 * HOLDING_CHECKED_AFTER + A_MOMENT);
    assert!(!host.take_contents_not_held());
    assert_eq!(settled_edits(&mut host), Vec::<Vec<u8>>::new());
}

#[test]
fn a_plugin_that_never_holds_its_contents_is_given_them_again_once_then_told_of_once() {
    let (mut host, at) = given(NEVER_HOLDS);
    host.tick(at + HOLDING_CHECKED_AFTER);
    assert!(!host.take_contents_not_held(), "given again first");
    host.tick(at + HOLDING_CHECKED_AFTER + A_MOMENT);
    host.tick(Instant::now() + 2 * HOLDING_CHECKED_AFTER);
    assert!(host.take_contents_not_held());
    host.tick(Instant::now() + 4 * HOLDING_CHECKED_AFTER);
    assert!(!host.take_contents_not_held(), "told of once");
    assert_eq!(settled_edits(&mut host), Vec::<Vec<u8>>::new());
}

#[test]
fn a_plugin_whose_window_was_opened_is_not_given_its_contents_again() {
    let (mut host, at) = given(FORGETFUL);
    opened(&mut host);
    host.tick(at + HOLDING_CHECKED_AFTER);
    host.tick(at + HOLDING_CHECKED_AFTER + A_MOMENT);
    assert_eq!(contents(&mut host), FORGOTTEN);
    host.tick(at + 3 * HOLDING_CHECKED_AFTER);
    assert!(!host.take_contents_not_held());
}

#[test]
fn a_plugin_loaded_with_no_contents_given_is_never_given_any() {
    let mut host = loaded(FORGETFUL);
    host.tick(Instant::now() + 3 * HOLDING_CHECKED_AFTER);
    assert!(!host.take_contents_not_held());
    assert_eq!(contents(&mut host), FORGOTTEN);
}

struct TurnedInItsOpenWindowAfterUndo {
    contents: Vec<u8>,
    window_open: bool,
    turned_at_its_next_poll: bool,
}

impl Plugin for TurnedInItsOpenWindowAfterUndo {
    fn render(&mut self, _notes: &[NoteAt], _audio_passes_through: &mut [Frame]) {}

    fn state(&self) -> Result<Vec<u8>, Refused> {
        Ok(self.contents.clone())
    }

    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused> {
        self.contents = state.to_vec();
        self.turned_at_its_next_poll = self.window_open;
        Ok(())
    }

    fn latency_frames(&self) -> u32 {
        0
    }

    fn tail_frames(&self) -> u32 {
        0
    }

    fn reset(&mut self) {}

    fn open_window(&mut self, _title: &str) -> Result<(), Refused> {
        self.window_open = true;
        Ok(())
    }

    fn edits(&mut self) -> Vec<Edit> {
        if !std::mem::take(&mut self.turned_at_its_next_poll) {
            return Vec::new();
        }
        self.contents.extend_from_slice(b", and a verse more");
        vec![Edit::Began, Edit::Changed, Edit::Ended]
    }
}

fn load_turned_after_undo(_name: &str, _setup: Setup) -> Result<Box<dyn Plugin>, Refused> {
    Ok(Box::new(TurnedInItsOpenWindowAfterUndo { contents: Vec::new(), window_open: false, turned_at_its_next_poll: false }))
}

const TURNED_AFTER_UNDO: Format = Format { prefix: "turned", load: load_turned_after_undo, pump: no_pump };

#[test]
fn a_change_in_a_window_still_open_after_undo_is_an_edit_and_is_not_given_back_over() {
    let mut host = loaded_with(TURNED_AFTER_UNDO, "turned:after-undo");
    assert_eq!(host.answer(Request::SetState { state: SUNG.to_vec() }), Reply::StateSet);
    opened(&mut host);
    assert_eq!(host.answer(Request::SetState { state: SUNG.to_vec() }), Reply::StateSet, "undo gives the contents back");
    let at = Instant::now();

    host.tick(at);

    let turned = [SUNG, b", and a verse more"].concat();
    assert_eq!(host.take_edited().into_iter().map(|edited| edited.state).collect::<Vec<_>>(), vec![turned.clone()]);
    host.tick(at + HOLDING_CHECKED_AFTER);
    host.tick(at + 3 * HOLDING_CHECKED_AFTER);
    assert_eq!(contents(&mut host), turned, "not given the undone contents again");
    assert!(!host.take_contents_not_held());
}
