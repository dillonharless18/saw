use std::thread;
use std::time::{Duration, Instant};

use saw_core::tool_input::PluginControlsAsked;
use saw_core::{Command, ControlsChanged, HeldIn, PluginRef, Session, SettingsChange, TrackChange, TrackChangeError, StripKey, TrackId};
use saw_engine::{EngineHandle, create_engine};
use saw_lib::effect_knobs::effect_knobs_of;
use saw_lib::plugin_controls::{controls_for_the_core, controls_set_through, told_unless_known};
use saw_lib::plugin_helpers::{HelperStart, PLUGINS_START_WITHIN, PluginHelpers, edits_into};
use saw_plugin_host::link::Helper;
use saw_plugin_host::{Deadline, QUIET_CLOSES_A_STEP, Request};

use crate::common::{SAMPLE_RATE, in_a_helper_with, project_playing, the_fake_helper};

const FAKE_CONTROLS: &str = "fake:controls";
const FAKE_KNOB: &str = "fake:knob";
const FAKE_QUIETER: &str = "fake:quieter";
const LEVEL: u32 = 0;
const UNNAMED: u32 = 1;
const METER: u32 = 2;
const FULL: [u8; 4] = 1.0f32.to_le_bytes();
const HALF: [u8; 4] = 0.5f32.to_le_bytes();
const LONG_ENOUGH_FOR_A_BUSY_MACHINE: Duration = Duration::from_secs(5);

struct Open {
    session: Session,
    track: TrackId,
    helpers: PluginHelpers,
    engine: EngineHandle,
}

fn plugin(id: &str) -> PluginRef {
    PluginRef { id: id.to_string(), state: FULL.to_vec() }
}

fn opened_with(commands: impl Fn(TrackId) -> Vec<Command>) -> Open {
    let (project, track) = project_playing(Vec::new());
    let mut session = Session::new(project);
    session.edit(commands(track)).expect("the plugins are set");
    let (mut engine, _processor) = create_engine(SAMPLE_RATE);
    let start = HelperStart { program: the_fake_helper().to_path_buf(), sample_rate: SAMPLE_RATE, deadline: Deadline::Fixed(LONG_ENOUGH_FOR_A_BUSY_MACHINE), starts_within: PLUGINS_START_WITHIN };
    let mut helpers = PluginHelpers::new(start);
    helpers.follow(session.project(), &mut engine);
    Open { session, track, helpers, engine }
}

fn playing(id: &str) -> Open {
    opened_with(|track| vec![Command::SetTrackInstrument { track, instrument: Some(plugin(id)) }])
}

fn through(id: &str) -> Open {
    opened_with(|track| vec![Command::AddEffect { strip: StripKey::Track(track), effect: plugin(FAKE_QUIETER) }, Command::AddEffect { strip: StripKey::Track(track), effect: plugin(id) }])
}

impl Open {
    fn recorded(&mut self, changed: ControlsChanged) {
        let mut commands = changed.window_edits;
        commands.push(changed.set);
        for command in commands {
            assert!(edits_into(&mut self.session, vec![command]), "the change is taken");
        }
        self.helpers.follow(self.session.project(), &mut self.engine);
    }

    fn settled_after_quiet(&mut self) -> Vec<Command> {
        thread::sleep(QUIET_CLOSES_A_STEP);
        self.helpers.settle()
    }
}

#[test]
fn the_shell_lists_an_instruments_settable_controls() {
    let mut open = playing(FAKE_CONTROLS);
    let listed = open.helpers.controls_of(open.track).expect("the helper answers");
    let ids: Vec<u32> = listed.iter().map(|control| control.id).collect();
    assert_eq!(ids, vec![LEVEL, UNNAMED]);
}

