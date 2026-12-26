use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use saw_core::{LONGEST_STRESSED_WORD, MOST_KEPT_WORD_STRESSES, MOST_STRESSED_SYLLABLES, Project, Session, TimeSignature, WordStressChange};
use saw_engine::{AudioPool, AudioProcessor};

use crate::learned_stresses::{Cause, ListTrouble, NotKept, learned_file_in, word_stress_list_started_anew, word_stresses_changed, word_stresses_keep, word_stresses_kept};
use crate::testing::{app_state_on_an_engine, page_json};
use crate::{AppState, replace_session};

const SAMPLE_RATE: u32 = 48_000;
const NOT_JSON: &str = "not json";
const ANOTHER_FILE_OF_SAWS: &str = r#"{"format":"saw-preferences","version":1,"learned":{}}"#;
const FROM_A_NEWER_SAW: &str = r#"{"format":"saw-word-stresses","version":2,"learned":{}}"#;
const GONNA_KEPT: &str = r#"{"format":"saw-word-stresses","version":1,"learned":{"en":{"gonna":"10"}}}"#;
const DEC_23: &str = "2026-12-23";
const READ_ONLY: u32 = 0o555;
const NO_ONE_MAY_OPEN: u32 = 0o000;
const AS_MADE: u32 = 0o755;

fn a_new_project() -> Session {
    Session::new(Project::new(120.0, TimeSignature::new(4, 4)))
}

fn stresses(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(word, digits)| (word.to_string(), digits.to_string())).collect()
}

fn scratch_file(name: &str) -> PathBuf {
    let folder = saw_test_folders::scratch(&format!("word-stresses-{name}"));
    learned_file_in(&folder.join("not yet made"))
}

