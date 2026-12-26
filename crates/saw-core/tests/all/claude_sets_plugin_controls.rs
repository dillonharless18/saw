use std::cell::RefCell;

use saw_core::{NO_PLUGINS_RUNNING, ON_OR_OFF, Command, ControlSet, ControlsChanged, ControlsToSet, SettingsChange, TrackChangeError, PluginControls, PluginPlace, PluginRef, Session, StripKey, TrackChange, TrackId, controls_set_asked};

use crate::common;
use crate::plugin_controls::{EQ, SAMPLER, all_read, ranged, eq_controls, keys_with_a_sampler_an_eq_and_a_delay, master_eq_read, sampler_controls, held_at, with_an_eq_on_the_master};

fn set(id: u32, value: f32, change: &str) -> ControlSet {
    ControlSet { id, value, change: change.to_string() }
}

fn refusal(said: &str) -> String {
    controls_set_asked(&eq_controls(), said).expect_err("the controls are refused").to_string()
}

fn eq_state_on(keys: TrackId, state: u8) -> Command {
    Command::SetEffect { strip: saw_core::StripKey::Track(keys), place: 0, effect: PluginRef { id: EQ.to_string(), state: vec![state] } }
}

fn eq_state_now(session: &Session, keys: TrackId) -> Vec<u8> {
    session.project().tracks().iter().find(|track| track.id == keys).expect("Keys is there").strip.effects[0].state.clone()
}

fn with_controls_read() -> (Session, TrackId) {
    let (mut session, keys) = keys_with_a_sampler_an_eq_and_a_delay();
    session.know_plugin_controls(all_read(&session, keys));
    (session, keys)
}

trait SetLikeAShell {
    fn set_as_a_shell_does(&mut self, change: TrackChange, set: impl FnOnce(&ControlsToSet) -> Result<ControlsChanged, String>) -> Result<SettingsChange, TrackChangeError>;
}

impl SetLikeAShell for Session {
    fn set_as_a_shell_does(&mut self, change: TrackChange, set: impl FnOnce(&ControlsToSet) -> Result<ControlsChanged, String>) -> Result<SettingsChange, TrackChangeError> {
        match self.controls_asked(&change) {
            None => self.change_track(change),
            Some(asked) => {
                let asked = asked?;
                let changed = set(&asked.to_set);
                self.take_controls_set(&asked, changed)
            }
        }
    }
}

fn not_asked(_: &ControlsToSet) -> Result<ControlsChanged, String> {
    panic!("nothing is asked of the plugin when the change is refused")
}

fn refused_before_asking(session: &mut Session, place: u32, said: &str) -> String {
    let change = TrackChange::SetPluginControls { track: "Keys", place, said };
    session.set_as_a_shell_does(change, not_asked).expect_err("the change is refused").to_string()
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
        "\"Parameter 1 0.3\" names no control plugin_controls lists. Its controls are: Cutoff. It also has 2 slots whose names \
         say nothing of what they do. A plugin may offer a control by name only once the user assigns it to a slot in the plugin's window (in IK Multimedia's plugins: right-click the control, then Automate); read the controls again once the user has. Some plugins still give an assigned slot no name, and then it cannot be set."
    );
}

