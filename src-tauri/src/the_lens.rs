use saw_core::{LensBlend, LensId, Project, ProjectLens, Session, TimeSignature};
use serde_json::json;

use crate::lens_set;
use crate::testing::{app_state_on_an_engine, page_json};

const SAMPLE_RATE: u32 = 48_000;

fn a_new_project() -> Session {
    Session::new(Project::new(120.0, TimeSignature::new(4, 4)))
}

fn asked(lens: serde_json::Value) -> Result<ProjectLens, serde_json::Error> {
    serde_json::from_value(lens)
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

    let view = page_json(lens_set(&state, Some(asked(json!("jazz")).unwrap())).unwrap());

    assert_eq!(view["lens"], "jazz");
    assert_eq!(view["unsaved"], true);
    let mut session = state.session.lock().unwrap();
    assert_eq!(session.undo().unwrap(), None, "no step to undo");
    assert_eq!(session.project().lens(), Some(&ProjectLens::from(LensId::new("jazz").unwrap())));
}

#[test]
fn picking_a_blend_shows_its_name_and_parts() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);
    let blend = json!({ "name": "Jazz harmony, Metal groove & drums", "parts": ["jazz.harmony", "metal.groove"] });

    let view = page_json(lens_set(&state, Some(asked(blend.clone()).unwrap())).unwrap());

    assert_eq!(view["lens"], blend);
    let kept = LensBlend::new("Jazz harmony, Metal groove & drums", vec!["jazz.harmony".into(), "metal.groove".into()]).unwrap();
    assert_eq!(state.session.lock().unwrap().project().lens(), Some(&ProjectLens::Blend(kept)));
}

#[test]
fn a_lens_that_is_not_a_lens_id_or_a_blend_is_refused_saying_why() {
    let refused = asked(json!("Jazz!")).unwrap_err().to_string();
    assert!(refused.contains("is not a lens"), "{refused}");

    let refused = asked(json!({ "name": "Two harmonies", "parts": ["jazz.harmony", "rock.harmony"] })).unwrap_err().to_string();
    assert!(refused.contains("one part of each kind"), "{refused}");
}