fn written(file: &Path, text: &str) {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

fn path_text(path: &Path) -> String {
    path.display().to_string()
}

fn beside(file: &Path, name: &str) -> PathBuf {
    file.with_file_name(name)
}

fn allowing(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

fn gonna() -> BTreeMap<String, String> {
    stresses(&[("gonna", "10")])
}

fn trouble_keeping(state: &AppState) -> ListTrouble {
    match word_stresses_keep(state, "en", gonna()).unwrap_err() {
        NotKept::Trouble(trouble) => trouble,
        NotKept::Refused(why) => panic!("refused, with no trouble in the list: {why}"),
    }
}

fn state_keeping_in(file: &Path, session: Session) -> (AppState, AudioProcessor) {
    let (state, processor) = app_state_on_an_engine(session, SAMPLE_RATE);
    state.learned_stresses.kept_in(file.to_path_buf());
    (state, processor)
}

fn a_song_from_ticket_10_with(kept: serde_json::Value) -> Session {
    let mut file: serde_json::Value = serde_json::from_str(&Project::demo().to_file_text()).unwrap();
    file["word_stresses"] = kept;
    Session::new(Project::from_file_text(&file.to_string()).unwrap())
}

fn is_unsaved(state: &AppState) -> bool {
    state.session.lock().unwrap().has_unsaved_changes()
}

fn opened(state: &AppState, session: Session) -> serde_json::Value {
    page_json(replace_session(state, session, None, AudioPool::new(SAMPLE_RATE)).unwrap())
}

#[test]
fn nothing_is_kept_before_claude_answers() {
    let (state, _processor) = state_keeping_in(&scratch_file("none"), a_new_project());

    assert!(word_stresses_kept(&state, "en").unwrap().is_empty());
}

#[test]
fn kept_stresses_are_read_back_in_their_language_and_leave_the_song_saved_with_no_step_to_undo() {
    let (state, _processor) = state_keeping_in(&scratch_file("kept"), a_new_project());

    word_stresses_keep(&state, "en", stresses(&[("gonna", "10")])).unwrap();

    assert_eq!(word_stresses_kept(&state, "en").unwrap(), stresses(&[("gonna", "10")]));
    assert!(word_stresses_kept(&state, "es").unwrap().is_empty());
    assert!(!is_unsaved(&state));
    assert_eq!(state.session.lock().unwrap().undo().unwrap(), None, "no step to undo");
}

#[test]
fn a_word_kept_in_one_song_is_known_in_another() {
    let file = scratch_file("another-song");
    let (state, _processor) = state_keeping_in(&file, a_new_project());
    word_stresses_keep(&state, "en", stresses(&[("glimmerous", "100")])).unwrap();

    opened(&state, a_new_project());

    assert_eq!(word_stresses_kept(&state, "en").unwrap(), stresses(&[("glimmerous", "100")]));
    let (later, _later_processor) = state_keeping_in(&file, a_new_project());
    assert_eq!(word_stresses_kept(&later, "en").unwrap(), stresses(&[("glimmerous", "100")]), "and after SAW starts again");
}

#[test]
fn a_song_from_ticket_10_keeps_its_answers_as_its_own_opens_saved_and_leaves_the_list_as_it_is() {
    let file = scratch_file("song-keeps");
    let (state, _processor) = state_keeping_in(&file, a_new_project());
    word_stresses_keep(&state, "en", stresses(&[("gonna", "10")])).unwrap();
    let list_before = fs::read_to_string(&file).unwrap();

    let view = opened(&state, a_song_from_ticket_10_with(serde_json::json!({ "en": { "gonna": "01", "glimmerous": "100" }, "es": { "vamo": "10" } })));

    assert_eq!(view["unsaved"], false);
    assert_eq!(view["songStresses"], serde_json::json!({ "en": { "glimmerous": "100", "gonna": "01" }, "es": { "vamo": "10" } }));
    assert_eq!(fs::read_to_string(&file).unwrap(), list_before);
    let saved: serde_json::Value = serde_json::from_str(&state.session.lock().unwrap().project().to_file_text()).unwrap();
    assert_eq!(saved["word_stresses"], serde_json::json!({ "en": { "glimmerous": "100", "gonna": "01" }, "es": { "vamo": "10" } }));
}

#[test]
fn a_song_holding_as_many_stresses_as_the_list_keeps_leaves_room_for_claudes_next_answer() {
    let (state, _processor) = state_keeping_in(&scratch_file("sent-song"), a_new_project());
    let sent: serde_json::Map<String, serde_json::Value> = (0..MOST_KEPT_WORD_STRESSES).map(|n| (format!("w{n}"), "1".into())).collect();

    opened(&state, a_song_from_ticket_10_with(serde_json::json!({ "en": sent })));
    word_stresses_keep(&state, "en", stresses(&[("glimmerous", "100")])).unwrap();

    assert_eq!(word_stresses_kept(&state, "en").unwrap(), stresses(&[("glimmerous", "100")]));
}

#[test]
fn a_new_project_shows_no_stresses_of_its_own() {
    let (state, _processor) = state_keeping_in(&scratch_file("new-song"), a_new_project());

    assert_eq!(opened(&state, a_new_project())["songStresses"], serde_json::json!({}));
}

fn change(state: &AppState, language: &str, change: serde_json::Value) -> Result<BTreeMap<String, String>, NotKept> {
    word_stresses_changed(state, language, serde_json::from_value::<WordStressChange>(change).unwrap())
}

fn refused(result: Result<BTreeMap<String, String>, NotKept>) -> String {
    match result.unwrap_err() {
        NotKept::Refused(why) => why,
        NotKept::Trouble(trouble) => panic!("trouble in the list, not a refusal: {}", trouble.why),
    }
}

#[test]
fn a_word_set_by_hand_is_kept_for_every_song_and_a_kept_word_takes_the_new_stress() {
    let file = scratch_file("by-hand");
    let (state, _processor) = state_keeping_in(&file, a_new_project());
    word_stresses_keep(&state, "en", gonna()).unwrap();

    let now = change(&state, "en", serde_json::json!({ "action": "set", "word": "gonna", "stresses": "01" })).unwrap();
    change(&state, "en", serde_json::json!({ "action": "set", "word": "hello", "stresses": "10" })).unwrap();

    assert_eq!(now, stresses(&[("gonna", "01")]));
    let (later, _later_processor) = state_keeping_in(&file, a_new_project());
    assert_eq!(word_stresses_kept(&later, "en").unwrap(), stresses(&[("gonna", "01"), ("hello", "10")]));
    assert!(!is_unsaved(&state));
}

#[test]
fn claudes_later_answer_leaves_a_word_set_by_hand_as_it_is() {
    let (state, _processor) = state_keeping_in(&scratch_file("hand-stays"), a_new_project());
    change(&state, "en", serde_json::json!({ "action": "set", "word": "gonna", "stresses": "01" })).unwrap();

    word_stresses_keep(&state, "en", gonna()).unwrap();

    assert_eq!(word_stresses_kept(&state, "en").unwrap(), stresses(&[("gonna", "01")]));
}

#[test]
fn a_word_removed_or_a_language_cleared_by_hand_leaves_the_rest() {
    let (state, _processor) = state_keeping_in(&scratch_file("removed"), a_new_project());
    word_stresses_keep(&state, "en", stresses(&[("gonna", "10"), ("yeah", "1")])).unwrap();
    word_stresses_keep(&state, "es", stresses(&[("vamo", "10")])).unwrap();

    assert_eq!(change(&state, "en", serde_json::json!({ "action": "remove", "word": "gonna" })).unwrap(), stresses(&[("yeah", "1")]));
    assert!(change(&state, "en", serde_json::json!({ "action": "clear" })).unwrap().is_empty());

    assert!(word_stresses_kept(&state, "en").unwrap().is_empty());
    assert_eq!(word_stresses_kept(&state, "es").unwrap(), stresses(&[("vamo", "10")]));
}

#[test]
fn what_is_typed_by_hand_is_refused_in_words_and_nothing_is_written() {
    let file = scratch_file("refused");
    let (state, _processor) = state_keeping_in(&file, a_new_project());
    word_stresses_keep(&state, "en", gonna()).unwrap();
    let before = fs::read_to_string(&file).unwrap();

    assert_eq!(refused(change(&state, "en", serde_json::json!({ "action": "set", "word": "two words", "stresses": "11" }))), "\"two words\" is more than one word: type one word");
    assert_eq!(
        refused(change(&state, "en", serde_json::json!({ "action": "set", "word": "gonna", "stresses": "13" }))),
        "\"13\" is not a stress: type a digit per syllable, 1 strong, 2 a bit hard, 0 weak"
    );
    assert!(refused(change(&state, "English", serde_json::json!({ "action": "clear" }))).contains("is not a language"));
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
}

#[test]
fn a_word_set_by_hand_that_would_make_the_list_larger_than_saw_reads_is_refused_saying_so() {
    let file = scratch_file("too-large-by-hand");
    let (state, _processor) = state_keeping_in(&file, a_new_project());
    let heavy_word = |n: u32| "\u{20000}".repeat(LONGEST_STRESSED_WORD - 1) + &char::from_u32(0x20000 + n).unwrap().to_string();
    let heavy: BTreeMap<String, String> = (0..4_700).map(|n| (heavy_word(n), "1".repeat(MOST_STRESSED_SYLLABLES))).collect();
    word_stresses_keep(&state, "en", heavy).unwrap();

    let first_refusal = (4_700..4_800)
        .map(|n| change(&state, "en", serde_json::json!({ "action": "set", "word": heavy_word(n), "stresses": "1".repeat(MOST_STRESSED_SYLLABLES) })))
        .find_map(Result::err)
        .expect("the list reaches what SAW reads before 4,800 of these words");

    assert_eq!(first_refusal.to_string(), "the list would grow larger than SAW reads: remove some words first");
    assert!(word_stresses_kept(&state, "en").unwrap().len() < MOST_KEPT_WORD_STRESSES);
}

#[test]
fn a_hand_change_to_a_damaged_list_says_what_is_wrong_and_leaves_it_as_it_is() {
    let file = scratch_file("damaged-by-hand");
    written(&file, NOT_JSON);
    let (state, _processor) = state_keeping_in(&file, a_new_project());

    let not_kept = change(&state, "en", serde_json::json!({ "action": "set", "word": "gonna", "stresses": "10" })).unwrap_err();

    assert!(matches!(not_kept, NotKept::Trouble(ListTrouble { cause: Cause::Damaged, .. })));
    assert_eq!(fs::read_to_string(&file).unwrap(), NOT_JSON);
}

#[test]
fn a_word_that_cannot_be_kept_is_dropped_and_the_rest_are_kept() {
    let (state, _processor) = state_keeping_in(&scratch_file("dropped"), a_new_project());

    word_stresses_keep(&state, "en", stresses(&[("gonna", "10"), ("two words", "11"), (&"a".repeat(49), "1")])).unwrap();

    assert_eq!(word_stresses_kept(&state, "en").unwrap(), stresses(&[("gonna", "10")]));
}

#[test]
fn a_language_that_is_not_a_language_is_refused_and_nothing_is_kept() {
    let file = scratch_file("not-a-language");
    let (state, _processor) = state_keeping_in(&file, a_new_project());

    let Err(NotKept::Refused(refused)) = word_stresses_keep(&state, "English", gonna()) else { panic!("a bad language was taken, or blamed on the list") };

    assert!(refused.contains("is not a language"), "{refused}");
    assert!(!file.exists());
}

#[test]
fn the_list_holds_no_more_than_the_most_kept() {
    let (state, _processor) = state_keeping_in(&scratch_file("full"), a_new_project());
    let many: BTreeMap<String, String> = (0..MOST_KEPT_WORD_STRESSES + 10).map(|n| (format!("w{n}"), "1".to_string())).collect();

    word_stresses_keep(&state, "en", many).unwrap();
    word_stresses_keep(&state, "es", stresses(&[("vamo", "10")])).unwrap();

    assert_eq!(word_stresses_kept(&state, "en").unwrap().len(), MOST_KEPT_WORD_STRESSES);
    assert!(word_stresses_kept(&state, "es").unwrap().is_empty());
}

#[test]
fn a_damaged_list_says_so_on_reading_and_on_keeping_and_is_left_as_it_is() {
    let file = scratch_file("damaged");
    let (state, _processor) = state_keeping_in(&file, a_new_project());
    for text in [NOT_JSON, ANOTHER_FILE_OF_SAWS] {
        written(&file, text);

        let read = word_stresses_kept(&state, "en").unwrap_err();

        assert_eq!(read.cause, Cause::Damaged);
        assert_eq!(read.why, "the file is damaged, or is not one SAW made");
        assert_eq!(read.file, path_text(&file));
        assert_eq!(read.in_finder, Some(path_text(&file)));
        assert_eq!(trouble_keeping(&state), read);
        assert_eq!(fs::read_to_string(&file).unwrap(), text);
    }
}

#[test]
fn a_list_larger_than_saw_reads_is_damaged() {
    let file = scratch_file("too-large");
    written(&file, &" ".repeat(1024 * 1024 + 1));
    let (state, _processor) = state_keeping_in(&file, a_new_project());

    assert_eq!(word_stresses_kept(&state, "en").unwrap_err().cause, Cause::Damaged);
}

#[test]
fn a_list_saw_may_not_open_is_damaged_and_says_why() {
    let file = scratch_file("closed");
    written(&file, GONNA_KEPT);
    allowing(&file, NO_ONE_MAY_OPEN);
    let (state, _processor) = state_keeping_in(&file, a_new_project());

    let read = word_stresses_kept(&state, "en");

    allowing(&file, AS_MADE);
    let read = read.unwrap_err();
    assert_eq!((read.cause, read.why.as_str()), (Cause::Damaged, "SAW is not allowed to open the file"));
}

#[test]
fn a_newer_saws_list_larger_than_saw_reads_is_still_a_newer_saws_and_never_set_aside() {
    let file = scratch_file("newer-and-large");
    let large = format!(r#"{{"format":"saw-word-stresses","version":2,"learned":{{}},"more":"{}"}}"#, " ".repeat(1024 * 1024));
    written(&file, &large);
    let (state, _processor) = state_keeping_in(&file, a_new_project());

    assert_eq!(word_stresses_kept(&state, "en").unwrap_err().cause, Cause::Newer);
    assert!(word_stress_list_started_anew(&state, DEC_23).is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), large);
}

#[test]
fn a_list_from_a_newer_saw_says_so_and_is_left_as_it_is() {
    let file = scratch_file("newer");
    written(&file, FROM_A_NEWER_SAW);
    let (state, _processor) = state_keeping_in(&file, a_new_project());

    let read = word_stresses_kept(&state, "en").unwrap_err();

    assert_eq!((read.cause, read.why.as_str()), (Cause::Newer, "a newer version of SAW wrote the file"));
    assert_eq!(trouble_keeping(&state), read);
    assert_eq!(fs::read_to_string(&file).unwrap(), FROM_A_NEWER_SAW);
}

#[test]
fn a_list_that_cannot_be_written_says_so_and_shows_its_folder_while_there_is_no_file() {
    let file = scratch_file("read-only-folder");
    let folder = file.parent().unwrap();
    fs::create_dir_all(folder).unwrap();
    allowing(folder, READ_ONLY);
    let (state, _processor) = state_keeping_in(&file, a_new_project());

    let read = word_stresses_kept(&state, "en");
    let refused = word_stresses_keep(&state, "en", gonna());

    allowing(folder, AS_MADE);
    assert!(read.unwrap().is_empty(), "nothing is wrong with reading");
    let Err(NotKept::Trouble(trouble)) = refused else { panic!("kept in a folder that takes no change: {refused:?}") };
    assert_eq!((trouble.cause, trouble.why.as_str()), (Cause::Unwritable, "SAW is not allowed to change the file or its folder"));
    assert_eq!(trouble.file, path_text(&file));
    assert_eq!(trouble.in_finder, Some(path_text(folder)));
}

#[test]
fn a_list_that_cannot_be_written_shows_its_file_when_there_is_one() {
    let file = scratch_file("read-only-file");
    let folder = file.parent().unwrap();
    written(&file, GONNA_KEPT);
    allowing(folder, READ_ONLY);
    let (state, _processor) = state_keeping_in(&file, a_new_project());

    let refused = word_stresses_keep(&state, "en", stresses(&[("yeah", "1")]));

    allowing(folder, AS_MADE);
    let Err(NotKept::Trouble(trouble)) = refused else { panic!("kept in a folder that takes no change: {refused:?}") };
    assert_eq!(trouble.cause, Cause::Unwritable);
    assert_eq!(trouble.in_finder, Some(path_text(&file)));
    assert_eq!(fs::read_to_string(&file).unwrap(), GONNA_KEPT);
}

#[test]
fn trouble_reaches_the_page_as_its_cause_why_file_and_what_to_show() {
    let file = scratch_file("on-the-wire");
    written(&file, NOT_JSON);
    let (state, _processor) = state_keeping_in(&file, a_new_project());

    let refused = word_stresses_keep(&state, "en", gonna()).unwrap_err();

    assert_eq!(
        serde_json::to_value(&refused).unwrap(),
        serde_json::json!({ "cause": "damaged", "why": "the file is damaged, or is not one SAW made", "file": path_text(&file), "inFinder": path_text(&file) })
    );
    assert_eq!(serde_json::to_value(NotKept::Refused("no".to_string())).unwrap(), serde_json::json!("no"));
}

#[test]
fn starting_a_new_list_keeps_the_damaged_file_under_a_dated_name_and_the_list_reads_empty() {
    let file = scratch_file("start-new");
    written(&file, NOT_JSON);
    let (state, _processor) = state_keeping_in(&file, a_new_project());

    let kept_as = word_stress_list_started_anew(&state, DEC_23).unwrap();

    assert_eq!(kept_as.as_deref(), Some("word-stresses.damaged-2026-12-23.json"));
    assert_eq!(fs::read_to_string(beside(&file, "word-stresses.damaged-2026-12-23.json")).unwrap(), NOT_JSON);
    assert!(word_stresses_kept(&state, "en").unwrap().is_empty());
    word_stresses_keep(&state, "en", gonna()).unwrap();
    assert_eq!(word_stresses_kept(&state, "en").unwrap(), gonna(), "Claude's answers build up again");
}

#[test]
fn a_second_new_list_on_one_day_keeps_both_damaged_files() {
    let file = scratch_file("twice-a-day");
    let (state, _processor) = state_keeping_in(&file, a_new_project());
    written(&file, NOT_JSON);
    word_stress_list_started_anew(&state, DEC_23).unwrap();
    written(&file, ANOTHER_FILE_OF_SAWS);

    let kept_as = word_stress_list_started_anew(&state, DEC_23).unwrap();

    assert_eq!(kept_as.as_deref(), Some("word-stresses.damaged-2026-12-23-2.json"));
    assert_eq!(fs::read_to_string(beside(&file, "word-stresses.damaged-2026-12-23.json")).unwrap(), NOT_JSON);
    assert_eq!(fs::read_to_string(beside(&file, "word-stresses.damaged-2026-12-23-2.json")).unwrap(), ANOTHER_FILE_OF_SAWS);
}

#[test]
fn a_list_saw_may_not_open_is_set_aside_too() {
    let file = scratch_file("closed-set-aside");
    written(&file, GONNA_KEPT);
    allowing(&file, NO_ONE_MAY_OPEN);
    let (state, _processor) = state_keeping_in(&file, a_new_project());

    word_stress_list_started_anew(&state, DEC_23).unwrap();

    let aside = beside(&file, "word-stresses.damaged-2026-12-23.json");
    allowing(&aside, AS_MADE);
    assert_eq!(fs::read_to_string(aside).unwrap(), GONNA_KEPT);
    assert!(word_stresses_kept(&state, "en").unwrap().is_empty());
}

#[test]
fn a_newer_saws_list_is_never_set_aside() {
    let file = scratch_file("newer-stays");
    written(&file, FROM_A_NEWER_SAW);
    let (state, _processor) = state_keeping_in(&file, a_new_project());

    let refused = word_stress_list_started_anew(&state, DEC_23).unwrap_err();

    assert_eq!(refused, "a newer version of SAW wrote the file, so it is left as it is");
    assert_eq!(fs::read_to_string(&file).unwrap(), FROM_A_NEWER_SAW);
    assert_eq!(fs::read_dir(file.parent().unwrap()).unwrap().count(), 1, "nothing is beside it");
}

#[test]
fn starting_a_new_list_with_nothing_wrong_changes_nothing() {
    let file = scratch_file("nothing-wrong");
    let (state, _processor) = state_keeping_in(&file, a_new_project());

    assert_eq!(word_stress_list_started_anew(&state, DEC_23), Ok(None), "before any list is kept");
    written(&file, GONNA_KEPT);
    assert_eq!(word_stress_list_started_anew(&state, DEC_23), Ok(None));

    assert_eq!(fs::read_to_string(&file).unwrap(), GONNA_KEPT);
    assert_eq!(fs::read_dir(file.parent().unwrap()).unwrap().count(), 1, "nothing is beside it");
}

#[test]
fn a_damaged_file_that_cannot_be_renamed_stays_and_the_refusal_says_so() {
    let file = scratch_file("cannot-rename");
    let folder = file.parent().unwrap();
    written(&file, NOT_JSON);
    allowing(folder, READ_ONLY);
    let (state, _processor) = state_keeping_in(&file, a_new_project());

    let refused = word_stress_list_started_anew(&state, DEC_23);

    allowing(folder, AS_MADE);
    assert_eq!(refused, Err("SAW is not allowed to change the file or its folder".to_string()));
    assert_eq!(fs::read_to_string(&file).unwrap(), NOT_JSON);
}

#[test]
fn a_day_with_every_damaged_name_taken_sets_nothing_more_aside_and_writes_over_none() {
    let file = scratch_file("names-all-taken");
    written(&file, NOT_JSON);
    written(&beside(&file, "word-stresses.damaged-2026-12-23.json"), "the first");
    for nth in 2..=99 {
        written(&beside(&file, &format!("word-stresses.damaged-2026-12-23-{nth}.json")), "an earlier one");
    }
    let (state, _processor) = state_keeping_in(&file, a_new_project());

    let refused = word_stress_list_started_anew(&state, DEC_23);

    assert_eq!(refused, Err("99 damaged lists were already set aside today".to_string()));
    assert_eq!(fs::read_to_string(&file).unwrap(), NOT_JSON);
    assert_eq!(fs::read_to_string(beside(&file, "word-stresses.damaged-2026-12-23.json")).unwrap(), "the first");
    assert_eq!(fs::read_to_string(beside(&file, "word-stresses.damaged-2026-12-23-99.json")).unwrap(), "an earlier one");
}

#[test]
fn an_unreadable_entry_in_the_list_is_dropped_and_the_rest_read() {
    let file = scratch_file("entries");
    written(&file, r#"{"format":"saw-word-stresses","version":1,"learned":{"en":{"gonna":"10","bad":"13"},"English":{"yeah":"1"}}}"#);
    let (state, _processor) = state_keeping_in(&file, a_new_project());

    assert_eq!(word_stresses_kept(&state, "en").unwrap(), stresses(&[("gonna", "10")]));
}

#[test]
fn the_list_is_kept_by_its_format_and_version_with_claudes_answers_as_learned() {
    let file = scratch_file("shape");
    let (state, _processor) = state_keeping_in(&file, a_new_project());

    word_stresses_keep(&state, "en", stresses(&[("gonna", "10")])).unwrap();

    let written: serde_json::Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(written, serde_json::json!({ "format": "saw-word-stresses", "version": 1, "learned": { "en": { "gonna": "10" } } }));
}

#[test]
fn without_saws_own_folder_reading_keeping_and_starting_anew_all_say_so() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let read = word_stresses_kept(&state, "en").unwrap_err();

    assert_eq!((read.cause, read.why.as_str()), (Cause::NoFolder, "SAW cannot find its own folder"));
    assert_eq!((read.file.as_str(), &read.in_finder), ("", &None));
    assert_eq!(trouble_keeping(&state), read);
    assert_eq!(word_stress_list_started_anew(&state, DEC_23), Err("SAW cannot find its own folder".to_string()));
}

#[test]
fn its_file_is_word_stresses_json_in_saws_own_folder() {
    assert_eq!(learned_file_in(Path::new("/config")), PathBuf::from("/config/word-stresses.json"));
}
