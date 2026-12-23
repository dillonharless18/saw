use std::time::Instant;

use saw_plugin_host::{Frame, Host, MOST_TURNS, Parameter, QUIET_CLOSES_A_STEP, Reply, Request, TurnAt, Unasked, in_frame_order};

use crate::common::counting::allocations_and_frees_while;
use crate::common::{BLOCK, loaded};

const FAKE_SWEPT: &str = "fake:swept";
const FAKE_SWEPT_UNTOLD_HAND: &str = "fake:swept-untold-hand";
const FAKE_SWEPT_TOLD_HAND: &str = "fake:swept-told-hand";
const LEVEL_BY_HAND: f32 = 0.25;
const LEVEL: u32 = 0;
const CUTOFF: u32 = 1;
const LEVEL_AT_FIRST: f32 = 1.0;
const CUTOFF_AT_FIRST: f32 = 1_000.0;

fn turn(frame: u32, control: u32, value: f32) -> TurnAt {
    TurnAt { frame, control, value }
}

fn rendered_turning(host: &mut Host, turns: &[TurnAt]) -> Vec<Frame> {
    let mut out = vec![Frame::SILENCE; BLOCK];
    host.render_turning(turns, &[], &mut out).expect("a block within the most");
    out
}

fn levels(frames: &[Frame]) -> Vec<f32> {
    frames.iter().map(|frame| frame.left).collect()
}

fn cutoffs(frames: &[Frame]) -> Vec<f32> {
    frames.iter().map(|frame| frame.right).collect()
}

fn held_from(start: usize, value: f32, until: usize) -> Vec<f32> {
    vec![value; until - start]
}

fn controls(host: &mut Host) -> Vec<Parameter> {
    match host.answer(Request::Controls) {
        Reply::Controls { controls } => controls,
        other => panic!("controls, not {other:?}"),
    }
}

fn window_opened(host: &mut Host) {
    assert_eq!(host.answer(Request::OpenWindow { title: "Swept".to_string() }), Reply::WindowOpened);
}

fn settled(host: &mut Host) {
    assert_eq!(host.answer(Request::Settle), Reply::Settled);
}

fn ticked_past_quiet(host: &mut Host) {
    let now = Instant::now();
    host.tick(now);
    host.tick(now + QUIET_CLOSES_A_STEP);
}

fn edited_states(host: &mut Host) -> Vec<Vec<u8>> {
    host.take_edited().into_iter().map(|edited| edited.state).collect()
}

fn state_of(level: f32, cutoff: f32) -> Vec<u8> {
    [level.to_le_bytes(), cutoff.to_le_bytes()].concat()
}

#[test]
fn each_turn_lands_on_its_own_frame_and_the_knob_holds_it_until_the_next() {
    let mut host = loaded(FAKE_SWEPT);
    let heard = levels(&rendered_turning(&mut host, &[turn(0, LEVEL, 0.25), turn(64, LEVEL, 0.5), turn(128, LEVEL, 0.75)]));
    let expected = [held_from(0, 0.25, 64), held_from(64, 0.5, 128), held_from(128, 0.75, BLOCK)].concat();
    assert_eq!(heard, expected);
}

#[test]
fn a_knob_with_no_turn_in_a_run_keeps_the_last_value_it_was_turned_to() {
    let mut host = loaded(FAKE_SWEPT);
    rendered_turning(&mut host, &[turn(500, LEVEL, 0.125)]);
    assert_eq!(levels(&rendered_turning(&mut host, &[])), vec![0.125; BLOCK]);
}

#[test]
fn a_run_with_no_turns_leaves_every_knob_where_it_was() {
    let mut host = loaded(FAKE_SWEPT);
    let heard = rendered_turning(&mut host, &[]);
    assert_eq!((levels(&heard), cutoffs(&heard)), (vec![LEVEL_AT_FIRST; BLOCK], vec![CUTOFF_AT_FIRST; BLOCK]));
}

