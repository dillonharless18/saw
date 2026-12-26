use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use saw_core::storage::{ChatEntry, ConversationKept, PROJECT_FILE, SAFETY_COPY_FILE, SAFETY_COPY_FOLDER, Speaker, safety_copy_text};
use saw_disk::{forget_safety_copy, keep_safety_copy, open_safety_copy, project_written, safety_copy_written};

use crate::common::four_four_bars_long;

fn song(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("safety-copy-{name}.saw"));
    let _ = std::fs::remove_dir_all(&folder);
    saw_disk::save(&folder, &four_four_bars_long(4)).unwrap();
    folder
}

fn kept_text(bars: u32, said: &str) -> String {
    let entries = [ChatEntry::said(Speaker::User, said)];
    safety_copy_text(&four_four_bars_long(bars), ConversationKept { entries: &entries, lyrics: &[], summary: None, set_aside: &[] }).unwrap()
}

#[test]
fn a_safety_copy_is_kept_apart_from_the_saved_project_and_read_back_whole() {
    let folder = song("kept-apart");
    let saved = std::fs::read(folder.join(PROJECT_FILE)).unwrap();

    keep_safety_copy(&folder, &kept_text(9, "longer please")).unwrap();

    assert_eq!(std::fs::read(folder.join(PROJECT_FILE)).unwrap(), saved, "the saved project is unchanged");
    assert!(folder.join(SAFETY_COPY_FOLDER).join(SAFETY_COPY_FILE).is_file());
    let back = open_safety_copy(&folder).unwrap();
    assert_eq!(back.opened.project, four_four_bars_long(9));
    assert_eq!(back.chat.entries, [ChatEntry::said(Speaker::User, "longer please")]);
    assert_eq!(saw_disk::open(&folder).unwrap(), four_four_bars_long(4), "a normal open reads the saved project");
}

#[test]
fn a_newer_safety_copy_replaces_the_one_before_it() {
    let folder = song("replaced");
    keep_safety_copy(&folder, &kept_text(5, "one")).unwrap();
    keep_safety_copy(&folder, &kept_text(6, "two")).unwrap();
    assert_eq!(open_safety_copy(&folder).unwrap().opened.project, four_four_bars_long(6));
}

#[test]
fn a_safety_copy_written_after_the_save_reads_as_newer_than_the_saved_project() {
    let folder = song("newer");
    keep_safety_copy(&folder, &kept_text(5, "newer")).unwrap();
    let saved = project_written(&folder).unwrap();
    let copy = safety_copy_written(&folder).unwrap();
    assert!(copy >= saved);
    std::fs::File::options()
        .write(true)
        .open(folder.join(PROJECT_FILE))
        .unwrap()
        .set_modified(SystemTime::now() + Duration::from_secs(60))
        .unwrap();
    assert!(safety_copy_written(&folder).unwrap() < project_written(&folder).unwrap());
}

#[test]
fn forgetting_the_safety_copy_leaves_no_trace_of_it_and_can_be_done_twice() {
    let folder = song("forgotten");
    keep_safety_copy(&folder, &kept_text(5, "gone")).unwrap();

    forget_safety_copy(&folder).unwrap();
    forget_safety_copy(&folder).unwrap();

    assert!(!folder.join(SAFETY_COPY_FOLDER).exists());
    assert_eq!(safety_copy_written(&folder), None);
    assert!(folder.join(PROJECT_FILE).is_file());
}

#[test]
fn a_song_folder_that_is_no_longer_there_is_not_made_again_for_a_safety_copy() {
    let folder = song("moved-away");
    std::fs::remove_dir_all(&folder).unwrap();
    assert!(keep_safety_copy(&folder, &kept_text(5, "lost")).is_err());
    assert!(!folder.exists());
}

#[test]
fn an_autosave_folder_outside_the_song_is_neither_written_nor_read_nor_emptied() {
    let place = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("safety-copy-outside");
    let _ = std::fs::remove_dir_all(&place);
    let other = place.join("Other.saw");
    saw_disk::save(&other, &four_four_bars_long(4)).unwrap();
    keep_safety_copy(&other, &kept_text(9, "the other song's")).unwrap();
    let others_copy = other.join(SAFETY_COPY_FOLDER).join(SAFETY_COPY_FILE);
    let before = std::fs::read(&others_copy).unwrap();
    let folder = place.join("Song.saw");
    saw_disk::save(&folder, &four_four_bars_long(4)).unwrap();
    std::os::unix::fs::symlink(std::path::Path::new("..").join("Other.saw").join(SAFETY_COPY_FOLDER), folder.join(SAFETY_COPY_FOLDER)).unwrap();

    assert!(keep_safety_copy(&folder, &kept_text(5, "this song's")).is_err());
    assert_eq!(safety_copy_written(&folder), None);
    assert!(open_safety_copy(&folder).is_err());
    forget_safety_copy(&folder).unwrap();

    assert_eq!(std::fs::read(&others_copy).unwrap(), before);
}

#[test]
fn a_songs_own_stresses_come_back_whole_from_its_safety_copy() {
    let folder = song("own-stresses");
    let mut file: serde_json::Value = serde_json::from_str(&four_four_bars_long(4).to_file_text()).unwrap();
    file["word_stresses"] = serde_json::json!({ "en": { "glimmerous": "100" } });
    let project = saw_core::Project::from_file_text(&file.to_string()).unwrap();
    let text = safety_copy_text(&project, ConversationKept { entries: &[], lyrics: &[], summary: None, set_aside: &[] }).unwrap();

    keep_safety_copy(&folder, &text).unwrap();

    let back = open_safety_copy(&folder).unwrap();
    assert_eq!(back.opened.project.song_stresses(), project.song_stresses());
    assert!(!back.opened.project.song_stresses().is_empty());
}