#[test]
fn an_instruments_controls_set_through_the_shell_give_the_command_that_records_its_new_state() {
    let mut open = playing(FAKE_CONTROLS);
    let changed = open.helpers.set_controls(open.track, &[(LEVEL, 0.5), (UNNAMED, 0.25)]).expect("the controls are set");
    let instrument = Some(PluginRef { id: FAKE_CONTROLS.to_string(), state: HALF.to_vec() });
    assert_eq!(changed, ControlsChanged { window_edits: Vec::new(), set: Command::SetTrackInstrument { track: open.track, instrument } });
    open.recorded(changed);
    assert_eq!(open.helpers.state_of(open.track).expect("the helper answers"), HALF.to_vec());
    assert_eq!(open.settled_after_quiet(), Vec::new(), "the set makes no second step");
}

#[test]
fn a_refused_set_comes_back_in_words_and_changes_nothing() {
    let mut open = playing(FAKE_CONTROLS);
    let error = open.helpers.set_controls(open.track, &[(LEVEL, 0.5), (METER, 0.5)]).expect_err("the meter is read-only");
    assert!(error.to_string().contains(&METER.to_string()), "{error}");
    assert_eq!(open.helpers.state_of(open.track).expect("the helper answers"), FULL.to_vec());
}

#[test]
fn a_track_with_no_plugin_has_no_controls_to_list_or_set() {
    let mut open = opened_with(|_| Vec::new());
    assert!(open.helpers.controls_of(open.track).is_err());
    assert!(open.helpers.set_controls(open.track, &[(LEVEL, 0.5)]).is_err());
    assert!(open.helpers.effect_controls_of(StripKey::Track(open.track), 0).is_err());
    assert!(open.helpers.set_effect_controls(StripKey::Track(open.track), 0, &[(LEVEL, 0.5)]).is_err());
}

#[test]
fn a_window_edit_made_before_a_set_comes_back_first_as_its_own_command() {
    let mut open = playing(FAKE_KNOB);
    open.helpers.open_window(open.track, "Knob").expect("the window opens and turns the knob");
    let changed = open.helpers.set_controls(open.track, &[]).expect("an empty set is taken");
    let turned = Some(PluginRef { id: FAKE_KNOB.to_string(), state: HALF.to_vec() });
    let recorded = |instrument: Option<PluginRef>| Command::SetTrackInstrument { track: open.track, instrument };
    assert_eq!(changed, ControlsChanged { window_edits: vec![recorded(turned.clone())], set: recorded(turned) });
}

#[test]
fn the_shell_lists_and_sets_an_effects_controls_by_its_place() {
    let mut open = through(FAKE_CONTROLS);
    let listed = open.helpers.effect_controls_of(StripKey::Track(open.track), 1).expect("the helper answers");
    assert_eq!(listed.iter().map(|control| control.name.as_str()).collect::<Vec<_>>(), vec!["Level", "Param 2"]);
    let changed = open.helpers.set_effect_controls(StripKey::Track(open.track), 1, &[(LEVEL, 0.5)]).expect("the controls are set");
    let effect = PluginRef { id: FAKE_CONTROLS.to_string(), state: HALF.to_vec() };
    assert_eq!(changed, ControlsChanged { window_edits: Vec::new(), set: Command::SetEffect { strip: StripKey::Track(open.track), place: 1, effect } });
    open.recorded(changed);
    assert_eq!(open.settled_after_quiet(), Vec::new(), "the set makes no second step");
}

fn names_known(open: &mut Open) -> Vec<(HeldIn, Vec<String>)> {
    open.helpers.controls_read().into_iter().map(|read| (read.held_in, read.controls.into_iter().map(|control| control.name).collect())).collect()
}

fn told(open: &mut Open) {
    let read = open.helpers.controls_read();
    told_unless_known(&mut open.session, controls_for_the_core(read, &[]));
}

fn asked(place: u32) -> PluginControlsAsked {
    PluginControlsAsked { track: "Track".to_string(), place, words: String::new() }
}

