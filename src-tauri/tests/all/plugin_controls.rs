use std::thread;
use std::time::Duration;

use saw_core::{Command, PluginRef, Session, TrackId};
use saw_engine::{EngineHandle, create_engine};
use saw_lib::plugin_helpers::{ControlsChanged, HelperStart, PLUGINS_START_WITHIN, PluginHelpers, edits_into};
use saw_plugin_host::{Deadline, QUIET_CLOSES_A_STEP};

use crate::common::{SAMPLE_RATE, project_playing, the_fake_helper};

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
    opened_with(|track| vec![Command::AddTrackEffect { track, effect: plugin(FAKE_QUIETER) }, Command::AddTrackEffect { track, effect: plugin(id) }])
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
    assert!(open.helpers.effect_controls_of(open.track, 0).is_err());
    assert!(open.helpers.set_effect_controls(open.track, 0, &[(LEVEL, 0.5)]).is_err());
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
    let listed = open.helpers.effect_controls_of(open.track, 1).expect("the helper answers");
    assert_eq!(listed.iter().map(|control| control.name.as_str()).collect::<Vec<_>>(), vec!["Level", "Param 2"]);
    let changed = open.helpers.set_effect_controls(open.track, 1, &[(LEVEL, 0.5)]).expect("the controls are set");
    let effect = PluginRef { id: FAKE_CONTROLS.to_string(), state: HALF.to_vec() };
    assert_eq!(changed, ControlsChanged { window_edits: Vec::new(), set: Command::SetTrackEffect { track: open.track, place: 1, effect } });
    open.recorded(changed);
    assert_eq!(open.settled_after_quiet(), Vec::new(), "the set makes no second step");
}
