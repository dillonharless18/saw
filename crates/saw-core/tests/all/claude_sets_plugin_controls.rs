use std::cell::RefCell;

use saw_core::{Command, ControlSet, ControlsChanged, ControlsToSet, PluginPlace, PluginRef, Session, TrackChange, TrackId, controls_set_asked};

use crate::plugin_controls::{EQ, SAMPLER, all_read, eq_controls, keys_with_a_sampler_an_eq_and_a_delay, sampler_controls};

fn set(id: u32, value: f32, change: &str) -> ControlSet {
    ControlSet { id, value, change: change.to_string() }
}

fn refusal(said: &str) -> String {
    controls_set_asked(&eq_controls(), said).expect_err("the controls are refused").to_string()
}

fn eq_state_on(keys: TrackId, state: u8) -> Command {
    Command::SetTrackEffect { track: keys, place: 0, effect: PluginRef { id: EQ.to_string(), state: vec![state] } }
}

fn eq_state_now(session: &Session, keys: TrackId) -> Vec<u8> {
    session.project().tracks().iter().find(|track| track.id == keys).expect("Keys is there").effects[0].state.clone()
}

fn with_controls_read() -> (Session, TrackId) {
    let (mut session, keys) = keys_with_a_sampler_an_eq_and_a_delay();
    session.know_plugin_controls(all_read(keys));
    (session, keys)
}

fn not_asked(_: &ControlsToSet) -> Result<ControlsChanged, String> {
    panic!("nothing is asked of the plugin when the change is refused")
}

fn refused_before_asking(session: &mut Session, place: u32, said: &str) -> String {
    let change = TrackChange::SetPluginControls { track: "Keys", place, said };
    session.change_track_with(change, not_asked).expect_err("the change is refused").to_string()
}

#[test]
fn controls_are_read_by_their_listed_names_in_the_plugins_units_by_value_name_or_on_and_off() {
    assert_eq!(
        controls_set_asked(&eq_controls(), "frequency 2 5000 hz, Gain: -6, Bypass off, type parametric"),
        Ok(vec![
            set(2, 5000.0, "Frequency 2 5000 Hz (was 4000 Hz)"),
            set(1, -6.0, "Gain -6 dB (was 0 dB)"),
            set(3, 0.0, "Bypass off (was on)"),
            set(4, 0.0, "Type Parametric (was Shelf)"),
        ])
    );
}

#[test]
fn a_control_asked_for_as_it_already_is_is_left_out() {
    assert_eq!(controls_set_asked(&eq_controls(), "Gain 0, Frequency 1 1000 Hz, Type Shelf, Bypass on"), Ok(Vec::new()));
}

#[test]
fn a_name_not_listed_is_refused_with_the_names_that_are() {
    assert_eq!(
        refusal("Frequency 300"),
        "\"Frequency 300\" names no control plugin_controls lists. Its controls are: Frequency 1, Gain, Frequency 2, Bypass, Type."
    );
    assert_eq!(
        controls_set_asked(&sampler_controls(), "Parameter 1 0.3").expect_err("an unnamed slot is not listed").to_string(),
        "\"Parameter 1 0.3\" names no control plugin_controls lists. Its controls are: Cutoff."
    );
}

#[test]
fn a_value_that_is_not_the_controls_own_kind_or_is_outside_its_range_is_refused_in_words() {
    assert_eq!(refusal("Gain loud"), "Gain takes a number from -96 to 24 dB, not \"loud\".");
    assert_eq!(refusal("Gain 6 Hz"), "Gain takes a number from -96 to 24 dB, not \"6 Hz\".");
    assert_eq!(refusal("Gain"), "Gain takes a number from -96 to 24 dB, not \"\".");
    assert_eq!(refusal("Gain 30"), "Gain goes from -96 to 24 dB, so it cannot be 30.");
    assert_eq!(refusal("Type Notch"), "Type is one of Parametric, Shelf, not \"Notch\".");
    assert_eq!(refusal("Bypass maybe"), "Bypass is on or off, not \"maybe\".");
    assert_eq!(
        refusal(" , "),
        "no controls were given: give each control's name as plugin_controls lists it, then its value, such as \"Cutoff 1200, Shape Saw\"."
    );
}