#[test]
fn the_controls_of_every_running_plugin_are_read_once_started_and_reach_claude_through_the_session() {
    let mut open = opened_with(|track| vec![Command::SetTrackInstrument { track, instrument: Some(plugin(FAKE_CONTROLS)) }, Command::AddEffect { strip: StripKey::Track(track), effect: plugin(FAKE_QUIETER) }]);
    let names = |names: &[&str]| names.iter().map(|name| (*name).to_string()).collect::<Vec<_>>();

    let the_effects_slot = HeldIn::EffectSlot(open.session.project().tracks()[0].strip.effect_slots[0].id);
    assert_eq!(names_known(&mut open), vec![(HeldIn::Instrument(open.track), names(&["Level", "Param 2"])), (the_effects_slot, names(&[]))]);

    told(&mut open);
    assert_eq!(
        open.session.plugin_controls(&asked(0)).expect("the instrument's controls are known"),
        "\"fake:controls\", the instrument on \"Track\", has 1 control:\nLevel: 0 to 1 gain, now 1\nIt also has 1 slot whose name says nothing of what it does (such as \"Param 2\"), left out. \
         A plugin may offer a control by name only once the user assigns it to a slot in the plugin's window (in IK Multimedia's plugins: right-click the control, then Automate); read the controls again once the user has. Some plugins still give an assigned slot no name, and then it cannot be set.\n"
    );
}

#[test]
fn a_controls_value_is_read_again_once_a_set_changes_the_plugin() {
    let mut open = playing(FAKE_CONTROLS);
    told(&mut open);
    let changed = open.helpers.set_controls(open.track, &[(LEVEL, 0.5)]).expect("the controls are set");
    open.recorded(changed);

    told(&mut open);

    assert!(open.session.plugin_controls(&asked(0)).expect("the controls are known").contains("Level: 0 to 1 gain, now 0.5"));
}

fn controls_changed_within(helper: &mut Helper, within: Duration) -> bool {
    let by = Instant::now() + within;
    while Instant::now() < by {
        if helper.controls_changed() {
            return true;
        }
        thread::sleep(Duration::from_millis(10));
    }
    false
}

#[test]
fn a_plugin_that_says_its_controls_changed_is_heard_by_the_shell_and_a_plain_set_is_not() {
    let (mut helper, _instrument) = in_a_helper_with(FAKE_CONTROLS, Deadline::Fixed(LONG_ENOUGH_FOR_A_BUSY_MACHINE));
    helper.answer(&Request::SetControls { settings: vec![(LEVEL, 0.5)] }).expect("the level is set");
    assert!(!controls_changed_within(&mut helper, QUIET_CLOSES_A_STEP));

    helper.answer(&Request::SetControls { settings: vec![(UNNAMED, 0.25)] }).expect("the blank slot is set, and the fake relists");

    assert!(controls_changed_within(&mut helper, LONG_ENOUGH_FOR_A_BUSY_MACHINE));
    assert!(!helper.controls_changed(), "it is heard once");
}

#[test]
fn a_controls_value_is_read_again_once_undo_gives_the_plugin_its_state_back() {
    let mut open = playing(FAKE_CONTROLS);
    let changed = open.helpers.set_controls(open.track, &[(LEVEL, 0.5)]).expect("the controls are set");
    open.recorded(changed);
    told(&mut open);

    open.session.undo().expect("the set is undone");
    open.helpers.follow(open.session.project(), &mut open.engine);
    told(&mut open);

    assert!(open.session.plugin_controls(&asked(0)).expect("the controls are known").contains("Level: 0 to 1 gain, now 1"));
}

#[test]
fn a_plugin_that_stopped_has_no_controls_known() {
    let mut open = playing(FAKE_CONTROLS);
    assert_eq!(open.helpers.controls_read().len(), 1);
    open.helpers.stop(open.track, &mut open.engine);
    assert_eq!(open.helpers.controls_read(), Vec::new());
}

fn set_as_claude_does(session: &mut Session, helpers: &mut PluginHelpers, change: TrackChange) -> Result<SettingsChange, TrackChangeError> {
    let asked = session.controls_asked(&change).expect("a set of controls")?;
    let changed = controls_set_through(helpers, &asked.to_set);
    session.take_controls_set(&asked, changed)
}

