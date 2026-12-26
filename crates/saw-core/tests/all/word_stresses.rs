use std::collections::BTreeMap;

use crate::common;

use common::{new_session, saved_json};
use saw_core::{MOST_KEPT_WORD_STRESSES, Project, Session, StressesToKeep, WordStressChange, WordStresses};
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

    assert_eq!(full.in_language("en").len(), MOST_KEPT_WORD_STRESSES);
    assert!(full.kept(StressesToKeep::new("es", stresses(&[("vamo", "10")])).unwrap()).in_language("es").is_empty());
}

#[test]
fn a_list_is_written_by_language_and_read_back_dropping_what_it_cannot_read() {
    let list = list_of([english(&[("gonna", "10")]), StressesToKeep::new("es", stresses(&[("vamo", "10")])).unwrap()]);

    assert_eq!(serde_json::to_value(&list).unwrap(), json!({ "en": { "gonna": "10" }, "es": { "vamo": "10" } }));
    let read: WordStresses = serde_json::from_value(json!({ "en": { "gonna": "10", "bad": "13", "two words": "11", "n": 7 }, "English": { "yeah": "1" }, "es": "x" })).unwrap();
    assert_eq!(read, list_of([english(&[("gonna", "10")])]));
}

#[test]
fn a_new_project_holds_no_stresses_of_its_own() {
    assert!(new_session().project().song_stresses().is_empty());
    assert_eq!(saved_json(&Project::demo()).get("word_stresses"), None);
}

#[test]
fn a_song_saved_with_claudes_answers_in_it_opens_holding_them_as_its_own_and_the_unreadable_ones_dropped() {
    let opened = opened_with_stresses_from_ticket_10(json!({ "en": { "gonna": "10", "bad": "13" }, "English": { "yeah": "1" }, "es": "x" }));

    assert_eq!(opened.song_stresses(), &list_of([english(&[("gonna", "10")])]));
}

#[test]
fn stresses_that_are_not_a_map_open_as_none() {
    assert!(opened_with_stresses_from_ticket_10(json!(["gonna"])).song_stresses().is_empty());
}

#[test]
fn a_songs_own_stresses_are_saved_with_it_every_time() {
    let opened = opened_with_stresses_from_ticket_10(json!({ "en": { "gonna": "10" }, "es": { "vamo": "10" } }));
    let saved_once = saved_json(&opened);
    let reopened = Project::from_file_text(&saved_once.to_string()).unwrap();

    assert_eq!(saved_once["word_stresses"], json!({ "en": { "gonna": "10" }, "es": { "vamo": "10" } }));
    assert_eq!(saved_json(&reopened)["word_stresses"], saved_once["word_stresses"]);
}

#[test]
fn a_song_with_stresses_of_its_own_opens_saved_with_nothing_to_undo() {
    let mut s = Session::new(opened_with_stresses_from_ticket_10(json!({ "en": { "gonna": "10" } })));

    assert!(!s.has_unsaved_changes());
    assert_eq!(s.undo().unwrap(), None, "no step to undo");
}

#[test]
fn a_word_set_by_hand_is_kept_and_a_word_already_kept_takes_the_new_stress() {
    let list = list_of([english(&[("gonna", "10")])]);

    let set = list.with_word_set("en", "gonna", "01").unwrap().with_word_set("es", "vamo", "10").unwrap();

    assert_eq!(set.in_language("en"), stresses(&[("gonna", "01")]));
    assert_eq!(set.in_language("es"), stresses(&[("vamo", "10")]));
}

#[test]
fn a_word_removed_by_hand_leaves_the_rest_and_one_not_kept_changes_nothing() {
    let list = list_of([english(&[("gonna", "10"), ("yeah", "1")])]);

    assert_eq!(list.without_word("en", "gonna").unwrap().in_language("en"), stresses(&[("yeah", "1")]));
    assert_eq!(list.without_word("en", "never").unwrap(), list);
    assert!(list.without_word("en", "gonna").unwrap().without_word("en", "yeah").unwrap().is_empty());
}

#[test]
fn clearing_a_language_leaves_the_others() {
    let list = list_of([english(&[("gonna", "10")]), StressesToKeep::new("es", stresses(&[("vamo", "10")])).unwrap()]);

    let cleared = list.without_language("en").unwrap();

    assert!(cleared.in_language("en").is_empty());
    assert_eq!(cleared.in_language("es"), stresses(&[("vamo", "10")]));
}

#[derive(serde::Deserialize)]
struct RefusalCase {
    word: String,
    stresses: String,
    why: String,
}

fn refusal_cases() -> Vec<RefusalCase> {
    serde_json::from_str(include_str!("../word_stress_refusals.json")).expect("the refusals the page shares")
}

#[test]
fn what_is_typed_by_hand_is_refused_saying_why_as_the_page_does() {
    let list = WordStresses::default();
    let refused = |word: &str, digits: &str| list.with_word_set("en", word, digits).unwrap_err();

    for case in refusal_cases() {
        assert_eq!(refused(&case.word, &case.stresses), case.why, "{} stressed {}", case.word, case.stresses);
    }
    assert!(list.with_word_set("English", "gonna", "10").unwrap_err().contains("is not a language"));
    assert!(list.without_word("English", "gonna").unwrap_err().contains("is not a language"));
    assert!(list.without_language("English").unwrap_err().contains("is not a language"));
    assert_eq!(refused("Gonna", "10"), "\"Gonna\" has capitals: the list keeps words in lowercase");
}

#[test]
fn a_change_sets_removes_or_clears_as_asked() {
    let list = list_of([english(&[("gonna", "10"), ("yeah", "1")])]);
    let set = WordStressChange::Set { word: "gonna".to_string(), stresses: "01".to_string() };

    assert_eq!(list.changed("en", &set).unwrap().in_language("en"), stresses(&[("gonna", "01"), ("yeah", "1")]));
    assert_eq!(list.changed("en", &WordStressChange::Remove { word: "yeah".to_string() }).unwrap().in_language("en"), stresses(&[("gonna", "10")]));
    assert!(list.changed("en", &WordStressChange::Clear).unwrap().is_empty());
}

#[test]
fn the_longest_word_and_stress_are_taken() {
    let longest = "a".repeat(48);

    let set = WordStresses::default().with_word_set("en", &longest, &"0".repeat(16)).unwrap();

    assert_eq!(set.in_language("en"), stresses(&[(&longest, &"0".repeat(16))]));
    assert!(WordStresses::default().with_word_set("en", "añejo", "010").is_ok());
    assert!(WordStresses::default().with_word_set("en", "rock'n'roll", "102").is_ok());
}

#[test]
fn a_full_list_refuses_a_new_word_but_takes_a_change_to_a_kept_one() {
    let many: BTreeMap<String, String> = (0..MOST_KEPT_WORD_STRESSES).map(|n| (format!("w{n}"), "1".to_string())).collect();
    let full = list_of([StressesToKeep::new("en", many).unwrap()]);

    assert_eq!(full.with_word_set("es", "vamo", "10").unwrap_err(), "the list already holds 5,000 words, the most it keeps: remove some first");
    assert_eq!(full.with_word_set("en", "w0", "0").unwrap().in_language("en")["w0"], "0");
}
