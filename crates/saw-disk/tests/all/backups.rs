use std::path::{Path, PathBuf};

use saw_core::storage::{BACKUPS_FOLDER, CHAT_FILE, ChatEntry, LocalTime, PROJECT_FILE, Speaker};
use saw_disk::{backups, open_backup, start_a_backup};

use crate::common::{four_four_bars_long, open_chat_beside_no_drums, save_chat};

const DEC_17_2026_14_03_22_UTC: i64 = 1_797_516_202;

fn scratch_song(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("backups-{name}.saw"));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

fn minute(n: i64) -> impl FnOnce(std::time::SystemTime) -> LocalTime {
    move |_| LocalTime::at(DEC_17_2026_14_03_22_UTC + n * 60, 0)
}

fn saved_with_a_backup(folder: &Path, bars: u32, n: i64) -> Option<String> {
    let project = four_four_bars_long(bars);
    let started = start_a_backup(folder, &project, minute(n)).unwrap();
    saw_disk::save(folder, &project).unwrap();
    started.map(|started| started.finish().unwrap())
}

#[test]
fn the_first_save_of_a_song_makes_no_backup() {
    let folder = scratch_song("first");

    assert_eq!(saved_with_a_backup(&folder, 4, 0), None);

    assert!(!folder.join(BACKUPS_FOLDER).exists());
    assert_eq!(backups(&folder), Vec::<String>::new());
}

#[test]
fn a_save_keeps_the_project_and_conversation_it_replaces_named_by_when_they_were_saved() {
    let folder = scratch_song("kept");
    saved_with_a_backup(&folder, 4, 0);
    save_chat(&folder, &[ChatEntry::said(Speaker::User, "four bars")], &[]).unwrap();
    let saved = std::fs::read(folder.join(PROJECT_FILE)).unwrap();

    let kept = saved_with_a_backup(&folder, 8, 1);

    assert_eq!(kept.as_deref(), Some("2026-12-17 14.04.22"));
    let backup = folder.join(BACKUPS_FOLDER).join("2026-12-17 14.04.22");
    assert_eq!(std::fs::read(backup.join(PROJECT_FILE)).unwrap(), saved);
    assert_eq!(open_chat_beside_no_drums(&backup).unwrap().entries, [ChatEntry::said(Speaker::User, "four bars")]);
    assert_eq!(saw_disk::open(&folder).unwrap(), four_four_bars_long(8));
    assert!(folder.join(CHAT_FILE).is_file(), "the conversation stays with the song too");
}

#[test]
fn a_save_that_changes_nothing_makes_no_backup() {
    let folder = scratch_song("same");
    saved_with_a_backup(&folder, 4, 0);

    assert_eq!(saved_with_a_backup(&folder, 4, 1), None);
    assert_eq!(backups(&folder), Vec::<String>::new());
}

#[test]
fn the_eleventh_backup_drops_the_oldest_and_they_are_listed_newest_first() {
    let folder = scratch_song("eleven");
    saved_with_a_backup(&folder, 1, 0);
    let kept: Vec<String> = (2..=12).map(|bars| saved_with_a_backup(&folder, bars, i64::from(bars)).unwrap()).collect();

    let listed = backups(&folder);

    assert_eq!(listed.len(), 10);
    assert_eq!(listed, kept[1..].iter().rev().cloned().collect::<Vec<_>>());
    assert!(!folder.join(BACKUPS_FOLDER).join(&kept[0]).exists());
    assert_eq!(open_backup(&folder, &listed[9]).unwrap().opened.project, four_four_bars_long(2), "the oldest left holds the second save");
}

#[test]
fn two_backups_in_the_same_second_are_both_kept() {
    let folder = scratch_song("same-second");
    saved_with_a_backup(&folder, 1, 0);
    saved_with_a_backup(&folder, 2, 0);
    saved_with_a_backup(&folder, 3, 0);

    assert_eq!(backups(&folder), ["2026-12-17 14.03.22 2", "2026-12-17 14.03.22"]);
}

#[test]
fn a_backup_opens_with_its_project_and_conversation() {
    let folder = scratch_song("opened");
    saved_with_a_backup(&folder, 4, 0);
    save_chat(&folder, &[ChatEntry::said(Speaker::User, "four bars")], &[]).unwrap();
    let name = saved_with_a_backup(&folder, 8, 1).unwrap();

    let backup = open_backup(&folder, &name).unwrap();

    assert_eq!(backup.opened.project, four_four_bars_long(4));
    assert_eq!(backup.chat.entries, [ChatEntry::said(Speaker::User, "four bars")]);
}

