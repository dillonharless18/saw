use std::time::Duration;

use saw_core::{Command, PluginRef, Session, StripKey, TrackId};
use saw_engine::{EngineHandle, create_engine};
use saw_lib::plugin_helpers::{HelperStart, PLUGINS_START_WITHIN, PluginHelpers, edits_into, the_windows_settled_into};
use saw_plugin_host::{Deadline, Pressed};

use crate::common::{SAMPLE_RATE, project_playing, the_fake_helper};

const FAKE_KNOB: &str = "fake:knob";
const FAKE_QUIETER: &str = "fake:quieter";
const FAKE_TYPIST: &str = "fake:typist";
const FULL: [u8; 4] = 1.0f32.to_le_bytes();
const HALF: [u8; 4] = 0.5f32.to_le_bytes();
const QUARTER: [u8; 4] = 0.25f32.to_le_bytes();
const TITLE: &str = "Track: Knob";
const COPY: &str = "Track copy";
const LONG_ENOUGH_FOR_A_BUSY_MACHINE: Duration = Duration::from_secs(5);

fn effect(id: &str, state: &[u8]) -> PluginRef {
    PluginRef { id: id.to_string(), state: state.to_vec() }
}

struct Open {
    session: Session,
    track: TrackId,
    helpers: PluginHelpers,
    engine: EngineHandle,
}

fn a_track_through(effects: &[PluginRef]) -> Open {
    let (project, track) = project_playing(Vec::new());
    let mut session = Session::new(project);
    for effect in effects {
        session.edit(vec![Command::AddEffect { strip: StripKey::Track(track), effect: effect.clone() }]).expect("the effect is added");
    }
    let point = session.save_point();
    session.mark_saved(point);
    let (helpers, engine) = helpers_following(&session);
    Open { session, track, helpers, engine }
}

fn helpers_following(session: &Session) -> (PluginHelpers, EngineHandle) {
    let (mut engine, _processor) = create_engine(SAMPLE_RATE);
    let start = HelperStart { program: the_fake_helper().to_path_buf(), sample_rate: SAMPLE_RATE, deadline: Deadline::Fixed(LONG_ENOUGH_FOR_A_BUSY_MACHINE), starts_within: PLUGINS_START_WITHIN };
    let mut helpers = PluginHelpers::new(start);
    helpers.follow(session.project(), &mut engine);
    (helpers, engine)
}

impl Open {
    fn effects(&self) -> Vec<PluginRef> {
        self.session.project().tracks().iter().find(|t| t.id == self.track).expect("the track").strip.effects.clone()
    }

    fn window_turned(&mut self, place: usize) {
        self.helpers.open_effect_window(StripKey::Track(self.track), place, TITLE).expect("the window opens");
    }

    fn settled(&mut self) -> bool {
        let edits = self.helpers.settle();
        let taken = edits_into(&mut self.session, edits);
        self.helpers.follow(self.session.project(), &mut self.engine);
        taken
    }
}

#[test]
fn a_change_in_an_effects_window_is_one_undo_step_on_that_effect_and_marks_the_project_unsaved() {
    let mut open = a_track_through(&[effect(FAKE_QUIETER, &[]), effect(FAKE_KNOB, &FULL)]);
    open.window_turned(1);

    assert!(open.settled());

    assert!(open.session.has_unsaved_changes());
    assert_eq!(open.effects(), vec![effect(FAKE_QUIETER, &[]), effect(FAKE_KNOB, &HALF)]);
    open.session.undo().expect("a step to undo");
    assert_eq!(open.effects(), vec![effect(FAKE_QUIETER, &[]), effect(FAKE_KNOB, &FULL)]);
    assert!(!open.session.has_unsaved_changes());
}

