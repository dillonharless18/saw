use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::Instant;

use saw_plugin_host::audio_unit::{self, AudioUnitPlugin};
use saw_plugin_host::{Edit, Edited, Frame, Host, Plugin, Reply, Request, Setup};

use crate::common::{LONG_ENOUGH_TO_BE_TOLD, MOST_FRAMES_A_BLOCK, SAMPLE_RATE, loaded_with};

const DELAY_CODES: &str = "aufx:dely:appl";
const DELAY_TIME: u32 = 0;
const A_LONGER_DELAY: f32 = 0.5;
const STATES_READ_WHILE_RENDERING: usize = 200;
const STATES_TAKEN_WHILE_RENDERING: usize = 200;

fn delay() -> AudioUnitPlugin {
    AudioUnitPlugin::load(DELAY_CODES, Setup { sample_rate: SAMPLE_RATE, most_frames_a_block: MOST_FRAMES_A_BLOCK }).expect("AUDelay loads")
}

fn edits_heard(plugin: &mut AudioUnitPlugin) -> Vec<Edit> {
    let until = Instant::now() + LONG_ENOUGH_TO_BE_TOLD;
    let mut heard = Vec::new();
    while heard.is_empty() && Instant::now() < until {
        audio_unit::pump();
        heard = plugin.edits();
    }
    heard
}

#[test]
fn a_control_turned_as_its_window_turns_it_is_heard_as_a_change() {
    let mut delay = delay();
    assert_eq!(delay.edits(), Vec::new());
    delay.turn_parameter(DELAY_TIME, A_LONGER_DELAY).expect("the delay time turns");
    assert!(edits_heard(&mut delay).contains(&Edit::Changed));
}

#[test]
fn a_whole_state_taken_in_is_heard_as_replaced() {
    let mut delay = delay();
    let state = delay.state().expect("its state is read");
    delay.set_state(&state).expect("its own state is taken");
    assert!(edits_heard(&mut delay).contains(&Edit::Replaced));
}

fn every_edit_heard_for_a_while(plugin: &mut AudioUnitPlugin) -> Vec<Edit> {
    let until = Instant::now() + LONG_ENOUGH_TO_BE_TOLD;
    let mut heard = Vec::new();
    while Instant::now() < until {
        audio_unit::pump();
        heard.extend(plugin.edits());
    }
    heard
}

#[test]
fn a_whole_state_taken_in_is_heard_once_so_waiting_for_it_leaves_nothing_for_the_next_change() {
    let mut delay = delay();
    let state = delay.state().expect("its state is read");
    delay.set_state(&state).expect("its own state is taken");
    assert_eq!(every_edit_heard_for_a_while(&mut delay), vec![Edit::Replaced]);
}

fn ticked_until_edited(host: &mut Host) -> Vec<Edited> {
    let until = Instant::now() + LONG_ENOUGH_TO_BE_TOLD;
    loop {
        audio_unit::pump();
        host.tick(Instant::now());
        let edited = host.take_edited();
        if !edited.is_empty() || Instant::now() >= until {
            return edited;
        }
    }
}

#[test]
fn a_state_taken_in_through_the_host_makes_no_edit() {
    let mut host = loaded_with(audio_unit::FORMAT, &format!("au:{DELAY_CODES}"));
    let Reply::State { state } = host.answer(Request::GetState) else { panic!("a state") };
    assert_eq!(host.answer(Request::SetState { state }), Reply::StateSet);
    assert_eq!(ticked_until_edited(&mut host), Vec::<Edited>::new());
}

fn rendered_until(plugin: &mut AudioUnitPlugin, done: &AtomicBool, first_block: Sender<()>) {
    let mut out = vec![Frame::SILENCE; MOST_FRAMES_A_BLOCK];
    plugin.render(&[], &mut out);
    let _the_test_may_have_stopped_waiting = first_block.send(());
    while !done.load(Ordering::Acquire) {
        plugin.render(&[], &mut out);
    }
}

#[test]
fn an_audio_units_state_is_read_beside_it_while_it_renders_on_another_thread() {
    let mut delay = delay();
    let alongside = delay.alongside().expect("an Audio Unit is read beside its render");
    let done = AtomicBool::new(false);
    thread::scope(|scope| {
        let (first_block, rendering_begun) = channel();
        let rendering = scope.spawn(|| rendered_until(&mut delay, &done, first_block));
        rendering_begun.recv().expect("the render thread renders a block before any state is handed over");
        let states: Vec<_> = (0..STATES_READ_WHILE_RENDERING).map(|_| alongside.state().map(|state| state.len())).collect();
        done.store(true, Ordering::Release);
        rendering.join().expect("the render thread ends");
        assert!(states.iter().all(|bytes| bytes.as_ref().is_ok_and(|bytes| *bytes > 0)), "{states:?}");
    });
}

fn delay_time(plugin: &AudioUnitPlugin) -> f32 {
    plugin.parameters().into_iter().find(|parameter| parameter.id == DELAY_TIME).expect("a delay time").value
}

#[test]
fn an_audio_unit_takes_a_changed_state_beside_it_while_it_renders_on_another_thread() {
    let mut delay = delay();
    let before = delay.state().expect("its state");
    let first_time = delay_time(&delay);
    delay.turn_parameter(DELAY_TIME, A_LONGER_DELAY).expect("the delay time turns");
    assert_ne!(delay_time(&delay), first_time, "the delay time changed");
    let longer = delay.state().expect("its longer state");
    let mut alongside = delay.alongside().expect("an Audio Unit is given its state beside its render");
    let done = AtomicBool::new(false);
    thread::scope(|scope| {
        let (first_block, rendering_begun) = channel();
        let rendering = scope.spawn(|| rendered_until(&mut delay, &done, first_block));
        rendering_begun.recv().expect("the render thread renders a block before any state is handed over");
        let taken: Vec<_> = (0..STATES_TAKEN_WHILE_RENDERING)
            .flat_map(|_| [alongside.set_state(&longer), alongside.set_state(&before)])
            .collect();
        done.store(true, Ordering::Release);
        rendering.join().expect("the render thread ends");
        assert!(taken.iter().all(Result::is_ok), "{taken:?}");
    });
    assert_eq!(delay_time(&delay), first_time);
}
