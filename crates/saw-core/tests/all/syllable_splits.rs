use std::collections::BTreeMap;

use crate::common;

use common::{new_session, saved_json};
use saw_core::{MOST_SPLIT_WORDS, Project, Session, StressOverride, SyllableSplit};
use serde_json::json;

type ByLanguage = BTreeMap<String, BTreeMap<String, String>>;

fn by_language(entries: &[(&str, &str, &str)]) -> ByLanguage {
    let mut all = ByLanguage::new();
    for (language, word, syllables) in entries {
        all.entry(language.to_string()).or_default().insert(word.to_string(), syllables.to_string());
    }
    all
}

fn split(language: &str, word: &str, syllables: &str) -> SyllableSplit {
    SyllableSplit::new(language, word, syllables).unwrap()
}

#[test]
fn a_new_project_takes_every_words_syllables_from_the_notes() {
    assert!(new_session().project().syllable_splits().is_empty());
}

#[test]
fn a_typed_split_is_kept_by_language_leaves_the_project_unsaved_and_is_no_step_to_undo() {
    let mut s = new_session();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert_eq!(s.set_syllable_split(split("en", "tomorrow", "to-mor-row")), Ok(true));

    assert_eq!(s.project().syllable_splits(), &by_language(&[("en", "tomorrow", "to-mor-row")]));
    assert!(s.has_unsaved_changes());
    assert_eq!(s.undo().unwrap(), None, "no step to undo");
    assert_eq!(s.project().syllable_splits().len(), 1);
}

#[test]
fn typing_a_word_again_replaces_its_split_and_the_same_split_is_no_change() {
    let mut s = new_session();
    s.set_syllable_split(split("en", "every", "ev-er-y")).unwrap();

    assert_eq!(s.set_syllable_split(split("en", "every", "ev-ery")), Ok(true));
    assert_eq!(s.set_syllable_split(split("en", "every", "ev-ery")), Ok(false));

    assert_eq!(s.project().syllable_splits(), &by_language(&[("en", "every", "ev-ery")]));
}

#[test]
fn switching_back_to_the_notes_removes_the_split_and_a_language_left_empty_goes() {
    let mut s = new_session();
    s.set_syllable_split(split("en", "tomorrow", "to-mor-row")).unwrap();
    s.set_syllable_split(split("es", "mañana", "ma-ña-na")).unwrap();

    assert_eq!(s.set_syllable_split(split("en", "tomorrow", "")), Ok(true));
    assert_eq!(s.set_syllable_split(split("en", "tomorrow", "")), Ok(false));

    assert_eq!(s.project().syllable_splits(), &by_language(&[("es", "mañana", "ma-ña-na")]));
}

#[test]
fn a_split_and_a_stress_mark_on_the_same_word_are_kept_apart() {
    let mut s = new_session();
    s.set_stress_override(StressOverride::new("en", "tomorrow", "01").unwrap()).unwrap();

    s.set_syllable_split(split("en", "tomorrow", "to-mor-row")).unwrap();
    s.set_syllable_split(split("en", "tomorrow", "")).unwrap();

    assert_eq!(s.project().stress_overrides(), &by_language(&[("en", "tomorrow", "01")]));
}

#[test]
fn a_split_that_does_not_spell_its_word_in_up_to_sixteen_syllables_is_refused() {
    assert!(SyllableSplit::new("English", "tomorrow", "to-mor-row").is_err());
    assert!(SyllableSplit::new("en", "two words", "two-words").is_err());
    assert!(SyllableSplit::new("en", "tomorrow", "to-mo-row").is_err());
    assert!(SyllableSplit::new("en", "tomorrow", "to--morrow").is_err());
    assert!(SyllableSplit::new("en", "tomorrow", "-tomorrow").is_err());
    assert!(SyllableSplit::new("en", &"a".repeat(17), &vec!["a"; 17].join("-")).is_err());
    assert!(SyllableSplit::new("en", &"a".repeat(16), &vec!["a"; 16].join("-")).is_ok());
    assert!(SyllableSplit::new("en", "tomorrow", "tomorrow").is_ok());
}

#[test]
fn a_split_beside_an_apostrophe_inside_the_word_is_kept() {
    assert!(SyllableSplit::new("en", "o'clock", "o'-clock").is_ok());
    assert!(SyllableSplit::new("en", "rock'n'roll", "rock-'n'-roll").is_ok());
    assert!(SyllableSplit::new("en", "rock'n'roll", "rock'n-'roll").is_ok());
}

#[test]
fn a_syllable_with_no_letter_or_number_in_it_is_refused() {
    assert!(SyllableSplit::new("en", "rock'n'roll", "rock-'-n-'-roll").is_err());
    assert!(SyllableSplit::new("en", "o'clock", "o-'-clock").is_err());
}

