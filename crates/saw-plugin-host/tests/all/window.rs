use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use saw_plugin_host::{Edit, Edited, Format, Frame, Host, NoteAt, Plugin, QUIET_CLOSES_A_STEP, Refused, Reply, Request, Setup, no_pump};

use crate::common::{FAKE_TONE, loaded, loaded_with};

const FAKE_KNOB: &str = "fake:knob";
const FULL: [u8; 4] = 1.0f32.to_le_bytes();
const HALF: [u8; 4] = 0.5f32.to_le_bytes();
const QUARTER: [u8; 4] = 0.25f32.to_le_bytes();

static CLOSED: AtomicUsize = AtomicUsize::new(0);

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
fn a_change_left_in_a_window_closed_before_it_is_taken_makes_no_edit() {
    let mut host = loaded(FAKE_KNOB);
    assert_eq!(open_window(&mut host), Reply::WindowOpened);
    assert_eq!(host.answer(Request::CloseWindow), Reply::WindowClosed);
    assert_eq!(ticked(&mut host), Vec::<Vec<u8>>::new());
    host.tick(Instant::now() + QUIET_CLOSES_A_STEP);
    assert_eq!(states(&mut host), Vec::<Vec<u8>>::new());
}

#[test]
fn a_plugin_is_asked_to_close_its_window_and_one_with_none_is_answered_all_the_same() {
    let mut host = loaded_unreadable_after_its_window_opens();
    assert_eq!(host.answer(Request::CloseWindow), Reply::WindowClosed);
    assert_eq!(CLOSED.load(Ordering::Relaxed), 1);
    assert_eq!(loaded(FAKE_TONE).answer(Request::CloseWindow), Reply::WindowClosed);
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

struct ReadableUntilItsWindowOpens {
    readable: bool,
    edits: Vec<Edit>,
}

impl Plugin for ReadableUntilItsWindowOpens {
    fn render(&mut self, _notes: &[NoteAt], out: &mut [Frame]) {
        out.fill(Frame::SILENCE);
    }

    fn state(&self) -> Result<Vec<u8>, Refused> {
        if self.readable {
            Ok(FULL.to_vec())
        } else {
            Err(Refused("the state cannot be read".to_string()))
        }
    }

    fn set_state(&mut self, _state: &[u8]) -> Result<(), Refused> {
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
        self.readable = false;
        self.edits.extend([Edit::Began, Edit::Changed, Edit::Ended]);
        Ok(())
    }

    fn edits(&mut self) -> Vec<Edit> {
        std::mem::take(&mut self.edits)
    }

    fn close_window(&mut self) {
        CLOSED.fetch_add(1, Ordering::Relaxed);
    }
}

fn load_readable_until_its_window(_name: &str, _setup: Setup) -> Result<Box<dyn Plugin>, Refused> {
    Ok(Box::new(ReadableUntilItsWindowOpens { readable: true, edits: Vec::new() }))
}

const READABLE_UNTIL_ITS_WINDOW: Format = Format { prefix: "unreadable", load: load_readable_until_its_window, pump: no_pump };

fn loaded_unreadable_after_its_window_opens() -> Host {
    let mut host = loaded_with(READABLE_UNTIL_ITS_WINDOW, "unreadable:knob");
    assert_eq!(open_window(&mut host), Reply::WindowOpened);
    host
}

#[test]
fn known_bug_85_a_state_that_cannot_be_read_after_a_step_is_an_edit_to_an_empty_state() {
    let mut host = loaded_unreadable_after_its_window_opens();
    assert_eq!(ticked(&mut host), vec![Vec::<u8>::new()]);
}

#[test]
fn known_bug_85_a_state_that_cannot_be_read_is_answered_as_an_empty_state() {
    let mut host = loaded_unreadable_after_its_window_opens();
    assert_eq!(host.answer(Request::GetState), Reply::State { state: Vec::new() });
}
