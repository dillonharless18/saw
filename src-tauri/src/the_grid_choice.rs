use saw_core::{Grid, Project, Session, TimeSignature};

use crate::grid_set;
use crate::testing::{app_state_on_an_engine, page_json};

const SAMPLE_RATE: u32 = 48_000;

fn a_new_project() -> Session {
    Session::new(Project::new(120.0, TimeSignature::new(4, 4)))
}

#[test]
fn a_new_project_shows_a_sixteenth_grid_and_setting_it_again_changes_nothing() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let view = page_json(grid_set(&state, 240).unwrap());

    assert_eq!(view["gridTicks"], 240);
    assert_eq!(view["unsaved"], false, "already 1/16: no change");
}

#[test]
fn an_eighth_grid_shows_and_marks_the_project_unsaved_with_no_step_to_undo() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let view = page_json(grid_set(&state, 480).unwrap());

    assert_eq!(view["gridTicks"], 480);
    assert_eq!(view["unsaved"], true);
    let mut session = state.session.lock().unwrap();
    assert_eq!(session.undo().unwrap(), None, "no step to undo");
    assert_eq!(session.project().grid(), Grid::Eighth);
}

#[test]
fn ticks_that_are_no_grid_step_are_refused_and_change_nothing() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let refused = grid_set(&state, 300).err();

    assert_eq!(refused.as_deref(), Some("300 ticks is not a Grid step"));
    let session = state.session.lock().unwrap();
    assert_eq!(session.project().grid(), Grid::Sixteenth);
    assert!(!session.has_unsaved_changes());
}
