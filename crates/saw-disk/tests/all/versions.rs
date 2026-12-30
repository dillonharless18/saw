use std::fs;
use std::path::{Path, PathBuf};

use saw_core::storage::{
    BACKUPS_FOLDER, ChatEntry, LocalTime, PROJECT_FILE, Speaker, VERSION_FILE, VERSIONS_FOLDER, VersionRead, chat_text_to_save, project_text_to_save,
};
use saw_core::{AudioSource, Clip, Project, TrackKind};
use saw_disk::{self as disk, KeptVersion, VersionToKeep, delete_version, keep_version, kept_versions, open_version, rename_version};

use crate::common::{BAR, four_four_bars_long, open_chat_beside_no_drums};

const DEC_17_2026_14_03_22_UTC: i64 = 1_797_516_202;
const TAKE: &str = "audio/take 1.wav";

fn scratch_song(test: &str) -> PathBuf {
    let folder = saw_test_folders::scratch(&format!("versions-{test}")).join("Song.saw");
    fs::create_dir_all(&folder).unwrap();
    folder
}

fn minute(n: i64) -> LocalTime {
    LocalTime::at(DEC_17_2026_14_03_22_UTC + n * 60, 0)
}

fn said(text: &str) -> Vec<ChatEntry> {
    vec![ChatEntry::said(Speaker::User, text)]
}

fn kept(folder: &Path, name: &str, project: &Project, chat: &[ChatEntry], n: i64) -> Result<KeptVersion, String> {
    let project_text = project_text_to_save(project).unwrap();
    let chat_text = chat_text_to_save(chat, &[], None, &[]).unwrap();
    keep_version(folder, VersionToKeep { name, project_text: &project_text, chat_text: &chat_text }, minute(n)).map_err(|e| e.to_string())
}

fn named(id: &str, name: &str) -> KeptVersion {
    KeptVersion { id: id.to_string(), read: VersionRead::Named(name.to_string()) }
}

#[test]
fn a_kept_version_holds_the_song_and_its_conversation_and_opens_as_it_was() {
    let folder = scratch_song("kept");
    disk::save(&folder, &four_four_bars_long(4)).unwrap();

    let version = kept(&folder, "before the new chorus", &four_four_bars_long(8), &said("eight bars now"), 0).unwrap();

    assert_eq!(version, named("2026-12-17 14.03.22", "before the new chorus"));
    assert_eq!(kept_versions(&folder), std::slice::from_ref(&version));
    let opened = open_version(&folder, &version.id).unwrap();
    assert_eq!(opened.opened.project, four_four_bars_long(8));
    assert_eq!(opened.chat.entries, said("eight bars now"));
    assert_eq!(disk::open(&folder).unwrap(), four_four_bars_long(4), "the song as saved is untouched");
    assert!(folder.join(VERSIONS_FOLDER).join(&version.id).join(VERSION_FILE).is_file());
    assert!(!folder.join(BACKUPS_FOLDER).exists());
}

#[test]
fn versions_are_listed_newest_first_and_a_second_in_the_same_second_is_numbered() {
    let folder = scratch_song("listed");
    let song = four_four_bars_long(4);
    kept(&folder, "one", &song, &[], 0).unwrap();
    kept(&folder, "two", &song, &[], 5).unwrap();
    kept(&folder, "three", &song, &[], 5).unwrap();

    assert_eq!(
        kept_versions(&folder),
        [named("2026-12-17 14.08.22 2", "three"), named("2026-12-17 14.08.22", "two"), named("2026-12-17 14.03.22", "one")]
    );
}

#[test]
fn a_second_version_with_a_name_already_kept_is_refused_and_nothing_is_written() {
    let folder = scratch_song("same-name");
    kept(&folder, "Verse idea", &four_four_bars_long(4), &[], 0).unwrap();

    let refused = kept(&folder, " verse IDEA ", &four_four_bars_long(8), &[], 1);

    assert_eq!(refused, Err("it could not be written: A version called \u{201c}Verse idea\u{201d} is already kept.".to_string()));
    assert_eq!(kept_versions(&folder).len(), 1);
}

#[test]
fn a_name_with_characters_no_file_name_can_hold_is_kept_as_typed() {
    let folder = scratch_song("odd-name");

    let version = kept(&folder, "a/b: \u{201c}c\u{201d}? ../..", &four_four_bars_long(4), &[], 0).unwrap();

    assert_eq!(kept_versions(&folder), [named(&version.id, "a/b: \u{201c}c\u{201d}? ../..")]);
    assert_eq!(fs::read_dir(folder.join(VERSIONS_FOLDER)).unwrap().count(), 1);
}

#[test]
fn a_keep_cut_off_halfway_is_never_listed_and_is_cleared_by_the_next_keep() {
    let folder = scratch_song("crash");
    let versions = folder.join(VERSIONS_FOLDER);
    let half = versions.join("2026-12-17 14.03.22.saving");
    fs::create_dir_all(&half).unwrap();
    fs::write(half.join(PROJECT_FILE), "{ half a song").unwrap();
    fs::create_dir_all(versions.join("2026-12-17 14.00.00.removing")).unwrap();

    assert_eq!(kept_versions(&folder), []);

    let version = kept(&folder, "whole", &four_four_bars_long(4), &[], 0).unwrap();
    assert_eq!(kept_versions(&folder), [version]);
    let mut left: Vec<String> = fs::read_dir(&versions).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    left.sort();
    assert_eq!(left, ["2026-12-17 14.03.22"]);
}

