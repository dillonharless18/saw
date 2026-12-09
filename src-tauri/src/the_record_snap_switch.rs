use saw_core::{Project, Session, TimeSignature};

use crate::record_snap_set;
use crate::testing::{app_state_on_an_engine, page_json};

const SAMPLE_RATE: u32 = 48_000;

fn a_new_project() -> Session {
    Session::new(Project::new(120.0, TimeSignature::new(4, 4)))
}

#[test]
fn setting_snap_off_in_a_new_project_changes_nothing_and_shows_it_off() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let view = page_json(record_snap_set(&state, false).unwrap());

    assert_eq!(view["recordSnap"], false);
    assert_eq!(view["unsaved"], false, "already off: no change");
}

#[test]
fn turning_snap_on_shows_it_on_and_unsaved_with_no_step_to_undo() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let view = page_json(record_snap_set(&state, true).unwrap());

    assert_eq!(view["recordSnap"], true);
    assert_eq!(view["unsaved"], true);
    let mut session = state.session.lock().unwrap();
    assert_eq!(session.undo().unwrap(), None, "no step to undo");
    assert!(session.project().record_snap());
}