#[test]
fn a_set_on_a_plugin_of_only_slots_says_a_control_must_be_assigned_to_one_first() {
    let slots = vec![ranged(0, "Parameter 1", 0.0, 1.0, 0.5, "")];
    assert_eq!(
        controls_set_asked(&slots, "Cutoff 0.3").expect_err("no control is listed").to_string(),
        "\"Cutoff 0.3\" names no control plugin_controls lists: it lists none, as no control's name says what it does. It also \
         has 1 slot whose name says nothing of what it does. A plugin may offer a control by name only once the user assigns it to a slot in the plugin's window (in IK Multimedia's plugins: right-click the control, then Automate); read the controls again once the user has. Some plugins still give an assigned slot no name, and then it cannot be set."
    );
    assert_eq!(
        controls_set_asked(&[], "Cutoff 0.3").expect_err("no control is listed").to_string(),
        "\"Cutoff 0.3\" names no control plugin_controls lists: it lists none, as no control's name says what it does."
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
        .set_as_a_shell_does(change, |to_set| {
            asked.replace(Some(to_set.clone()));
            Ok(ControlsChanged { window_edits: Vec::new(), set: eq_state_on(keys, 9) })
        })
        .expect("the controls are set");

    assert_eq!(asked.into_inner(), Some(ControlsToSet { strip: StripKey::Track(keys), place: PluginPlace::Effect(0), held_in: held_at(&session, StripKey::Track(keys), PluginPlace::Effect(0)), plugin: EQ.to_string(), settings: vec![(1, -6.0), (4, 0.0)] }));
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
        .set_as_a_shell_does(change, |_| Ok(ControlsChanged { window_edits: vec![eq_state_on(keys, 5)], set: eq_state_on(keys, 9) }))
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
        .set_as_a_shell_does(TrackChange::SetPluginControls { track: "Keys", place: 0, said: "Cutoff 800" }, |to_set| {
            asked.replace(Some(to_set.clone()));
            Ok(ControlsChanged { window_edits: Vec::new(), set: instrument.clone() })
        })
        .expect("the controls are set");

    assert_eq!(asked.into_inner(), Some(ControlsToSet { strip: StripKey::Track(keys), place: PluginPlace::Instrument, held_in: held_at(&session, StripKey::Track(keys), PluginPlace::Instrument), plugin: SAMPLER.to_string(), settings: vec![(0, 800.0)] }));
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
    assert_eq!(refused_before_asking(&mut session, 1, "Gain 0"), "nothing was changed: those controls are already as asked");
    let unknown = session.set_as_a_shell_does(TrackChange::SetPluginControls { track: "Bass", place: 0, said: "Gain 1" }, not_asked).expect_err("no such track");
    assert!(unknown.to_string().starts_with("nothing was changed: there is no track named \"Bass\""), "{unknown}");
    assert_eq!(session.project(), &before);
}

#[test]
fn a_set_the_plugin_could_not_make_changes_nothing_and_says_why() {
    let (mut session, keys) = with_controls_read();

    let refused = session
        .set_as_a_shell_does(TrackChange::SetPluginControls { track: "Keys", place: 1, said: "Gain -6" }, |_| Err("the plugin stopped answering".to_string()))
        .expect_err("the set failed");

    assert_eq!(refused.to_string(), "nothing was changed: the plugin did not take the controls: the plugin stopped answering");
    assert_eq!(eq_state_now(&session, keys), vec![1]);
}

#[test]
fn with_no_plugins_running_a_set_is_refused_in_words() {
    let (mut session, _) = with_controls_read();

    let refused = session.change_track(TrackChange::SetPluginControls { track: "Keys", place: 1, said: "Gain -6" }).expect_err("no plugins run here");

    assert_eq!(refused.to_string(), format!("nothing was changed: the plugin did not take the controls: {NO_PLUGINS_RUNNING}"));
}

#[test]
fn a_name_that_starts_another_name_is_read_as_the_longer_one_when_it_is_given() {
    let delay = vec![ranged(0, "Delay", 0.0, 1.0, 0.0, ON_OR_OFF), ranged(1, "Delay Time", 0.0, 2.0, 1.0, "s")];

    assert_eq!(
        controls_set_asked(&delay, "delay time 0.5, Delay on"),
        Ok(vec![set(1, 0.5, "Delay Time 0.5 s (was 1 s)"), set(0, 1.0, "Delay on (was off)")])
    );
}

#[test]
fn a_control_named_twice_takes_its_later_value() {
    assert_eq!(controls_set_asked(&eq_controls(), "Gain -6, Gain -3"), Ok(vec![set(1, -3.0, "Gain -3 dB (was 0 dB)")]));
}

#[test]
fn an_open_proposal_stays_open_when_claude_sets_controls() {
    let (mut session, keys) = with_controls_read();
    let open = common::open_proposal_on(&mut session, "Keys", 1).id;

    let made = session
        .set_as_a_shell_does(TrackChange::SetPluginControls { track: "Keys", place: 1, said: "Gain -6" }, |_| Ok(ControlsChanged { window_edits: Vec::new(), set: eq_state_on(keys, 9) }))
        .expect("the controls are set");

    assert_eq!(made.proposal_set_aside, None);
    assert_eq!(session.proposal().map(|proposal| proposal.id), Some(open));
}

#[test]
fn after_a_set_the_values_set_are_known_so_setting_them_back_asks_the_plugin_again() {
    let (mut session, keys) = with_controls_read();
    let set_to = |state| move |_: &ControlsToSet| Ok(ControlsChanged { window_edits: Vec::new(), set: eq_state_on(keys, state) });
    session.set_as_a_shell_does(TrackChange::SetPluginControls { track: "Keys", place: 1, said: "Gain -6" }, set_to(9)).expect("the controls are set");

    let back = session.set_as_a_shell_does(TrackChange::SetPluginControls { track: "Keys", place: 1, said: "Gain 0" }, set_to(1)).expect("set back");

    assert_eq!(back.changes, vec!["Controls of \"Fake EQ\", effect 1 on \"Keys\": Gain 0 dB (was -6 dB)".to_string()]);
}

#[test]
fn a_set_that_leaves_the_plugins_state_as_it_was_records_nothing_and_says_so() {
    let (mut session, keys) = with_controls_read();

    let refused = session
        .set_as_a_shell_does(TrackChange::SetPluginControls { track: "Keys", place: 1, said: "Gain -6" }, |_| Ok(ControlsChanged { window_edits: Vec::new(), set: eq_state_on(keys, 1) }))
        .expect_err("nothing to record");

    assert!(refused.to_string().contains("its saved state is the same as before"), "{refused}");
}

fn master_eq_state(session: &Session) -> Vec<u8> {
    session.project().strip(StripKey::Master).expect("the master is there").effects[0].state.clone()
}

#[test]
fn claude_sets_a_master_effects_controls_with_track_left_empty_as_one_carded_undo_step() {
    let (mut session, _) = with_an_eq_on_the_master();
    session.know_plugin_controls(PluginControls { read: vec![master_eq_read(&session)] });
    let asked = RefCell::new(None);
    let master_eq_set = Command::SetEffect { strip: StripKey::Master, place: 0, effect: PluginRef { id: EQ.to_string(), state: vec![9] } };

    let made = session
        .set_as_a_shell_does(TrackChange::SetPluginControls { track: "", place: 1, said: "Gain -6" }, |to_set| {
            asked.replace(Some(to_set.clone()));
            Ok(ControlsChanged { window_edits: Vec::new(), set: master_eq_set })
        })
        .expect("the controls are set");

    assert_eq!(asked.into_inner(), Some(ControlsToSet { strip: StripKey::Master, place: PluginPlace::Effect(0), held_in: held_at(&session, StripKey::Master, PluginPlace::Effect(0)), plugin: EQ.to_string(), settings: vec![(1, -6.0)] }));
    assert_eq!(made.changes, vec!["Controls of \"Fake EQ\", effect 1 on the master: Gain -6 dB (was 0 dB)".to_string()]);
    assert_eq!(master_eq_state(&session), vec![9]);
    session.undo().expect("the step undoes");
    assert_eq!(master_eq_state(&session), vec![1]);
}

#[test]
fn a_set_on_a_master_place_not_there_is_refused_before_asking_the_plugin() {
    let (mut session, _) = with_an_eq_on_the_master();
    let refused = session.set_as_a_shell_does(TrackChange::SetPluginControls { track: "", place: 0, said: "Gain -6" }, not_asked).expect_err("no instrument");
    assert_eq!(refused.to_string(), "nothing was changed: the master plays no instrument plugin, so it has no place 0.");
}

fn asked_then_changed_meanwhile(meanwhile: impl FnOnce(&mut Session, TrackId)) -> (Session, TrackId, String) {
    let (mut session, keys) = with_controls_read();
    let change = TrackChange::SetPluginControls { track: "Keys", place: 1, said: "Gain -6" };
    let asked = session.controls_asked(&change).expect("a set of controls").expect("the set is wanted");
    meanwhile(&mut session, keys);
    let before = session.project().clone();

    let refused = session.take_controls_set(&asked, Ok(ControlsChanged { window_edits: Vec::new(), set: eq_state_on(keys, 9) })).expect_err("the plugin is no longer there");

    assert_eq!(session.project(), &before, "nothing was recorded");
    (session, keys, refused.to_string())
}

const CHANGED_WHILE_SET: &str = "nothing was changed: the plugin did not take the controls: the plugin was moved, removed or restarted while its controls were being set";

#[test]
fn an_effect_removed_while_the_plugin_was_asked_takes_no_set() {
    let (_, _, refused) = asked_then_changed_meanwhile(|session, keys| {
        session.edit(vec![Command::RemoveEffect { strip: StripKey::Track(keys), place: 0 }]).expect("the effect is removed");
    });
    assert_eq!(refused, CHANGED_WHILE_SET);
}

#[test]
fn an_effect_moved_while_the_plugin_was_asked_takes_no_set_on_the_one_now_in_its_place() {
    let (session, keys, refused) = asked_then_changed_meanwhile(|session, keys| {
        let strip = StripKey::Track(keys);
        session.edit(vec![Command::MoveEffect { strip, place: 0, to_strip: strip, to_place: 1 }]).expect("the effect is moved");
    });
    assert_eq!(refused, CHANGED_WHILE_SET);
    assert_eq!(session.project().tracks().iter().find(|track| track.id == keys).expect("Keys").strip.effects[1].state, vec![1], "the EQ keeps its state");
}

#[test]
fn a_track_deleted_while_the_plugin_was_asked_takes_no_set() {
    let (_, _, refused) = asked_then_changed_meanwhile(|session, keys| {
        session.edit(vec![Command::RemoveTrack { track: keys }]).expect("the track is deleted");
    });
    assert_eq!(refused, CHANGED_WHILE_SET);
}

#[test]
fn a_set_asked_of_anything_but_a_plugins_controls_is_no_set_of_controls() {
    let (session, _) = with_controls_read();
    assert!(session.controls_asked(&TrackChange::Rename { track: "Keys", name: "Piano" }).is_none());
}