#[test]
fn a_keep_that_fails_partway_leaves_nothing_listed_and_nothing_behind() {
    let folder = scratch_song("fails");
    let versions = folder.join(VERSIONS_FOLDER);
    fs::create_dir_all(&versions).unwrap();
    fs::write(versions.join("2026-12-17 14.03.22.saving"), "a file in the way").unwrap();

    let refused = kept(&folder, "blocked", &four_four_bars_long(4), &[], 0);

    assert!(refused.unwrap_err().contains("the version could not be kept"));
    assert_eq!(kept_versions(&folder), []);
}

#[test]
fn a_version_can_be_renamed_to_any_name_not_already_kept() {
    let folder = scratch_song("rename");
    let first = kept(&folder, "first", &four_four_bars_long(4), &said("hello"), 0).unwrap();
    kept(&folder, "second", &four_four_bars_long(4), &[], 1).unwrap();

    assert_eq!(rename_version(&folder, &first.id, "  First draft "), Ok(named(&first.id, "First draft")));
    assert_eq!(rename_version(&folder, &first.id, "FIRST DRAFT"), Ok(named(&first.id, "FIRST DRAFT")), "its own name may change case");
    assert!(rename_version(&folder, &first.id, "Second").unwrap_err().to_string().contains("already kept"));
    assert!(rename_version(&folder, &first.id, "").unwrap_err().to_string().contains("Give the version a name"));
    assert_eq!(kept_versions(&folder)[1], named(&first.id, "FIRST DRAFT"));
    assert_eq!(open_version(&folder, &first.id).unwrap().chat.entries, said("hello"));
}

#[test]
fn a_deleted_version_is_gone_and_the_others_stay() {
    let folder = scratch_song("delete");
    let first = kept(&folder, "first", &four_four_bars_long(4), &[], 0).unwrap();
    let second = kept(&folder, "second", &four_four_bars_long(4), &[], 1).unwrap();

    delete_version(&folder, &first.id).unwrap();

    assert_eq!(kept_versions(&folder), [second]);
    assert!(!folder.join(VERSIONS_FOLDER).join(&first.id).exists());
    assert!(delete_version(&folder, &first.id).unwrap_err().to_string().contains("no longer kept"));
}

#[test]
fn only_kept_versions_are_reached_by_id() {
    let folder = scratch_song("ids");
    kept(&folder, "x", &four_four_bars_long(4), &[], 0).unwrap();

    for id in ["../Backups", "..", "notes", "2026-12-17 14.03.22.saving"] {
        assert!(open_version(&folder, id).is_err(), "{id}");
        assert!(delete_version(&folder, id).is_err(), "{id}");
    }
    assert_eq!(kept_versions(&folder).len(), 1);
}

