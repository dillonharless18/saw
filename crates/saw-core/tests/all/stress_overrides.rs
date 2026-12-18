use std::collections::BTreeMap;

use crate::common;

use common::{new_session, saved_json};
use saw_core::{MOST_KEPT_WORD_STRESSES, Project, Session, StressOverride};
use serde_json::json;

type ByLanguage = BTreeMap<String, BTreeMap<String, String>>;

fn by_language(entries: &[(&str, &str, &str)]) -> ByLanguage {
    let mut all = ByLanguage::new();
    for (language, word, digits) in entries {
        all.entry(language.to_string()).or_default().insert(word.to_string(), digits.to_string());
    }
    all
}

fn marked(language: &str, word: &str, digits: &str) -> StressOverride {
    StressOverride::new(language, word, digits).unwrap()
}

#[test]
fn a_new_project_has_no_stress_overrides() {
    assert!(new_session().project().stress_overrides().is_empty());
}

#[test]
fn an_override_is_set_by_language_and_is_no_step_to_undo() {
    let mut s = new_session();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert_eq!(s.set_stress_override(marked("en", "desert", "01")), Ok(true));

    assert_eq!(s.project().stress_overrides(), &by_language(&[("en", "desert", "01")]));
    assert!(s.has_unsaved_changes());
    assert_eq!(s.undo().unwrap(), None, "no step to undo");
    assert_eq!(s.project().stress_overrides().len(), 1);
}

#[test]
fn setting_a_word_again_replaces_its_override_and_the_same_override_is_no_change() {
    let mut s = new_session();
    s.set_stress_override(marked("en", "desert", "01")).unwrap();

    assert_eq!(s.set_stress_override(marked("en", "desert", "10")), Ok(true));
    assert_eq!(s.set_stress_override(marked("en", "desert", "10")), Ok(false));

    assert_eq!(s.project().stress_overrides(), &by_language(&[("en", "desert", "10")]));
}

#[test]
fn no_stresses_clears_the_word_and_a_language_left_empty_goes() {
    let mut s = new_session();
    s.set_stress_override(marked("en", "desert", "01")).unwrap();
    s.set_stress_override(marked("es", "vamo", "10")).unwrap();

    assert_eq!(s.set_stress_override(marked("en", "desert", "")), Ok(true));
    assert_eq!(s.set_stress_override(marked("en", "desert", "")), Ok(false));

    assert_eq!(s.project().stress_overrides(), &by_language(&[("es", "vamo", "10")]));
}

#[test]
fn the_stresses_claude_kept_in_the_song_are_not_overrides_and_are_left_alone() {
    let mut file = saved_json(&Project::demo());
    file["word_stresses"] = json!({ "en": { "desert": "10" } });
    let mut s = Session::new(Project::from_file_text(&file.to_string()).unwrap());

    s.set_stress_override(marked("en", "desert", "01")).unwrap();

    assert_eq!(s.project().word_stresses_to_move().in_language("en"), BTreeMap::from([("desert".to_string(), "10".to_string())]));
    assert_eq!(s.project().stress_overrides(), &by_language(&[("en", "desert", "01")]));
}

#[test]
fn an_override_that_is_not_a_language_a_word_or_stress_digits_is_refused() {
    assert!(StressOverride::new("English", "desert", "01").is_err());
    assert!(StressOverride::new("en", "two words", "11").is_err());
    assert!(StressOverride::new("en", "", "1").is_err());
    assert!(StressOverride::new("en", &"a".repeat(49), "1").is_err());
    assert!(StressOverride::new("en", "desert", "13").is_err());
    assert!(StressOverride::new("en", "desert", &"1".repeat(17)).is_err());
}

#[test]
fn the_overrides_are_saved_with_the_project_and_come_back() {
    let mut s = new_session();
    s.set_stress_override(marked("en", "desert", "01")).unwrap();
    s.set_stress_override(marked("es", "vamo", "10")).unwrap();

    let back = Project::from_file_text(&s.project().to_file_text()).unwrap();

    assert_eq!(saved_json(s.project())["stress_overrides"], json!({ "en": { "desert": "01" }, "es": { "vamo": "10" } }));
    assert_eq!(back.stress_overrides(), s.project().stress_overrides());
    assert_eq!(&back, s.project());
}

#[test]
fn none_is_left_out_of_the_file() {
    assert_eq!(saved_json(&Project::demo()).get("stress_overrides"), None);
}

#[test]
fn an_unreadable_override_is_dropped_when_the_file_opens_and_the_rest_are_kept() {
    let mut file = saved_json(&Project::demo());
    file["stress_overrides"] = json!({ "en": { "desert": "01", "bad": "13", "n": 7 }, "English": { "yeah": "1" }, "es": "x" });

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert_eq!(opened.stress_overrides(), &by_language(&[("en", "desert", "01")]));
}

#[test]
fn a_new_word_past_the_most_kept_is_refused_but_a_kept_one_can_still_change_or_go() {
    let mut s = new_session();
    for at in 0..MOST_KEPT_WORD_STRESSES {
        s.set_stress_override(marked("en", &format!("w{at}"), "1")).unwrap();
    }

    assert!(s.set_stress_override(marked("en", "desert", "01")).is_err());
    assert_eq!(s.set_stress_override(marked("en", "w0", "0")), Ok(true));
    assert_eq!(s.set_stress_override(marked("en", "w1", "")), Ok(true));
    assert_eq!(s.set_stress_override(marked("en", "desert", "01")), Ok(true));
}