fn claude_set(open: &mut Open, place: u32, said: &str) -> Result<SettingsChange, TrackChangeError> {
    told(open);
    let Open { session, helpers, .. } = open;
    set_as_claude_does(session, helpers, TrackChange::SetPluginControls { track: "Track", place, said })
}

fn effect_state(open: &Open, place: usize) -> Vec<u8> {
    open.session.project().tracks()[0].strip.effects[place].state.clone()
}

#[test]
fn claude_sets_an_instruments_controls_through_its_helper_as_one_undo_step_that_undo_gives_back() {
    let mut open = playing(FAKE_CONTROLS);

    let made = claude_set(&mut open, 0, "Level 0.5").expect("the controls are set");

    assert!(made.changes[0].contains("Level 0.5 gain (was 1 gain)"), "{:?}", made.changes);
    assert_eq!(open.helpers.state_of(open.track).expect("the helper answers"), HALF.to_vec());
    assert_eq!(open.settled_after_quiet(), Vec::new(), "the set makes no second step");
    open.session.undo().expect("the step undoes");
    open.helpers.follow(open.session.project(), &mut open.engine);
    assert_eq!(open.helpers.state_of(open.track).expect("the helper answers"), FULL.to_vec());
}

#[test]
fn claude_sets_an_effects_controls_through_its_helper_by_its_place() {
    let mut open = through(FAKE_CONTROLS);

    claude_set(&mut open, 2, "Level 0.5").expect("the controls are set");

    assert_eq!(effect_state(&open, 1), HALF.to_vec());
    assert_eq!(open.settled_after_quiet(), Vec::new(), "the set makes no second step");
    open.session.undo().expect("the step undoes");
    assert_eq!(effect_state(&open, 1), FULL.to_vec());
}

type KnobsListed = Vec<(u64, Vec<(String, f64)>)>;

fn knobs_the_page_lists(open: &Open) -> KnobsListed {
    let listed = serde_json::to_value(effect_knobs_of(&open.session)).expect("the page's words");
    let knobs_of = |effect: &serde_json::Value| {
        let knobs = effect["knobs"].as_array().expect("knobs").iter();
        knobs.map(|knob| (knob["name"].as_str().expect("a name").to_string(), knob["value"].as_f64().expect("a value"))).collect()
    };
    listed.as_array().expect("a list").iter().map(|effect| (effect["place"].as_u64().expect("a place"), knobs_of(effect))).collect()
}

fn level(place: u64, value: f64) -> (u64, Vec<(String, f64)>) {
    (place, vec![("Level".to_string(), value)])
}

fn edited_by_hand(open: &mut Open, edit: Command) {
    open.session.edit(vec![edit]).expect("the edit is taken");
    open.helpers.follow(open.session.project(), &mut open.engine);
}

#[test]
fn a_plugins_knobs_stay_listed_for_the_page_when_the_effect_above_it_is_removed_by_hand() {
    let mut open = through(FAKE_CONTROLS);
    told(&mut open);
    let strip = StripKey::Track(open.track);
    assert_eq!(knobs_the_page_lists(&open), vec![level(1, 1.0)]);

    edited_by_hand(&mut open, Command::RemoveEffect { strip, place: 0 });

    assert_eq!(knobs_the_page_lists(&open), vec![level(0, 1.0)]);
}

#[test]
fn a_plugins_knobs_stay_listed_for_the_page_when_it_is_moved_above_another_effect_by_hand() {
    let mut open = through(FAKE_CONTROLS);
    told(&mut open);
    let strip = StripKey::Track(open.track);

    edited_by_hand(&mut open, Command::MoveEffect { strip, place: 1, to_strip: strip, to_place: 0 });

    assert_eq!(knobs_the_page_lists(&open), vec![level(0, 1.0)]);
}