#[test]
fn the_splits_are_saved_with_the_project_and_come_back() {
    let mut s = new_session();
    s.set_syllable_split(split("en", "tomorrow", "to-mor-row")).unwrap();
    s.set_syllable_split(split("es", "mañana", "ma-ña-na")).unwrap();

    let back = Project::from_file_text(&s.project().to_file_text()).unwrap();

    assert_eq!(saved_json(s.project())["syllable_splits"], json!({ "en": { "tomorrow": "to-mor-row" }, "es": { "mañana": "ma-ña-na" } }));
    assert_eq!(back.syllable_splits(), s.project().syllable_splits());
    assert_eq!(&back, s.project());
}

#[test]
fn none_is_left_out_of_the_file() {
    assert_eq!(saved_json(&Project::demo()).get("syllable_splits"), None);
}

#[test]
fn an_unreadable_split_is_dropped_when_the_file_opens_and_the_rest_are_kept() {
    let mut file = saved_json(&Project::demo());
    file["syllable_splits"] = json!({ "en": { "tomorrow": "to-mor-row", "every": "ev-ry", "n": 7 }, "English": { "yeah": "yeah" }, "es": "x" });

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert_eq!(opened.syllable_splits(), &by_language(&[("en", "tomorrow", "to-mor-row")]));
}

fn opened_with_splits(splits: serde_json::Value) -> Project {
    let mut file = saved_json(&Project::demo());
    file["syllable_splits"] = splits;
    Project::from_file_text(&file.to_string()).unwrap()
}

#[test]
fn an_old_split_under_a_clipped_word_opens_under_the_bare_word() {
    let opened = opened_with_splits(json!({ "en": { "comin'": "co-min'", "'til": "'til", "goin'": "go-in'" } }));

    assert_eq!(opened.syllable_splits(), &by_language(&[("en", "comin", "co-min"), ("en", "til", "til"), ("en", "goin", "go-in")]));
}

#[test]
fn an_old_split_under_a_clipped_word_is_dropped_when_the_bare_word_has_one() {
    let opened = opened_with_splits(json!({ "en": { "comin'": "co-min'", "comin": "comin" }, "es": { "pa'": "pa'", "pa": "pa" } }));

    assert_eq!(opened.syllable_splits(), &by_language(&[("en", "comin", "comin"), ("es", "pa", "pa")]));
}

#[test]
fn of_two_clipped_spellings_of_one_bare_word_the_first_in_alphabetical_order_is_kept() {
    let opened = opened_with_splits(json!({ "en": { "comin'": "comin'", "'comin": "'co-min" } }));

    assert_eq!(opened.syllable_splits(), &by_language(&[("en", "comin", "co-min")]));
}

#[test]
fn an_apostrophe_inside_a_word_stays_when_its_clipped_ends_go() {
    let opened = opened_with_splits(json!({ "en": { "o'clock": "o'-clock", "'rock'n'roll'": "'rock-'n'-roll'" } }));

    assert_eq!(opened.syllable_splits(), &by_language(&[("en", "o'clock", "o'-clock"), ("en", "rock'n'roll", "rock-'n'-roll")]));
}

#[test]
fn a_clipped_split_that_would_not_spell_the_bare_word_is_dropped() {
    let opened = opened_with_splits(json!({ "en": { "comin'": "comin-'" } }));

    assert!(opened.syllable_splits().is_empty());
}

#[test]
fn opening_an_old_split_under_a_clipped_word_leaves_the_project_saved() {
    let opened = opened_with_splits(json!({ "en": { "comin'": "co-min'" } }));
    let mut s = Session::new(opened);
    let saved = s.save_point();
    s.mark_saved(saved);

    assert!(!s.has_unsaved_changes());
    assert_eq!(Project::from_file_text(&s.project().to_file_text()).unwrap().syllable_splits(), &by_language(&[("en", "comin", "co-min")]));
}

#[test]
fn a_project_saved_today_opens_with_the_same_splits() {
    let splits = json!({ "en": { "comin": "co-min", "o'clock": "o'-clock", "tomorrow": "to-mor-row" }, "es": { "mañana": "ma-ña-na" } });

    let opened = opened_with_splits(splits.clone());

    assert_eq!(saved_json(&opened)["syllable_splits"], splits);
}

#[test]
fn a_new_word_past_the_most_kept_is_refused_but_a_kept_one_can_still_change_or_go() {
    let mut s = new_session();
    for at in 0..MOST_SPLIT_WORDS {
        s.set_syllable_split(split("en", &format!("w{at}"), &format!("w{at}"))).unwrap();
    }

    assert!(s.set_syllable_split(split("en", "tomorrow", "to-mor-row")).is_err());
    assert_eq!(s.set_syllable_split(split("en", "w10", "w-10")), Ok(true));
    assert_eq!(s.set_syllable_split(split("en", "w1", "")), Ok(true));
    assert_eq!(s.set_syllable_split(split("en", "tomorrow", "to-mor-row")), Ok(true));
}
