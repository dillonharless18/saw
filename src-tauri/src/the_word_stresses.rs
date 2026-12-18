use std::collections::BTreeMap;

use saw_core::{Project, Session, TimeSignature};

use crate::testing::{app_state_on_an_engine, page_json};
use crate::{word_stresses_keep, word_stresses_kept};

const SAMPLE_RATE: u32 = 48_000;

fn a_new_project() -> Session {
    Session::new(Project::new(120.0, TimeSignature::new(4, 4)))
}

fn stresses(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(word, digits)| (word.to_string(), digits.to_string())).collect()
}

#[test]
fn a_new_project_has_no_word_stresses_kept() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    assert!(word_stresses_kept(&state, "en").unwrap().is_empty());
}

#[test]
fn kept_stresses_are_read_back_in_their_language_and_leave_the_project_unsaved_with_no_step_to_undo() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let view = page_json(word_stresses_keep(&state, "en", stresses(&[("gonna", "10")])).unwrap());

    assert_eq!(view["unsaved"], true);
    assert_eq!(word_stresses_kept(&state, "en").unwrap(), stresses(&[("gonna", "10")]));
    assert!(word_stresses_kept(&state, "es").unwrap().is_empty());
    assert_eq!(state.session.lock().unwrap().undo().unwrap(), None, "no step to undo");
}

#[test]
fn a_word_that_cannot_be_kept_is_dropped_and_the_rest_are_kept() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    word_stresses_keep(&state, "en", stresses(&[("gonna", "10"), ("two words", "11"), (&"a".repeat(49), "1")])).unwrap();

    assert_eq!(word_stresses_kept(&state, "en").unwrap(), stresses(&[("gonna", "10")]));
}

#[test]
fn a_language_that_is_not_a_language_is_refused_and_nothing_is_kept() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let Err(refused) = word_stresses_keep(&state, "English", stresses(&[("gonna", "10")])) else { panic!("a bad language was taken") };

    assert!(refused.contains("is not a language"), "{refused}");
    assert!(word_stresses_kept(&state, "English").unwrap().is_empty());
}