#[test]
fn a_damaged_version_or_one_from_a_newer_saw_is_listed_by_its_date_and_can_still_be_deleted() {
    let folder = scratch_song("damaged");
    let damaged = kept(&folder, "damaged", &four_four_bars_long(4), &[], 0).unwrap();
    let newer = kept(&folder, "newer", &four_four_bars_long(4), &[], 1).unwrap();
    let versions = folder.join(VERSIONS_FOLDER);
    fs::write(versions.join(&damaged.id).join(VERSION_FILE), "{ not whole").unwrap();
    fs::write(versions.join(&newer.id).join(VERSION_FILE), r#"{"format":"saw-kept-version","version":99,"name":"newer","songFileVersion":1}"#).unwrap();
    fs::write(versions.join(&damaged.id).join(PROJECT_FILE), "{ not whole").unwrap();

    assert_eq!(
        kept_versions(&folder),
        [
            KeptVersion { id: newer.id.clone(), read: VersionRead::MadeByANewerSaw },
            KeptVersion { id: damaged.id.clone(), read: VersionRead::Damaged },
        ]
    );
    assert!(rename_version(&folder, &damaged.id, "fixed").is_err());
    assert!(open_version(&folder, &damaged.id).is_err());
    delete_version(&folder, &damaged.id).unwrap();
    assert_eq!(kept_versions(&folder).len(), 1);
}

fn with_a_take(file: &str) -> Project {
    let mut project = four_four_bars_long(4);
    let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
    let clip = project.add_clip(Clip::audio(BAR, AudioSource::new(file, 0, 44_100, 44_100)).named("Take"));
    project.place_clip(vocals, clip, BAR);
    project
}

fn put_audio(folder: &Path, file: &str) {
    let path = disk::audio_file_in(folder, file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("the samples of {file}")).unwrap();
}

#[test]
fn save_as_takes_the_kept_versions_and_the_audio_only_they_use_to_the_new_folder() {
    let scratch = saw_test_folders::scratch("versions-save-as");
    let (old, new) = (scratch.join("Song.saw"), scratch.join("Song copy.saw"));
    let with_take = with_a_take(TAKE);
    disk::save(&old, &with_take).unwrap();
    put_audio(&old, TAKE);
    let version = kept(&old, "with the take", &with_take, &said("a take"), 0).unwrap();
    let without = four_four_bars_long(4);
    disk::save(&old, &without).unwrap();

    disk::save_carrying_audio(Some(&old), &new, &without).unwrap();
    fs::remove_dir_all(&old).unwrap();

    assert_eq!(kept_versions(&new), std::slice::from_ref(&version));
    let opened = open_version(&new, &version.id).unwrap();
    assert_eq!(opened.opened.project, with_take);
    assert_eq!(opened.chat.entries, said("a take"));
    assert_eq!(fs::read_to_string(disk::audio_file_in(&new, TAKE)).unwrap(), format!("the samples of {TAKE}"));
    assert!(!new.join(BACKUPS_FOLDER).exists(), "backups stay with the old song");
}

#[test]
fn save_as_carries_a_version_whose_audio_is_already_gone_without_refusing() {
    let scratch = saw_test_folders::scratch("versions-save-as-gone");
    let (old, new) = (scratch.join("Song.saw"), scratch.join("Song copy.saw"));
    disk::save(&old, &four_four_bars_long(4)).unwrap();
    let version = kept(&old, "lost take", &with_a_take(TAKE), &[], 0).unwrap();

    disk::save_carrying_audio(Some(&old), &new, &four_four_bars_long(4)).unwrap();

    assert_eq!(kept_versions(&new), [version]);
}

#[test]
fn a_version_kept_is_read_back_with_its_conversation_as_written() {
    let folder = scratch_song("chat");
    let version = kept(&folder, "x", &four_four_bars_long(4), &said("one"), 0).unwrap();

    let chat = open_chat_beside_no_drums(&folder.join(VERSIONS_FOLDER).join(&version.id)).unwrap();

    assert_eq!(chat.entries, said("one"));
}

#[test]
fn a_song_whose_folder_is_gone_keeps_no_version_and_makes_no_folder() {
    let folder = saw_test_folders::scratch("versions-gone").join("Song.saw");

    assert!(kept(&folder, "x", &four_four_bars_long(4), &[], 0).unwrap_err().contains("the song's folder is no longer there"));
    assert!(!folder.exists());
}

#[test]
fn save_as_over_a_folder_holding_another_version_of_the_same_second_keeps_both() {
    let scratch = saw_test_folders::scratch("versions-save-as-clash");
    let (old, new) = (scratch.join("Song.saw"), scratch.join("Other.saw"));
    disk::save(&old, &four_four_bars_long(4)).unwrap();
    disk::save(&new, &four_four_bars_long(2)).unwrap();
    kept(&old, "ours", &four_four_bars_long(4), &[], 0).unwrap();
    kept(&new, "theirs", &four_four_bars_long(2), &[], 0).unwrap();

    disk::save_carrying_audio(Some(&old), &new, &four_four_bars_long(4)).unwrap();

    assert_eq!(kept_versions(&new), [named("2026-12-17 14.03.22 2", "ours"), named("2026-12-17 14.03.22", "theirs")]);
}

#[test]
fn save_as_again_over_the_same_copy_carries_no_version_twice() {
    let scratch = saw_test_folders::scratch("versions-save-as-twice");
    let (old, new) = (scratch.join("Song.saw"), scratch.join("Song copy.saw"));
    disk::save(&old, &four_four_bars_long(4)).unwrap();
    let version = kept(&old, "ours", &four_four_bars_long(4), &[], 0).unwrap();

    disk::save_carrying_audio(Some(&old), &new, &four_four_bars_long(4)).unwrap();
    disk::save_carrying_audio(Some(&old), &new, &four_four_bars_long(4)).unwrap();

    assert_eq!(kept_versions(&new), [version]);
}

#[cfg(unix)]
#[test]
fn save_as_copies_no_file_a_kept_version_only_links_to() {
    let scratch = saw_test_folders::scratch("versions-save-as-link");
    let (old, new) = (scratch.join("Song.saw"), scratch.join("Song copy.saw"));
    disk::save(&old, &four_four_bars_long(4)).unwrap();
    let version = kept(&old, "linked", &four_four_bars_long(4), &[], 0).unwrap();
    let outside = scratch.join("private.txt");
    fs::write(&outside, "not the song's").unwrap();
    let chat = old.join(VERSIONS_FOLDER).join(&version.id).join(saw_core::storage::CHAT_FILE);
    fs::remove_file(&chat).unwrap();
    std::os::unix::fs::symlink(&outside, &chat).unwrap();

    disk::save_carrying_audio(Some(&old), &new, &four_four_bars_long(4)).unwrap();

    assert!(!new.join(VERSIONS_FOLDER).join(&version.id).join(saw_core::storage::CHAT_FILE).exists());
    assert_eq!(kept_versions(&new), [version]);
}
