use saw_core::{LensId, Project, Session, TimeSignature};

use crate::lens_set;
use crate::testing::{app_state_on_an_engine, page_json};

const SAMPLE_RATE: u32 = 48_000;

fn a_new_project() -> Session {
    Session::new(Project::new(120.0, TimeSignature::new(4, 4)))
}

#[test]
fn a_new_project_shows_no_lens_and_picking_none_changes_nothing() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let view = page_json(lens_set(&state, None).unwrap());

    assert_eq!(view["lens"], serde_json::Value::Null);
    assert_eq!(view["unsaved"], false, "already none: no change");
}

#[test]
fn picking_a_lens_shows_it_and_unsaved_with_no_step_to_undo() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let view = page_json(lens_set(&state, Some("jazz")).unwrap());

    assert_eq!(view["lens"], "jazz");
    assert_eq!(view["unsaved"], true);
    let mut session = state.session.lock().unwrap();
    assert_eq!(session.undo().unwrap(), None, "no step to undo");
    assert_eq!(session.project().lens(), Some(&LensId::new("jazz").unwrap()));
}

#[test]
fn a_lens_that_is_not_a_lens_id_is_refused_and_the_project_keeps_its_lens() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let Err(refused) = lens_set(&state, Some("Jazz!")) else { panic!("a bad lens id was taken") };

    assert!(refused.contains("is not a lens"), "{refused}");
    assert_eq!(state.session.lock().unwrap().project().lens(), None);
}
