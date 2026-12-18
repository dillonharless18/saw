use std::collections::BTreeMap;

use crate::common;

use common::{new_session, saved_json};
use saw_core::{MOST_KEPT_WORD_STRESSES, Project, Session, StressesToKeep, WordStresses};
use serde_json::json;

fn stresses(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(word, digits)| (word.to_string(), digits.to_string())).collect()
}

fn english(pairs: &[(&str, &str)]) -> StressesToKeep {
    StressesToKeep::new("en", stresses(pairs)).unwrap()
}

fn list_of(keeps: impl IntoIterator<Item = StressesToKeep>) -> WordStresses {
    keeps.into_iter().fold(WordStresses::default(), |list, keep| list.kept(keep))
}

fn opened_with_stresses_from_ticket_10(kept: serde_json::Value) -> Project {
    let mut file = saved_json(&Project::demo());
    file["word_stresses"] = kept;
    Project::from_file_text(&file.to_string()).unwrap()
}

#[test]
fn kept_stresses_are_read_back_by_language() {
    let list = list_of([english(&[("yeah", "1"), ("gonna", "10")])]);

    assert_eq!(list.in_language("en"), stresses(&[("gonna", "10"), ("yeah", "1")]));
    assert!(list.in_language("es").is_empty());
}

#[test]
fn a_word_already_kept_keeps_its_first_answer() {
    let list = list_of([english(&[("gonna", "10")]), english(&[("gonna", "01"), ("yeah", "1")])]);

    assert_eq!(list.in_language("en"), stresses(&[("gonna", "10"), ("yeah", "1")]));
}

#[test]
fn a_list_joined_into_another_adds_its_words_and_the_first_answer_for_a_word_stays() {
    let shared = list_of([english(&[("gonna", "10")])]);
    let moved = list_of([english(&[("gonna", "01"), ("yeah", "1")]), StressesToKeep::new("es", stresses(&[("vamo", "10")])).unwrap()]);

    let joined = shared.joined(&moved);

    assert_eq!(joined.in_language("en"), stresses(&[("gonna", "10"), ("yeah", "1")]));
    assert_eq!(joined.in_language("es"), stresses(&[("vamo", "10")]));
}

#[test]
fn a_list_holds_every_word_of_another_when_each_has_an_answer_in_it_whatever_the_answer() {
    let shared = list_of([english(&[("gonna", "10"), ("yeah", "1")])]);

    assert!(shared.holds_every_word_of(&list_of([english(&[("gonna", "01")])])));
    assert!(shared.holds_every_word_of(&WordStresses::default()));
    assert!(!shared.holds_every_word_of(&list_of([english(&[("gonna", "10"), ("vamo", "10")])])));
    assert!(!shared.holds_every_word_of(&list_of([StressesToKeep::new("es", stresses(&[("gonna", "10")])).unwrap()])));
}

#[test]
fn only_a_short_language_can_be_kept() {
    assert!(StressesToKeep::new("English", stresses(&[("yeah", "1")])).is_err());
    assert!(StressesToKeep::new("e", stresses(&[("yeah", "1")])).is_err());
}

#[test]
fn only_words_with_their_stress_digits_are_kept_and_the_others_dropped() {
    let mut asked = stresses(&[("rock'n'roll", "102"), ("añejo", "010")]);
    for (word, digits) in [("", "1"), ("two words", "11"), ("yeah", ""), ("oops", "3"), ("long", &"1".repeat(17)), (&"a".repeat(49), "1")] {
        asked.insert(word.to_string(), digits.to_string());
    }

    let list = list_of([StressesToKeep::new("en", asked).unwrap()]);

    assert_eq!(list.in_language("en"), stresses(&[("añejo", "010"), ("rock'n'roll", "102")]));
}

#[test]
fn no_more_than_the_most_kept_are_kept_however_they_arrive() {
    let many: BTreeMap<String, String> = (0..MOST_KEPT_WORD_STRESSES + 10).map(|n| (format!("w{n}"), "1".to_string())).collect();
    let full = list_of([StressesToKeep::new("en", many).unwrap()]);
    let spanish = list_of([StressesToKeep::new("es", stresses(&[("vamo", "10")])).unwrap()]);

    assert_eq!(full.in_language("en").len(), MOST_KEPT_WORD_STRESSES);
    assert!(full.kept(StressesToKeep::new("es", stresses(&[("vamo", "10")])).unwrap()).in_language("es").is_empty());
    assert!(full.joined(&spanish).in_language("es").is_empty());
}

#[test]
fn a_list_is_written_by_language_and_read_back_dropping_what_it_cannot_read() {
    let list = list_of([english(&[("gonna", "10")]), StressesToKeep::new("es", stresses(&[("vamo", "10")])).unwrap()]);

    assert_eq!(serde_json::to_value(&list).unwrap(), json!({ "en": { "gonna": "10" }, "es": { "vamo": "10" } }));
    let read: WordStresses = serde_json::from_value(json!({ "en": { "gonna": "10", "bad": "13", "two words": "11", "n": 7 }, "English": { "yeah": "1" }, "es": "x" })).unwrap();
    assert_eq!(read, list_of([english(&[("gonna", "10")])]));
}

#[test]
fn a_new_project_has_no_word_stresses_to_move() {
    assert!(new_session().project().word_stresses_to_move().is_empty());
    assert_eq!(saved_json(&Project::demo()).get("word_stresses"), None);
}

#[test]
fn a_song_saved_with_claudes_answers_in_it_opens_with_them_to_move_and_the_unreadable_ones_dropped() {
    let opened = opened_with_stresses_from_ticket_10(json!({ "en": { "gonna": "10", "bad": "13" }, "English": { "yeah": "1" }, "es": "x" }));

    assert_eq!(opened.word_stresses_to_move(), &list_of([english(&[("gonna", "10")])]));
}

#[test]
fn stresses_that_are_not_a_map_open_as_none_to_move() {
    assert!(opened_with_stresses_from_ticket_10(json!(["gonna"])).word_stresses_to_move().is_empty());
}

#[test]
fn answers_not_yet_moved_stay_in_the_file() {
    let opened = opened_with_stresses_from_ticket_10(json!({ "en": { "gonna": "10" } }));

    assert_eq!(saved_json(&opened)["word_stresses"], json!({ "en": { "gonna": "10" } }));
}

#[test]
fn moving_the_answers_out_leaves_the_song_saved_with_no_step_to_undo_and_its_next_save_without_them() {
    let mut s = Session::new(opened_with_stresses_from_ticket_10(json!({ "en": { "gonna": "10" } })));

    s.word_stresses_moved_out();

    assert!(s.project().word_stresses_to_move().is_empty());
    assert!(!s.has_unsaved_changes());
    assert_eq!(s.undo().unwrap(), None, "no step to undo");
    assert_eq!(saved_json(s.project()).get("word_stresses"), None);
}