#[test]
fn two_of_one_plugin_swapped_by_hand_each_keep_their_own_knobs_values() {
    let half = || PluginRef { id: FAKE_CONTROLS.to_string(), state: HALF.to_vec() };
    let mut open = opened_with(|track| vec![Command::AddEffect { strip: StripKey::Track(track), effect: plugin(FAKE_CONTROLS) }, Command::AddEffect { strip: StripKey::Track(track), effect: half() }]);
    told(&mut open);
    let strip = StripKey::Track(open.track);
    assert_eq!(knobs_the_page_lists(&open), vec![level(0, 1.0), level(1, 0.5)]);

    edited_by_hand(&mut open, Command::MoveEffect { strip, place: 1, to_strip: strip, to_place: 0 });

    assert_eq!(knobs_the_page_lists(&open), vec![level(0, 0.5), level(1, 1.0)], "before the helpers are read again");
    told(&mut open);
    assert_eq!(knobs_the_page_lists(&open), vec![level(0, 0.5), level(1, 1.0)], "and after");
}

#[test]
fn a_plugins_knobs_stay_listed_when_the_watcher_looks_while_its_strips_chain_restarts() {
    let mut open = through(FAKE_CONTROLS);
    told(&mut open);
    open.session.edit(vec![Command::RemoveEffect { strip: StripKey::Track(open.track), place: 0 }]).expect("the edit is taken");

    let starts = open.helpers.planned(open.session.project(), &mut open.engine);
    told(&mut open);
    assert_eq!(knobs_the_page_lists(&open), vec![level(0, 1.0)], "while the new chain starts");

    let _only_starts_were_planned = open.helpers.handed_over(open.session.project(), starts.started(), &mut open.engine);
    told(&mut open);
    assert_eq!(knobs_the_page_lists(&open), vec![level(0, 1.0)], "and once it runs");
}

#[test]
fn a_plugins_knobs_stay_listed_for_the_page_when_removing_the_effect_above_it_is_undone() {
    let mut open = through(FAKE_CONTROLS);
    told(&mut open);
    let strip = StripKey::Track(open.track);
    edited_by_hand(&mut open, Command::RemoveEffect { strip, place: 0 });

    open.session.undo().expect("the removal is undone");
    open.helpers.follow(open.session.project(), &mut open.engine);

    assert_eq!(knobs_the_page_lists(&open), vec![level(1, 1.0)]);
}

#[test]
fn a_plugin_below_one_that_did_not_start_is_read_under_its_own_slot() {
    let mut open = opened_with(|track| vec![Command::AddEffect { strip: StripKey::Track(track), effect: plugin("fake:not-a-plugin") }, Command::AddEffect { strip: StripKey::Track(track), effect: plugin(FAKE_CONTROLS) }]);
    let its_slot = HeldIn::EffectSlot(open.session.project().tracks()[0].strip.effect_slots[1].id);

    assert_eq!(names_known(&mut open), vec![(its_slot, vec!["Level".to_string(), "Param 2".to_string()])]);
}

#[test]
fn claude_is_told_to_try_again_when_setting_a_plugin_while_its_strips_chain_restarts() {
    let mut open = through(FAKE_CONTROLS);
    told(&mut open);
    open.session.edit(vec![Command::RemoveEffect { strip: StripKey::Track(open.track), place: 0 }]).expect("the edit is taken");
    let starts = open.helpers.planned(open.session.project(), &mut open.engine);

    let refused = {
        let Open { session, helpers, .. } = &mut open;
        set_as_claude_does(session, helpers, TrackChange::SetPluginControls { track: "Track", place: 1, said: "Level 0.5" }).expect_err("the old chain still runs")
    };

    assert_eq!(refused.to_string(), "nothing was changed: the plugin did not take the controls: its strip's effects are restarting. Try again in a moment.");
    assert_eq!(effect_state(&open, 0), FULL.to_vec());
    let _only_starts_were_planned = open.helpers.handed_over(open.session.project(), starts.started(), &mut open.engine);
    claude_set(&mut open, 1, "Level 0.5").expect("the controls are set once the new chain runs");
    assert_eq!(effect_state(&open, 0), HALF.to_vec());
}

