use std::collections::BTreeMap;

use crate::common;

use common::{new_session, saved_json};
use saw_core::{MOST_KEPT_WORD_STRESSES, Project, StressesToKeep};
use serde_json::json;

fn stresses(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(word, digits)| (word.to_string(), digits.to_string())).collect()
}

fn english(pairs: &[(&str, &str)]) -> StressesToKeep {
    StressesToKeep::new("en", stresses(pairs)).unwrap()
}

#[test]
fn a_new_project_keeps_no_word_stresses() {
    assert!(new_session().project().word_stresses("en").is_empty());
}

#[test]
fn kept_stresses_are_read_back_by_language_and_are_no_step_to_undo() {
    let mut s = new_session();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert!(s.keep_word_stresses(english(&[("yeah", "1"), ("gonna", "10")])));

    assert_eq!(s.project().word_stresses("en"), stresses(&[("gonna", "10"), ("yeah", "1")]));
    assert!(s.project().word_stresses("es").is_empty());
    assert!(s.has_unsaved_changes());
    assert_eq!(s.undo().unwrap(), None, "no step to undo");
    assert_eq!(s.project().word_stresses("en").len(), 2);
}

#[test]
fn a_word_already_kept_keeps_its_first_answer_and_keeping_it_again_is_no_change() {
    let mut s = new_session();
    s.keep_word_stresses(english(&[("gonna", "10")]));
    let saved = s.save_point();
    s.mark_saved(saved);

    assert!(!s.keep_word_stresses(english(&[("gonna", "01")])));

    assert_eq!(s.project().word_stresses("en"), stresses(&[("gonna", "10")]));
    assert!(!s.has_unsaved_changes());
}

#[test]
fn the_stresses_are_saved_with_the_project_and_come_back() {
    let mut s = new_session();
    s.keep_word_stresses(english(&[("gonna", "10")]));
    s.keep_word_stresses(StressesToKeep::new("es", stresses(&[("vamo", "10")])).unwrap());

    let back = Project::from_file_text(&s.project().to_file_text()).unwrap();

    assert_eq!(saved_json(s.project())["word_stresses"], json!({ "en": { "gonna": "10" }, "es": { "vamo": "10" } }));
    assert_eq!(&back, s.project());
}

#[test]
fn none_kept_is_left_out_of_the_file() {
    assert_eq!(saved_json(&Project::demo()).get("word_stresses"), None);
}

#[test]
fn an_unreadable_entry_is_dropped_when_the_file_opens_and_the_rest_are_kept() {
    let mut file = saved_json(&Project::demo());
    file["word_stresses"] = json!({ "en": { "gonna": "10", "bad": "13", "two words": "11", "n": 7 }, "English": { "yeah": "1" }, "es": "x" });

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert_eq!(opened.word_stresses("en"), stresses(&[("gonna", "10")]));
    assert!(opened.word_stresses("English").is_empty());
    assert!(opened.word_stresses("es").is_empty());
}

#[test]
fn stresses_that_are_not_a_map_open_as_none() {
    let mut file = saved_json(&Project::demo());
    file["word_stresses"] = json!(["gonna"]);

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert!(opened.word_stresses("en").is_empty());
}

#[test]
fn only_a_short_language_can_be_kept() {
    assert!(StressesToKeep::new("English", stresses(&[("yeah", "1")])).is_err());
    assert!(StressesToKeep::new("e", stresses(&[("yeah", "1")])).is_err());
}

#[test]
fn only_words_with_their_stress_digits_are_kept_and_the_others_dropped() {
    let mut project = Project::demo();
    let mut asked = stresses(&[("rock'n'roll", "102"), ("añejo", "010")]);
    for (word, digits) in [("", "1"), ("two words", "11"), ("yeah", ""), ("oops", "3"), ("long", &"1".repeat(17)), (&"a".repeat(49), "1")] {
        asked.insert(word.to_string(), digits.to_string());
    }

    project.keep_word_stresses(StressesToKeep::new("en", asked).unwrap());

    assert_eq!(project.word_stresses("en"), stresses(&[("añejo", "010"), ("rock'n'roll", "102")]));
}

#[test]
fn no_more_than_the_most_kept_are_kept() {
    let mut project = Project::demo();
    let many: BTreeMap<String, String> = (0..MOST_KEPT_WORD_STRESSES + 10).map(|n| (format!("w{n}"), "1".to_string())).collect();

    project.keep_word_stresses(StressesToKeep::new("en", many).unwrap());
    project.keep_word_stresses(StressesToKeep::new("es", stresses(&[("vamo", "10")])).unwrap());

    assert_eq!(project.word_stresses("en").len(), MOST_KEPT_WORD_STRESSES);
    assert!(project.word_stresses("es").is_empty());
}