#[test]
fn two_knobs_turned_in_one_run_each_take_their_own_turns() {
    let mut host = loaded(FAKE_SWEPT);
    let heard = rendered_turning(&mut host, &[turn(10, CUTOFF, 400.0), turn(20, LEVEL, 0.5), turn(30, CUTOFF, 800.0)]);
    assert_eq!(levels(&heard), [held_from(0, LEVEL_AT_FIRST, 20), held_from(20, 0.5, BLOCK)].concat());
    assert_eq!(cutoffs(&heard), [held_from(0, CUTOFF_AT_FIRST, 10), held_from(10, 400.0, 30), held_from(30, 800.0, BLOCK)].concat());
}

#[test]
fn a_knob_that_cannot_ramp_steps_to_each_value_and_is_never_refused() {
    let mut host = loaded(FAKE_SWEPT);
    let cutoff = controls(&mut host).into_iter().find(|control| control.id == CUTOFF).expect("the cutoff is listed");
    assert!(!cutoff.can_ramp);
    let steps: Vec<TurnAt> = (0..8).map(|step| turn(step * 64, CUTOFF, 100.0 * (step + 1) as f32)).collect();
    let heard = cutoffs(&rendered_turning(&mut host, &steps));
    let expected: Vec<f32> = (0..BLOCK).map(|frame| 100.0 * (frame / 64 + 1) as f32).collect();
    assert_eq!(heard, expected);
}

#[test]
fn turns_given_out_of_order_are_put_in_frame_order_and_of_two_on_one_frame_the_later_given_wins() {
    let mut turns = [turn(64, LEVEL, 0.5), turn(0, LEVEL, 0.25), turn(64, LEVEL, 0.75), turn(10, CUTOFF, 300.0)];
    in_frame_order(&mut turns);
    assert_eq!(turns, [turn(0, LEVEL, 0.25), turn(10, CUTOFF, 300.0), turn(64, LEVEL, 0.5), turn(64, LEVEL, 0.75)]);
    let mut host = loaded(FAKE_SWEPT);
    assert_eq!(levels(&rendered_turning(&mut host, &turns)), [held_from(0, 0.25, 64), held_from(64, 0.75, BLOCK)].concat());
}

#[test]
fn a_knob_says_whether_it_is_logarithmic_and_whether_it_can_ramp() {
    let listed = controls(&mut loaded(FAKE_SWEPT));
    let flags: Vec<(u32, bool, bool)> = listed.iter().map(|control| (control.id, control.logarithmic, control.can_ramp)).collect();
    assert_eq!(flags, vec![(LEVEL, false, true), (CUTOFF, true, false)]);
}

#[test]
fn turns_never_make_a_step_in_the_plugins_window_nor_write_its_state_back() {
    let mut host = loaded(FAKE_SWEPT);
    window_opened(&mut host);
    rendered_turning(&mut host, &[turn(0, CUTOFF, 300.0), turn(256, CUTOFF, 600.0)]);
    ticked_past_quiet(&mut host);
    settled(&mut host);
    rendered_turning(&mut host, &[turn(0, LEVEL, 0.5)]);
    settled(&mut host);
    assert_eq!(host.take_unasked(), Vec::new());
}

#[test]
fn after_turns_a_settle_with_nothing_new_still_makes_no_step() {
    let mut host = loaded(FAKE_SWEPT);
    window_opened(&mut host);
    rendered_turning(&mut host, &[turn(0, CUTOFF, 300.0)]);
    settled(&mut host);
    rendered_turning(&mut host, &[]);
    settled(&mut host);
    ticked_past_quiet(&mut host);
    assert_eq!(host.take_unasked(), Vec::new());
}

