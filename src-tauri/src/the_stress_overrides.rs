use saw_core::{Project, Session, TimeSignature};
use serde_json::json;

use crate::{stress_override_set, syllable_split_set, word_way_set};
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

#[test]
fn a_typed_split_shows_in_the_view_leaves_the_project_unsaved_and_from_the_notes_removes_it() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let typed = page_json(syllable_split_set(&state, "en", "tomorrow", "to-mor-row").unwrap());
    let back = page_json(syllable_split_set(&state, "en", "tomorrow", "").unwrap());

    assert_eq!(typed["syllableSplits"], json!({ "en": { "tomorrow": "to-mor-row" } }));
    assert_eq!(typed["unsaved"], true);
    assert_eq!(back["syllableSplits"], json!({}));
}

#[test]
fn a_split_that_does_not_spell_its_word_is_refused_and_nothing_changes() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let Err(refused) = syllable_split_set(&state, "en", "tomorrow", "to-mo-row") else { panic!("a bad split was taken") };

    assert!(refused.contains("cannot be the syllables of"), "{refused}");
    assert!(state.session.lock().unwrap().project().syllable_splits().is_empty());
}

#[test]
fn a_chosen_way_shows_in_the_view_leaves_the_project_unsaved_and_none_forgets_it() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let chosen = page_json(word_way_set(&state, "en", "record", "R EH1 K ER0 D").unwrap());
    let forgotten = page_json(word_way_set(&state, "en", "record", "").unwrap());

    assert_eq!(chosen["wordWays"], json!({ "en": { "record": "R EH1 K ER0 D" } }));
    assert_eq!(chosen["unsaved"], true);
    assert_eq!(forgotten["wordWays"], json!({}));
}

#[test]
fn a_way_that_is_not_the_dictionarys_sounds_is_refused_and_nothing_changes() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let Err(refused) = word_way_set(&state, "en", "record", "REK-erd") else { panic!("a spelling was taken as sounds") };

    assert!(refused.contains("cannot be chosen"), "{refused}");
    assert!(state.session.lock().unwrap().project().word_ways().is_empty());
}
