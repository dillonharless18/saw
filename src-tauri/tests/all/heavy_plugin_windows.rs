use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use saw_engine::{AT_THE_RUNS_START, Instrument, NoteEvent, Stereo};
use saw_plugin_host::fake::HEAVY_STATE_BYTES;
use saw_plugin_host::link::Helper;
use saw_plugin_host::{Deadline, Reply, Request};

use crate::common::{A4, BLOCK_FRAMES, FAKE_HEAVY, LONG_ENOUGH_FOR_A_BUSY_MACHINE, LOUD, first_sounding, in_a_helper_with};

const DEADLINE: Duration = Duration::from_millis(150);
const BETWEEN_SLICES: Duration = Duration::from_millis(5);

struct Played {
    slices: usize,
    silent: usize,
}

fn played_while<T>(mut instrument: impl Instrument, work: impl FnOnce() -> T) -> (Played, T) {
    let done = AtomicBool::new(false);
    thread::scope(|scope| {
        let ended_even_by_a_panic = Done(&done);
        let playing = scope.spawn(|| {
            let mut block = [Stereo::SILENCE; BLOCK_FRAMES];
            let mut played = Played { slices: 0, silent: 0 };
            instrument.hear(AT_THE_RUNS_START, NoteEvent::On { pitch: A4, velocity: LOUD });
            while !done.load(Ordering::Acquire) {
                instrument.process(&mut block);
                played.slices += 1;
                played.silent += usize::from(first_sounding(&block).is_none());
                thread::sleep(BETWEEN_SLICES);
            }
            played
        });
        let worked = work();
        drop(ended_even_by_a_panic);
        (playing.join().expect("the playing thread ends"), worked)
    })
}

fn window_opened(helper: &mut Helper) {
    let reply = helper.answer(&Request::OpenWindow { title: "Heavy".to_string() }).expect("the helper answers");
    assert_eq!(reply, Reply::WindowOpened);
}

fn edit_heard(helper: &mut Helper) -> Vec<usize> {
    let until = Instant::now() + LONG_ENOUGH_FOR_A_BUSY_MACHINE;
    loop {
        let edits = helper.edits();
        if !edits.is_empty() || Instant::now() >= until {
            return edits.into_iter().map(|edited| edited.state.len()).collect();
        }
        thread::sleep(BETWEEN_SLICES);
    }
}

struct Done<'a>(&'a AtomicBool);

impl Drop for Done<'_> {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

#[test]
fn opening_a_plugins_window_during_playback_leaves_no_silent_slice() {
    let (mut helper, instrument) = in_a_helper_with(FAKE_HEAVY, Deadline::Fixed(DEADLINE));
    let (played, ()) = played_while(instrument, || window_opened(&mut helper));
    assert!(played.slices > 1, "only {} slices played", played.slices);
    assert_eq!(played.silent, 0, "{} of {} slices were silent", played.silent, played.slices);
}

#[test]
fn closing_an_edit_step_on_a_large_state_during_playback_leaves_no_silent_slice() {
    let (mut helper, instrument) = in_a_helper_with(FAKE_HEAVY, Deadline::Fixed(DEADLINE));
    let (played, edits) = played_while(instrument, || {
        window_opened(&mut helper);
        edit_heard(&mut helper)
    });
    assert_eq!(edits, vec![HEAVY_STATE_BYTES], "the step closed on the whole large state");
    assert!(played.slices > 1, "only {} slices played", played.slices);
    assert_eq!(played.silent, 0, "{} of {} slices were silent", played.silent, played.slices);
}

#[test]
fn undoing_a_plugins_window_edit_during_playback_leaves_no_silent_slice() {
    let (mut helper, instrument) = in_a_helper_with(FAKE_HEAVY, Deadline::Fixed(DEADLINE));
    let Reply::State { state: before } = helper.answer(&Request::GetState).expect("the helper answers") else { panic!("a state") };
    window_opened(&mut helper);
    let (played, reply) = played_while(instrument, || helper.answer(&Request::SetState { state: before.clone() }).expect("the helper answers"));
    assert_eq!(reply, Reply::StateSet);
    assert_eq!(helper.answer(&Request::GetState).expect("the helper answers"), Reply::State { state: before });
    assert!(played.slices > 1, "only {} slices played", played.slices);
    assert_eq!(played.silent, 0, "{} of {} slices were silent", played.silent, played.slices);
}