#[test]
fn a_bus_effect_runs_while_playing_and_a_change_in_its_window_is_kept_on_that_bus() {
    let (project, _) = project_playing(Vec::new());
    let mut session = Session::new(project);
    session.edit(vec![Command::AddBus { name: "Drums".to_string() }]).expect("the bus is made");
    let bus = session.project().buses()[0].id;
    session.edit(vec![Command::AddEffect { strip: StripKey::Bus(bus), effect: effect(FAKE_KNOB, &FULL) }]).expect("the effect is added");
    let (mut helpers, _engine) = helpers_following(&session);

    helpers.open_effect_window(StripKey::Bus(bus), 0, "Drums: Knob").expect("the bus's effect runs, so its window opens");
    let edits = helpers.settle();

    assert!(edits_into(&mut session, edits));
    assert_eq!(session.project().bus_with(bus).expect("the bus").strip.effects, vec![effect(FAKE_KNOB, &HALF)]);
}

#[test]
fn undoing_a_change_in_an_effects_window_gives_the_running_effect_its_state_back_and_makes_no_new_step() {
    let mut open = a_track_through(&[effect(FAKE_KNOB, &FULL)]);
    open.window_turned(0);
    open.settled();

    open.session.undo().expect("a step to undo");
    open.helpers.follow(open.session.project(), &mut open.engine);

    assert!(!open.settled(), "giving the state back makes no new step");
    open.window_turned(0);
    open.settled();
    assert_eq!(open.effects(), vec![effect(FAKE_KNOB, &HALF)], "the same running effect, turned again from its state given back");
    open.window_turned(0);
    open.settled();
    assert_eq!(open.effects(), vec![effect(FAKE_KNOB, &QUARTER)]);
}

#[test]
fn a_track_duplicated_after_a_change_in_an_effects_window_plays_the_copy_through_that_change() {
    let mut open = a_track_through(&[effect(FAKE_QUIETER, &[]), effect(FAKE_KNOB, &FULL)]);
    open.window_turned(1);
    let track = open.track;

    the_windows_settled_into(&mut open.session, &mut open.helpers);
    open.session.edit(vec![Command::DuplicateTrack { track, name: COPY.to_string() }]).expect("the track is duplicated");
    open.helpers.follow(open.session.project(), &mut open.engine);

    open.track = open.session.project().tracks().iter().find(|t| t.name == COPY).expect("the copy").id;
    assert_eq!(open.effects(), vec![effect(FAKE_QUIETER, &[]), effect(FAKE_KNOB, &HALF)]);
    open.window_turned(1);
    open.settled();
    assert_eq!(open.effects(), vec![effect(FAKE_QUIETER, &[]), effect(FAKE_KNOB, &QUARTER)], "the copy's running effect started from the change");
    open.session.undo().expect("the copy's turn to undo");
    assert_eq!(open.effects(), vec![effect(FAKE_QUIETER, &[]), effect(FAKE_KNOB, &HALF)]);
    open.session.undo().expect("the copy to undo");
    assert!(open.session.project().tracks().iter().all(|t| t.name != COPY), "one undo takes the copy away");
    open.track = track;
    assert_eq!(open.effects(), vec![effect(FAKE_QUIETER, &[]), effect(FAKE_KNOB, &HALF)], "and leaves the change in the window");
}

#[test]
fn settling_with_no_change_in_an_effects_window_leaves_the_project_saved() {
    let mut open = a_track_through(&[effect(FAKE_KNOB, &FULL)]);
    assert!(!open.settled());
    assert!(!open.session.has_unsaved_changes());
}

#[test]
fn an_effect_window_in_a_place_with_no_effect_does_not_open() {
    let mut open = a_track_through(&[effect(FAKE_KNOB, &FULL)]);
    let error = open.helpers.open_effect_window(StripKey::Track(open.track), 1, TITLE).expect_err("no effect in place 2");
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
}

#[test]
fn space_in_an_effects_window_comes_back_to_saw() {
    let mut open = a_track_through(&[effect(FAKE_QUIETER, &HALF), effect(FAKE_TYPIST, &[])]);
    open.window_turned(1);
    let until = std::time::Instant::now() + LONG_ENOUGH_FOR_A_BUSY_MACHINE;
    let mut keys: Vec<Pressed> = Vec::new();
    while keys.is_empty() && std::time::Instant::now() < until {
        keys.extend(open.helpers.window_keys());
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(keys.first().map(|pressed| pressed.code.as_str()), Some("Space"));
}