#[test]
fn only_a_backups_own_name_is_opened() {
    let folder = scratch_song("names");
    saved_with_a_backup(&folder, 4, 0);

    assert!(open_backup(&folder, "..").is_err());
    assert!(open_backup(&folder, "../../elsewhere").is_err());
    assert!(open_backup(&folder, "2026-12-17 14.03.22").is_err_and(|e| e.to_string().contains("no longer there")));
}

#[test]
fn what_else_is_in_the_backups_folder_is_left_alone() {
    let folder = scratch_song("others");
    saved_with_a_backup(&folder, 1, 0);
    std::fs::create_dir_all(folder.join(BACKUPS_FOLDER).join("mine")).unwrap();
    std::fs::write(folder.join(BACKUPS_FOLDER).join("notes.txt"), "keep").unwrap();
    (2..=13).for_each(|bars| {
        saved_with_a_backup(&folder, bars, i64::from(bars));
    });

    assert_eq!(backups(&folder).len(), 10);
    assert!(folder.join(BACKUPS_FOLDER).join("mine").is_dir());
    assert!(folder.join(BACKUPS_FOLDER).join("notes.txt").is_file());
}

#[test]
fn a_backup_given_up_leaves_nothing_behind_and_pushes_nothing_out() {
    let folder = scratch_song("given-up");
    saved_with_a_backup(&folder, 1, 0);
    let kept: Vec<String> = (2..=11).filter_map(|bars| saved_with_a_backup(&folder, bars, i64::from(bars))).collect();

    start_a_backup(&folder, &four_four_bars_long(20), minute(30)).unwrap().unwrap().give_up();

    assert_eq!(backups(&folder), kept.iter().rev().cloned().collect::<Vec<_>>());
    assert_eq!(std::fs::read_dir(folder.join(BACKUPS_FOLDER)).unwrap().count(), 10);
}

#[test]
fn a_backup_named_older_than_the_ten_kept_is_still_kept() {
    let folder = scratch_song("named-older");
    saved_with_a_backup(&folder, 1, 0);
    (2..=11).for_each(|bars| {
        saved_with_a_backup(&folder, bars, 100 + i64::from(bars));
    });

    let made = saved_with_a_backup(&folder, 12, -100).unwrap();

    assert_eq!(backups(&folder).len(), 10);
    assert!(backups(&folder).contains(&made));
}

#[test]
fn a_backup_copies_no_file_that_lies_outside_the_song() {
    let place = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("backups-outside");
    let _ = std::fs::remove_dir_all(&place);
    let elsewhere = place.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::fs::write(elsewhere.join("private"), "not the song's").unwrap();
    let folder = place.join("Song.saw");
    saw_disk::save(&folder, &four_four_bars_long(4)).unwrap();
    std::os::unix::fs::symlink(Path::new("..").join("elsewhere").join("private"), folder.join(CHAT_FILE)).unwrap();
    assert!(open_chat_beside_no_drums(&folder).is_err(), "the song's own read refuses it");

    let name = saved_with_a_backup(&folder, 8, 1).unwrap();

    let backup = folder.join(BACKUPS_FOLDER).join(name);
    assert!(backup.join(PROJECT_FILE).is_file());
    assert!(!backup.join(CHAT_FILE).exists());
}

fn with_its_own_stresses(bars: u32) -> saw_core::Project {
    let mut file: serde_json::Value = serde_json::from_str(&four_four_bars_long(bars).to_file_text()).unwrap();
    file["word_stresses"] = serde_json::json!({ "en": { "glimmerous": "100" }, "es": { "vamo": "10" } });
    saw_core::Project::from_file_text(&file.to_string()).unwrap()
}

#[test]
fn a_songs_own_stresses_come_back_whole_from_its_backup() {
    let folder = scratch_song("own-stresses");
    let project = with_its_own_stresses(4);
    saw_disk::save(&folder, &project).unwrap();
    let started = start_a_backup(&folder, &four_four_bars_long(8), minute(1)).unwrap().unwrap();
    saw_disk::save(&folder, &four_four_bars_long(8)).unwrap();
    let kept = started.finish().unwrap();

    let back = open_backup(&folder, &kept).unwrap();

    assert_eq!(back.opened.project.song_stresses(), project.song_stresses());
    assert!(!back.opened.project.song_stresses().is_empty());
}
