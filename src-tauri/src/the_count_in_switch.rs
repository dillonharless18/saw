use saw_core::{CountInSwitch, Project, Session, TimeSignature};

use crate::count_in_set;
use crate::testing::{app_state_on_an_engine, page_json};

const SAMPLE_RATE: u32 = 48_000;

fn a_new_project() -> Session {
    Session::new(Project::new(120.0, TimeSignature::new(4, 4)))
}

#[test]
fn a_new_project_shows_the_count_in_on() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let view = page_json(count_in_set(&state, CountInSwitch::On).unwrap());

    assert_eq!(view["countInOn"], true);
    assert_eq!(view["unsaved"], false, "already on: no change");
}

#[test]
fn switching_the_count_in_off_shows_it_off_and_unsaved_with_no_step_to_undo() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let view = page_json(count_in_set(&state, CountInSwitch::Off).unwrap());

    assert_eq!(view["countInOn"], false);
    assert_eq!(view["unsaved"], true);
    let mut session = state.session.lock().unwrap();
    assert_eq!(session.undo().unwrap(), None, "no step to undo");
    assert_eq!(session.project().count_in(), CountInSwitch::Off);
}