#[test]
fn a_chain_waiting_to_restart_for_another_project_says_nothing_under_the_old_projects_slots() {
    let mut open = through(FAKE_CONTROLS);
    told(&mut open);
    let half = || PluginRef { id: FAKE_CONTROLS.to_string(), state: HALF.to_vec() };
    let (project, track) = project_playing(Vec::new());
    let mut another = Session::new(project);
    another.edit(vec![Command::AddEffect { strip: StripKey::Track(track), effect: half() }, Command::AddEffect { strip: StripKey::Track(track), effect: half() }]).expect("the plugins are set");
    assert_eq!(another.project().tracks()[0].strip.effect_slots[1], open.session.project().tracks()[0].strip.effect_slots[1], "the same slot id in both projects");

    let starts = open.helpers.planned_for_another_project(another.project(), &mut open.engine);
    open.session = another;
    told(&mut open);
    assert_eq!(knobs_the_page_lists(&open), vec![], "while the new project's plugins start");

    let _only_starts_were_planned = open.helpers.handed_over(open.session.project(), starts.started(), &mut open.engine);
    told(&mut open);
    assert_eq!(knobs_the_page_lists(&open), vec![level(0, 0.5), level(1, 0.5)]);
}

#[test]
fn a_helper_lent_out_to_be_asked_reads_as_busy_and_running_until_it_is_given_back() {
    let mut open = playing(FAKE_CONTROLS);
    let mut lent = open.helpers.instrument_lent(open.track).expect("the helper is lent");

    let Err(busy) = open.helpers.instrument_lent(open.track) else { panic!("the helper is out") };
    assert!(busy.to_string().contains("still busy"), "{busy}");
    assert_eq!((open.helpers.stopped(), open.helpers.missing()), (Vec::new(), Vec::new()), "a lent helper is neither stopped nor missing");
    assert_eq!(open.helpers.settle(), Vec::new(), "settling passes a lent helper by");

    let edited = lent.controls_set(&[(LEVEL, 0.5)]);
    let changed = open.helpers.controls_were_set(lent, edited).expect("the helper comes back with its set");

    assert_eq!(changed.set, Command::SetTrackInstrument { track: open.track, instrument: Some(PluginRef { id: FAKE_CONTROLS.to_string(), state: HALF.to_vec() }) });
    assert_eq!(open.helpers.state_of(open.track).expect("the helper answers again"), HALF.to_vec());
}

#[test]
fn plugins_lent_out_when_another_project_opens_with_the_same_tracks_and_plugins_come_back_to_nothing_and_their_sets_are_refused() {
    let mut open = through(FAKE_CONTROLS);
    let mut lent = open.helpers.lent_to_settle();
    lent.extend(open.helpers.instrument_lent(open.track));
    assert!(!lent.is_empty(), "the plugins are lent out");
    let _started_afresh = open.helpers.planned_for_another_project(open.session.project(), &mut open.engine);

    for mut lent in lent {
        let edited = lent.controls_set(&[(LEVEL, 0.5)]);
        assert_eq!(open.helpers.controls_were_set(lent, edited), Err(saw_core::CHANGED_WHILE_SET.to_string()));
    }
}

#[test]
fn a_helper_lent_out_whose_plugin_was_taken_off_meanwhile_comes_back_to_nothing_and_its_set_is_refused() {
    let mut open = playing(FAKE_CONTROLS);
    let mut lent = open.helpers.instrument_lent(open.track).expect("the helper is lent");
    let track = open.track;
    open.helpers.stop(track, &mut open.engine);

    let edited = lent.controls_set(&[(LEVEL, 0.5)]);
    let refused = open.helpers.controls_were_set(lent, edited).expect_err("its place is gone");

    assert_eq!(refused, saw_core::CHANGED_WHILE_SET);
}
