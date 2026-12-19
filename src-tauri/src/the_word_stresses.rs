use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use saw_core::{LONGEST_STRESSED_WORD, MOST_KEPT_WORD_STRESSES, MOST_STRESSED_SYLLABLES, Project, Session, TimeSignature};
use saw_engine::{AudioPool, AudioProcessor};

use crate::learned_stresses::{learned_file_in, word_stresses_keep, word_stresses_kept};
use crate::testing::{app_state_on_an_engine, page_json};
use crate::{AppState, replace_session};

const SAMPLE_RATE: u32 = 48_000;

fn a_new_project() -> Session {
    Session::new(Project::new(120.0, TimeSignature::new(4, 4)))
}

fn stresses(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(word, digits)| (word.to_string(), digits.to_string())).collect()
}

fn scratch_file(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("saw-word-stresses-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    learned_file_in(&folder.join("not yet made"))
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
fn a_song_from_ticket_10_moves_its_answers_into_the_list_stays_saved_and_its_next_save_leaves_them_out() {
    let (state, _processor) = state_keeping_in(&scratch_file("moved"), a_new_project());
    word_stresses_keep(&state, "en", stresses(&[("gonna", "10")])).unwrap();

    let view = opened(&state, a_song_from_ticket_10_with(serde_json::json!({ "en": { "gonna": "01", "glimmerous": "100" }, "es": { "vamo": "10" } })));

    assert_eq!(view["unsaved"], false);
    assert!(!is_unsaved(&state));
    assert_eq!(word_stresses_kept(&state, "en").unwrap(), stresses(&[("glimmerous", "100"), ("gonna", "10")]), "the list's own answer stays");
    assert_eq!(word_stresses_kept(&state, "es").unwrap(), stresses(&[("vamo", "10")]));
    assert!(!state.session.lock().unwrap().project().to_file_text().contains("word_stresses"));
}

#[test]
fn a_songs_answers_that_cannot_be_moved_stay_in_the_song() {
    let file = scratch_file("unmovable");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, "not ours").unwrap();
    let (state, _processor) = state_keeping_in(&file, a_new_project());

    opened(&state, a_song_from_ticket_10_with(serde_json::json!({ "en": { "gonna": "10" } })));

    assert!(!is_unsaved(&state));
    assert!(state.session.lock().unwrap().project().to_file_text().contains("word_stresses"));
    assert_eq!(fs::read_to_string(&file).unwrap(), "not ours");
}

#[test]
fn a_songs_answers_stay_in_the_song_when_the_list_is_too_full_to_take_them_all() {
    let (state, _processor) = state_keeping_in(&scratch_file("full-move"), a_new_project());
    let many: BTreeMap<String, String> = (0..MOST_KEPT_WORD_STRESSES - 1).map(|n| (format!("w{n}"), "1".to_string())).collect();
    word_stresses_keep(&state, "en", many).unwrap();

    opened(&state, a_song_from_ticket_10_with(serde_json::json!({ "en": { "gonna": "10", "yeah": "1" } })));

    assert!(!is_unsaved(&state));
    assert!(state.session.lock().unwrap().project().to_file_text().contains("word_stresses"));
}

#[test]
fn a_songs_answers_stay_in_the_song_when_moving_them_would_make_the_list_larger_than_saw_reads() {
    let (state, _processor) = state_keeping_in(&scratch_file("too-many-bytes"), a_new_project());
    word_stresses_keep(&state, "en", stresses(&[("gonna", "10")])).unwrap();
    let longest_letters = |n: u32| "\u{20000}".repeat(LONGEST_STRESSED_WORD - 1) + &char::from_u32(0x20000 + n).unwrap().to_string();
    let heavy: serde_json::Map<String, serde_json::Value> =
        (0..MOST_KEPT_WORD_STRESSES as u32 - 1).map(|n| (longest_letters(n), "1".repeat(MOST_STRESSED_SYLLABLES).into())).collect();

    opened(&state, a_song_from_ticket_10_with(serde_json::json!({ "en": heavy })));

    assert_eq!(word_stresses_kept(&state, "en").unwrap(), stresses(&[("gonna", "10")]));
    assert!(state.session.lock().unwrap().project().to_file_text().contains("word_stresses"));
    word_stresses_keep(&state, "en", stresses(&[("yeah", "1")])).unwrap();
    assert_eq!(word_stresses_kept(&state, "en").unwrap(), stresses(&[("gonna", "10"), ("yeah", "1")]));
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

    let Err(refused) = word_stresses_keep(&state, "English", stresses(&[("gonna", "10")])) else { panic!("a bad language was taken") };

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
fn an_unreadable_list_is_refused_in_words_and_left_as_it_is() {
    let file = scratch_file("unreadable");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let (state, _processor) = state_keeping_in(&file, a_new_project());
    for text in ["not json", r#"{"format":"saw-preferences","version":1,"learned":{}}"#, r#"{"format":"saw-word-stresses","version":2,"learned":{}}"#] {
        fs::write(&file, text).unwrap();

        let read = word_stresses_kept(&state, "en").unwrap_err();
        let refused = word_stresses_keep(&state, "en", stresses(&[("gonna", "10")])).unwrap_err();

        assert!(read.starts_with("SAW cannot read the word stresses Claude gave"), "{read}");
        assert!(read.contains("left as it is"), "{read}");
        assert_eq!(refused, read);
        assert_eq!(fs::read_to_string(&file).unwrap(), text);
    }
}

#[test]
fn an_unreadable_entry_in_the_list_is_dropped_and_the_rest_read() {
    let file = scratch_file("entries");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, r#"{"format":"saw-word-stresses","version":1,"learned":{"en":{"gonna":"10","bad":"13"},"English":{"yeah":"1"}}}"#).unwrap();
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
fn without_saws_own_folder_the_list_is_refused_in_words() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    assert!(word_stresses_kept(&state, "en").unwrap_err().contains("cannot find its own folder"));
    assert!(word_stresses_keep(&state, "en", stresses(&[("gonna", "10")])).unwrap_err().contains("cannot find its own folder"));
}

#[test]
fn its_file_is_word_stresses_json_in_saws_own_folder() {
    assert_eq!(learned_file_in(Path::new("/config")), PathBuf::from("/config/word-stresses.json"));
}
