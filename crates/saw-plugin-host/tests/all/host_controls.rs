use std::time::Instant;

use saw_plugin_host::{Edited, Host, Parameter, QUIET_CLOSES_A_STEP, Reply, Request};

use crate::common::{FAKE_TONE, loaded};

const FAKE_CONTROLS: &str = "fake:controls";
const FAKE_KNOB: &str = "fake:knob";
const LEVEL: u32 = 0;
const UNNAMED: u32 = 1;
const METER: u32 = 2;
const HALF: [u8; 4] = 0.5f32.to_le_bytes();

fn controls(host: &mut Host) -> Vec<Parameter> {
    match host.answer(Request::Controls) {
        Reply::Controls { controls } => controls,
        other => panic!("controls, not {other:?}"),
    }
}

fn set(host: &mut Host, settings: &[(u32, f32)]) -> Reply {
    host.answer(Request::SetControls { settings: settings.to_vec() })
}

fn state(host: &mut Host) -> Vec<u8> {
    match host.answer(Request::GetState) {
        Reply::State { state } => state,
        other => panic!("a state, not {other:?}"),
    }
}

fn edited_after_quiet(host: &mut Host) -> Vec<Edited> {
    host.tick(Instant::now());
    host.tick(Instant::now() + QUIET_CLOSES_A_STEP);
    host.take_edited()
}

fn value_of(controls: &[Parameter], id: u32) -> f32 {
    controls.iter().find(|control| control.id == id).map(|control| control.value).expect("the control is listed")
}

fn refusal(reply: Reply) -> String {
    match reply {
        Reply::Refused { reason } => reason,
        other => panic!("refused, not {other:?}"),
    }
}

#[test]
fn the_host_lists_only_the_controls_it_may_set_with_their_names_ranges_and_values() {
    let listed = controls(&mut loaded(FAKE_CONTROLS));
    let ids: Vec<u32> = listed.iter().map(|control| control.id).collect();
    assert_eq!(ids, vec![LEVEL, UNNAMED]);
    let level = &listed[0];
    assert_eq!((level.name.as_str(), level.unit.as_str(), level.least, level.most, level.value), ("Level", "gain", 0.0, 1.0, 1.0));
    assert!(listed.iter().all(|control| control.writable));
}

#[test]
fn a_plugin_with_no_controls_lists_none() {
    assert_eq!(controls(&mut loaded(FAKE_TONE)), Vec::new());
}

#[test]
fn with_no_plugin_loaded_controls_are_refused() {
    let mut host = crate::common::host_with_the_fake();
    assert!(refusal(host.answer(Request::Controls)).contains("no plugin"));
    assert!(refusal(set(&mut host, &[(LEVEL, 0.5)])).contains("no plugin"));
}

#[test]
fn controls_set_together_change_the_plugin_and_the_reply_holds_its_new_state() {
    let mut host = loaded(FAKE_CONTROLS);
    let reply = set(&mut host, &[(LEVEL, 0.5), (UNNAMED, 0.25)]);
    assert_eq!(reply, Reply::ControlsSet { edited: Edited { state: HALF.to_vec(), latency_frames: 0, tail_frames: 0 } });
    let listed = controls(&mut host);
    assert_eq!((value_of(&listed, LEVEL), value_of(&listed, UNNAMED)), (0.5, 0.25));
    assert_eq!(state(&mut host), HALF.to_vec());
}

#[test]
fn a_set_the_host_made_is_no_window_edit_afterwards() {
    let mut host = loaded(FAKE_CONTROLS);
    set(&mut host, &[(LEVEL, 0.25)]);
    assert_eq!(edited_after_quiet(&mut host), Vec::new());
}

#[test]
fn a_window_edit_not_yet_ticked_when_controls_are_set_stays_its_own_edit() {
    let mut host = loaded(FAKE_KNOB);
    assert_eq!(host.answer(Request::OpenWindow { title: "Knob".to_string() }), Reply::WindowOpened);
    let Reply::ControlsSet { edited } = set(&mut host, &[]) else { panic!("set") };
    assert_eq!(edited.state, HALF.to_vec());
    let edits: Vec<Vec<u8>> = host.take_edited().into_iter().map(|edited| edited.state).collect();
    assert_eq!(edits, vec![HALF.to_vec()]);
    assert_eq!(edited_after_quiet(&mut host), Vec::new());
}

#[test]
fn a_set_naming_a_control_the_host_may_not_set_sets_nothing() {
    let mut host = loaded(FAKE_CONTROLS);
    for unsettable in [METER, 99] {
        let reason = refusal(set(&mut host, &[(LEVEL, 0.25), (unsettable, 0.5)]));
        assert!(reason.contains(&unsettable.to_string()), "{reason}");
    }
    assert_eq!(value_of(&controls(&mut host), LEVEL), 1.0);
    assert_eq!(edited_after_quiet(&mut host), Vec::new());
}

#[test]
fn a_value_outside_a_controls_range_sets_nothing() {
    let mut host = loaded(FAKE_CONTROLS);
    for wrong in [1.5, -0.1, f32::NAN] {
        let reason = refusal(set(&mut host, &[(UNNAMED, 0.5), (LEVEL, wrong)]));
        assert!(reason.contains("Level"), "{reason}");
    }
    let listed = controls(&mut host);
    assert_eq!((value_of(&listed, LEVEL), value_of(&listed, UNNAMED)), (1.0, 0.0));
    assert_eq!(state(&mut host), 1.0f32.to_le_bytes().to_vec());
}

#[test]
fn a_set_of_the_ends_of_a_range_is_taken() {
    let mut host = loaded(FAKE_CONTROLS);
    assert!(matches!(set(&mut host, &[(LEVEL, 0.0), (UNNAMED, 1.0)]), Reply::ControlsSet { .. }));
    assert_eq!(state(&mut host), 0.0f32.to_le_bytes().to_vec());
}



#[test]
fn a_plugin_that_says_its_controls_changed_is_told_of_once_and_a_turn_of_a_named_control_is_not() {
    let mut host = loaded(FAKE_CONTROLS);
    let _ = set(&mut host, &[(LEVEL, 0.5)]);
    host.tick(Instant::now());
    assert!(!host.take_relisted());

    let _ = set(&mut host, &[(UNNAMED, 0.25)]);
    host.tick(Instant::now());
    assert!(host.take_relisted());
    assert!(!host.take_relisted());
}