#[test]
fn claude_sets_an_effects_controls_through_the_plugin_as_one_carded_undo_step() {
    let (mut session, keys) = with_controls_read();
    let asked = RefCell::new(None);
    let change = TrackChange::SetPluginControls { track: "Keys", place: 1, said: "Gain -6, Type Parametric" };

    let made = session
        .change_track_with(change, |to_set| {
            asked.replace(Some(to_set.clone()));
            Ok(ControlsChanged { window_edits: Vec::new(), set: eq_state_on(keys, 9) })
        })
        .expect("the controls are set");

    assert_eq!(asked.into_inner(), Some(ControlsToSet { track: keys, place: PluginPlace::Effect(0), settings: vec![(1, -6.0), (4, 0.0)] }));
    assert_eq!(made.changes, vec!["Controls of \"Fake EQ\", effect 1 on \"Keys\": Gain -6 dB (was 0 dB), Type Parametric (was Shelf)".to_string()]);
    assert_eq!(made.proposal_set_aside, None);
    assert_eq!(eq_state_now(&session, keys), vec![9]);
    session.undo().expect("the step undoes");
    assert_eq!(eq_state_now(&session, keys), vec![1]);
}

#[test]
fn a_window_edit_still_open_when_claude_sets_controls_is_its_own_step_before_claudes() {
    let (mut session, keys) = with_controls_read();
    let change = TrackChange::SetPluginControls { track: "Keys", place: 1, said: "Gain -6" };

    session
        .change_track_with(change, |_| Ok(ControlsChanged { window_edits: vec![eq_state_on(keys, 5)], set: eq_state_on(keys, 9) }))
        .expect("the controls are set");

    session.undo().expect("Claude's step undoes");
    assert_eq!(eq_state_now(&session, keys), vec![5]);
    session.undo().expect("the window edit undoes");
    assert_eq!(eq_state_now(&session, keys), vec![1]);
}

#[test]
fn an_instrument_plugins_controls_are_place_0() {
    let (mut session, keys) = with_controls_read();
    let asked = RefCell::new(None);
    let instrument = Command::SetTrackInstrument { track: keys, instrument: Some(PluginRef { id: SAMPLER.to_string(), state: vec![7] }) };

    let made = session
        .change_track_with(TrackChange::SetPluginControls { track: "Keys", place: 0, said: "Cutoff 800" }, |to_set| {
            asked.replace(Some(to_set.clone()));
            Ok(ControlsChanged { window_edits: Vec::new(), set: instrument.clone() })
        })
        .expect("the controls are set");

    assert_eq!(asked.into_inner(), Some(ControlsToSet { track: keys, place: PluginPlace::Instrument, settings: vec![(0, 800.0)] }));
    assert_eq!(made.changes, vec!["Controls of \"Fake Sampler\", the instrument on \"Keys\": Cutoff 800 Hz (was 1200 Hz)".to_string()]);
}

#[test]
fn nothing_is_asked_of_the_plugin_when_the_track_place_names_or_values_are_refused_or_already_so() {
    let (mut session, _) = with_controls_read();
    let before = session.project().clone();

    assert_eq!(refused_before_asking(&mut session, 3, "Gain 1"), "nothing was changed: \"Keys\" has 2 effects, so it has no effect 3.");
    assert_eq!(
        refused_before_asking(&mut session, 2, "Gain 1"),
        "nothing was changed: SAW has not read the controls of effect 2 on \"Keys\" yet: the plugin may still be starting, or be missing. Try again in a moment; if it is still not read, tell the user."
    );
    assert_eq!(refused_before_asking(&mut session, 1, "Gain 30"), "nothing was changed: on \"Fake EQ\", Gain goes from -96 to 24 dB, so it cannot be 30.");
    assert_eq!(refused_before_asking(&mut session, 1, "Gain 0"), "nothing was changed: the track is already as asked");
    let unknown = session.change_track_with(TrackChange::SetPluginControls { track: "Bass", place: 0, said: "Gain 1" }, not_asked).expect_err("no such track");
    assert!(unknown.to_string().starts_with("nothing was changed: there is no track named \"Bass\""), "{unknown}");
    assert_eq!(session.project(), &before);
}

#[test]
fn a_set_the_plugin_could_not_make_changes_nothing_and_says_why() {
    let (mut session, keys) = with_controls_read();

    let refused = session
        .change_track_with(TrackChange::SetPluginControls { track: "Keys", place: 1, said: "Gain -6" }, |_| Err("the plugin stopped answering".to_string()))
        .expect_err("the set failed");

    assert_eq!(refused.to_string(), "nothing was changed: the plugin did not take the controls: the plugin stopped answering");
    assert_eq!(eq_state_now(&session, keys), vec![1]);
}

#[test]
fn with_no_plugins_running_a_set_is_refused_in_words() {
    let (mut session, _) = with_controls_read();

    let refused = session.change_track(TrackChange::SetPluginControls { track: "Keys", place: 1, said: "Gain -6" }).expect_err("no plugins run here");

    assert_eq!(refused.to_string(), "nothing was changed: the plugin did not take the controls: no plugins are running here to set");
}
