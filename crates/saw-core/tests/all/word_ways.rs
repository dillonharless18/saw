use std::collections::BTreeMap;

use crate::common;

use common::{new_session, saved_json};
use saw_core::{MOST_CHOSEN_WAYS, Project, StressOverride, SyllableSplit, WordWay};
use serde_json::json;

type ByLanguage = BTreeMap<String, BTreeMap<String, String>>;

const RECORD_NOUN: &str = "R EH1 K ER0 D";
const RECORD_VERB: &str = "R AH0 K AO1 R D";

fn by_language(entries: &[(&str, &str, &str)]) -> ByLanguage {
    let mut all = ByLanguage::new();
    for (language, word, sounds) in entries {
        all.entry(language.to_string()).or_default().insert(word.to_string(), sounds.to_string());
    }
    all
}

fn way(language: &str, word: &str, sounds: &str) -> WordWay {
    WordWay::new(language, word, sounds).unwrap()
}

#[test]
fn a_new_project_has_no_way_chosen() {
    assert!(new_session().project().word_ways().is_empty());
}

#[test]
fn a_chosen_way_is_kept_by_language_leaves_the_project_unsaved_and_is_no_step_to_undo() {
    let mut s = new_session();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert_eq!(s.set_word_way(way("en", "record", RECORD_NOUN)), Ok(true));

    assert_eq!(s.project().word_ways(), &by_language(&[("en", "record", RECORD_NOUN)]));
    assert!(s.has_unsaved_changes());
    assert_eq!(s.undo().unwrap(), None, "no step to undo");
    assert_eq!(s.project().word_ways().len(), 1);
}

#[test]
fn choosing_again_replaces_the_way_the_same_way_is_no_change_and_none_forgets_it() {
    let mut s = new_session();
    s.set_word_way(way("en", "record", RECORD_NOUN)).unwrap();

    assert_eq!(s.set_word_way(way("en", "record", RECORD_VERB)), Ok(true));
    assert_eq!(s.set_word_way(way("en", "record", RECORD_VERB)), Ok(false));
    assert_eq!(s.project().word_ways(), &by_language(&[("en", "record", RECORD_VERB)]));

    assert_eq!(s.set_word_way(way("en", "record", "")), Ok(true));
    assert!(s.project().word_ways().is_empty());
}

#[test]
fn a_way_a_mark_and_a_split_on_the_same_word_are_kept_apart() {
    let mut s = new_session();
    s.set_stress_override(StressOverride::new("en", "record", "10").unwrap()).unwrap();
    s.set_syllable_split(SyllableSplit::new("en", "record", "rec-ord").unwrap()).unwrap();

    s.set_word_way(way("en", "record", RECORD_NOUN)).unwrap();
    s.set_word_way(way("en", "record", "")).unwrap();

    assert_eq!(s.project().stress_overrides(), &by_language(&[("en", "record", "10")]));
    assert_eq!(s.project().syllable_splits(), &by_language(&[("en", "record", "rec-ord")]));
}

#[test]
fn a_way_that_is_not_the_dictionarys_sounds_is_refused() {
    assert!(WordWay::new("English", "record", RECORD_NOUN).is_err());
    assert!(WordWay::new("en", "two words", RECORD_NOUN).is_err());
    assert!(WordWay::new("en", "record", "R EH K ER D").is_err(), "a vowel with no stress digit");
    assert!(WordWay::new("en", "record", "R1 EH1 K ER0 D").is_err(), "a consonant with a stress digit");
    assert!(WordWay::new("en", "record", "R EH1 X ER0 D").is_err(), "a symbol Arpabet lacks");
    assert!(WordWay::new("en", "record", "R EH3 K ER0 D").is_err());
    assert!(WordWay::new("en", "record", "R  EH1 K").is_err());
    assert!(WordWay::new("en", "record", "K T").is_err(), "no vowel");
    assert!(WordWay::new("en", "a", &vec!["AH0"; 17].join(" ")).is_err());
    assert!(WordWay::new("en", "a", &vec!["AH0"; 16].join(" ")).is_ok());
    assert!(WordWay::new("en", "record", "").is_ok());
}

#[test]
fn the_chosen_ways_are_saved_with_the_project_and_come_back() {
    let mut s = new_session();
    s.set_word_way(way("en", "record", RECORD_NOUN)).unwrap();
    s.set_word_way(way("en", "either", "AY1 DH ER0")).unwrap();

    let back = Project::from_file_text(&s.project().to_file_text()).unwrap();

    assert_eq!(saved_json(s.project())["word_ways"], json!({ "en": { "either": "AY1 DH ER0", "record": RECORD_NOUN } }));
    assert_eq!(back.word_ways(), s.project().word_ways());
    assert_eq!(&back, s.project());
}

#[test]
fn none_is_left_out_of_the_file() {
    assert_eq!(saved_json(&Project::demo()).get("word_ways"), None);
}

#[test]
fn an_unreadable_way_is_dropped_when_the_file_opens_and_the_rest_are_kept() {
    let mut file = saved_json(&Project::demo());
    file["word_ways"] = json!({ "en": { "record": RECORD_NOUN, "either": "EE-ther", "n": 7 }, "English": { "yeah": "Y AE1" }, "es": "x" });

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert_eq!(opened.word_ways(), &by_language(&[("en", "record", RECORD_NOUN)]));
}

#[test]
fn a_new_word_past_the_most_kept_is_refused_but_a_kept_one_can_still_change_or_go() {
    let mut s = new_session();
    for at in 0..MOST_CHOSEN_WAYS {
        s.set_word_way(way("en", &format!("w{at}"), "W IY1")).unwrap();
    }

    assert!(s.set_word_way(way("en", "record", RECORD_NOUN)).is_err());
    assert_eq!(s.set_word_way(way("en", "w10", "W AY1")), Ok(true));
    assert_eq!(s.set_word_way(way("en", "w1", "")), Ok(true));
    assert_eq!(s.set_word_way(way("en", "record", RECORD_NOUN)), Ok(true));
}