#[test]
fn a_knob_set_by_hand_while_turns_play_is_still_one_step() {
    let mut host = loaded(FAKE_SWEPT);
    window_opened(&mut host);
    rendered_turning(&mut host, &[turn(0, CUTOFF, 300.0)]);
    let Reply::ControlsSet { edited } = host.answer(Request::SetControls { settings: vec![(LEVEL, 0.5)] }) else { panic!("the level is set") };
    assert_eq!(edited.state, state_of(0.5, 300.0), "the hand's step, holding the value the curve last set");
    rendered_turning(&mut host, &[turn(0, CUTOFF, 600.0)]);
    settled(&mut host);
    assert_eq!(host.take_unasked(), Vec::new(), "the hand's change was its own reply; the curve's after it makes none");
}

#[test]
fn an_edit_the_plugin_reports_from_its_window_while_turns_play_is_still_one_step() {
    let mut host = loaded(FAKE_SWEPT_TOLD_HAND);
    window_opened(&mut host);
    rendered_turning(&mut host, &[turn(0, CUTOFF, 300.0)]);
    window_opened(&mut host);
    rendered_turning(&mut host, &[turn(0, CUTOFF, 600.0)]);
    ticked_past_quiet(&mut host);
    assert_eq!(edited_states(&mut host), vec![state_of(LEVEL_BY_HAND, 600.0)]);
}

#[test]
fn a_hand_that_takes_hold_of_a_knob_in_the_window_is_told_with_the_knob_it_holds() {
    let mut host = loaded(FAKE_SWEPT_TOLD_HAND);
    window_opened(&mut host);
    window_opened(&mut host);
    host.tick(Instant::now());
    let grabbed: Vec<Unasked> = host.take_unasked().into_iter().filter(|unasked| matches!(unasked, Unasked::Grabbed { .. })).collect();
    assert_eq!(grabbed, vec![Unasked::Grabbed { control: LEVEL }]);
    assert_eq!(host.take_unasked(), Vec::new(), "a grab is told once");
}

#[test]
fn a_knob_set_through_saw_or_turned_by_a_curve_is_no_hand_taking_hold_of_it() {
    let mut host = loaded(FAKE_SWEPT);
    window_opened(&mut host);
    rendered_turning(&mut host, &[turn(0, CUTOFF, 300.0)]);
    let Reply::ControlsSet { .. } = host.answer(Request::SetControls { settings: vec![(LEVEL, 0.5)] }) else { panic!("the level is set") };
    ticked_past_quiet(&mut host);
    assert_eq!(host.take_unasked(), Vec::new());
}

#[test]
fn once_turns_have_stopped_a_while_an_edit_the_plugin_never_reports_is_a_step_again() {
    let mut host = loaded(FAKE_SWEPT_UNTOLD_HAND);
    window_opened(&mut host);
    rendered_turning(&mut host, &[turn(0, CUTOFF, 300.0)]);
    ticked_past_quiet(&mut host);
    window_opened(&mut host);
    settled(&mut host);
    assert_eq!(edited_states(&mut host), vec![state_of(LEVEL_BY_HAND, 300.0)]);
}

#[test]
fn an_edit_the_plugin_never_reports_made_while_turns_still_play_makes_no_step() {
    let mut host = loaded(FAKE_SWEPT_UNTOLD_HAND);
    window_opened(&mut host);
    rendered_turning(&mut host, &[turn(0, CUTOFF, 300.0)]);
    window_opened(&mut host);
    settled(&mut host);
    assert_eq!(host.take_unasked(), Vec::new(), "ADR 95: while turns play, a change no one reports is taken for theirs");
}

#[test]
fn rendering_with_turns_allocates_nothing() {
    let mut host = loaded(FAKE_SWEPT);
    let mut out = vec![Frame::SILENCE; BLOCK];
    let turns: Vec<TurnAt> = (0..MOST_TURNS).map(|at| turn((at % BLOCK) as u32, (at % 2) as u32, at as f32)).collect();
    let counted = allocations_and_frees_while(|| {
        host.render_turning(&turns, &[], &mut out).expect("a block within the most");
        host.render_turning(&turns[..3], &[], &mut out).expect("a block within the most");
    });
    assert_eq!(counted, 0);
}
