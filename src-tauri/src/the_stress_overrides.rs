use saw_core::{Project, Session, TimeSignature};
use serde_json::json;

use crate::stress_override_set;
use crate::testing::{app_state_on_an_engine, page_json};

const SAMPLE_RATE: u32 = 48_000;

fn a_new_project() -> Session {
    Session::new(Project::new(120.0, TimeSignature::new(4, 4)))
}

#[test]
fn a_new_project_shows_no_stress_overrides() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let view = page_json(stress_override_set(&state, "en", "desert", "").unwrap());

    assert_eq!(view["stressOverrides"], json!({}));
    assert_eq!(view["unsaved"], false);
}

#[test]
fn a_marked_word_shows_in_the_view_leaves_the_project_unsaved_and_is_no_step_to_undo() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let view = page_json(stress_override_set(&state, "en", "desert", "01").unwrap());

    assert_eq!(view["stressOverrides"], json!({ "en": { "desert": "01" } }));
    assert_eq!(view["unsaved"], true);
    assert_eq!(state.session.lock().unwrap().undo().unwrap(), None, "no step to undo");
}

#[test]
fn no_stresses_clears_the_mark() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);
    stress_override_set(&state, "en", "desert", "01").unwrap();

    let view = page_json(stress_override_set(&state, "en", "desert", "").unwrap());

    assert_eq!(view["stressOverrides"], json!({}));
}

#[test]
fn a_mark_that_is_not_a_language_word_and_stresses_is_refused_and_nothing_changes() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let Err(language) = stress_override_set(&state, "English", "desert", "01") else { panic!("a bad language was taken") };
    let Err(stresses) = stress_override_set(&state, "en", "desert", "13") else { panic!("bad stresses were taken") };

    assert!(language.contains("is not a language"), "{language}");
    assert!(stresses.contains("cannot be marked"), "{stresses}");
    assert!(state.session.lock().unwrap().project().stress_overrides().is_empty());
}
