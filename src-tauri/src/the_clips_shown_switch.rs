use saw_core::{Project, Session, TimeSignature};

use crate::clips_shown_set;
use crate::testing::{app_state_on_an_engine, page_json};

const SAMPLE_RATE: u32 = 48_000;

fn a_new_project() -> Session {
    Session::new(Project::new(120.0, TimeSignature::new(4, 4)))
}

#[test]
fn hiding_the_clips_strips_in_a_new_project_changes_nothing_and_shows_them_hidden() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let view = page_json(clips_shown_set(&state, false).unwrap());

    assert_eq!(view["clipsShown"], false);
    assert_eq!(view["unsaved"], false, "already hidden: no change");
}

#[test]
fn showing_the_clips_strips_shows_them_and_unsaved_with_no_step_to_undo() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let view = page_json(clips_shown_set(&state, true).unwrap());

    assert_eq!(view["clipsShown"], true);
    assert_eq!(view["unsaved"], true);
    let mut session = state.session.lock().unwrap();
    assert_eq!(session.undo().unwrap(), None, "no step to undo");
    assert!(session.project().clips_shown());
}
