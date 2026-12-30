use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use saw_core::storage::{
    BackupName, CHAT_FILE, LocalTime, PROJECT_FILE, PROJECT_FILE_LIMIT, StorageError, VERSION_FILE, VERSION_FILE_LIMIT, VERSIONS_FOLDER, VersionRead, audio_files_named,
    backup_name_free, backups_newest_first, opened_from_saved_bytes, version_name_checked, version_read_from_bytes, version_text,
};

use crate::{
    Backup, FileIdentity, UNFINISHED_SUFFIX, Writing, audio_file_in, carry_audio, files_copied_into, flush_folder_to_disk, inside, is_a_folder, kept_copy_opened,
    names_in, read_whole, write_and_flush_to_disk, write_into_folder,
};

const REMOVING_SUFFIX: &str = ".removing";

const VERSIONS_FOLDER_CALLED: &str = "kept versions folder";

const RENAMING: Writing = Writing { a_folder: "a folder", place_words: "the kept version's folder", retry_words: "try again" };

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptVersion {
    pub id: String,
    pub read: VersionRead,
}

pub struct VersionToKeep<'a> {
    pub name: &'a str,
    pub project_text: &'a str,
    pub chat_text: &'a str,
}

fn versions_folder(folder: &Path) -> PathBuf {
    folder.join(VERSIONS_FOLDER)
}

pub fn kept_versions(folder: &Path) -> Vec<KeptVersion> {
    let versions = versions_folder(folder);
    backups_newest_first(names_in(&versions).iter().map(String::as_str))
        .into_iter()
        .map(|id| KeptVersion { read: version_read_in(&versions.join(&id)), id })
        .collect()
}

fn version_read_in(version: &Path) -> VersionRead {
    match read_whole(version, VERSION_FILE, &VERSION_FILE_LIMIT) {
        Ok(bytes) => version_read_from_bytes(&bytes),
        Err(_) => VersionRead::Damaged,
    }
}

fn names_kept(folder: &Path) -> Vec<String> {
    kept_versions(folder).into_iter().filter_map(|kept| kept.read.name().map(str::to_string)).collect()
}

fn refused(why: impl std::fmt::Display) -> StorageError {
    StorageError::NotWritten(why.to_string())
}

pub fn keep_version(folder: &Path, to_keep: VersionToKeep, at: LocalTime) -> Result<KeptVersion, StorageError> {
    if !folder.is_dir() {
        return Err(refused("the song's folder is no longer there"));
    }
    let taken = names_kept(folder);
    let name = version_name_checked(to_keep.name, taken.iter().map(String::as_str)).map_err(refused)?;
    let versions = versions_folder(folder);
    let not_kept = |e: std::io::Error| refused(format!("the version could not be kept: {e}"));
    fs::create_dir_all(&versions).map_err(not_kept)?;
    inside(folder, &versions, VERSIONS_FOLDER_CALLED).map_err(not_kept)?;
    clear_what_was_left_unfinished(&versions);
    let id = backup_name_free(at, |id| versions.join(id).exists());
    let unfinished = versions.join(format!("{id}{UNFINISHED_SUFFIX}"));
    let files = [(PROJECT_FILE, to_keep.project_text.to_string()), (CHAT_FILE, to_keep.chat_text.to_string()), (VERSION_FILE, version_text(&name)?)];
    written_then_moved_into_place(&versions, &unfinished, &versions.join(&id), &files).map_err(|e| refused(format!("the version could not be kept: {e}")))?;
    Ok(KeptVersion { id, read: VersionRead::Named(name) })
}

fn written_then_moved_into_place(versions: &Path, unfinished: &Path, finished: &Path, files: &[(&str, String)]) -> std::io::Result<()> {
    let written = fs::create_dir(unfinished)
        .and_then(|()| files.iter().try_for_each(|(file, text)| write_and_flush_to_disk(&unfinished.join(file), text.as_bytes())))
        .and_then(|()| flush_folder_to_disk(unfinished))
        .and_then(|()| fs::rename(unfinished, finished))
        .and_then(|()| flush_folder_to_disk(versions));
    if written.is_err() {
        let _ = fs::remove_dir_all(unfinished);
    }
    written
}

fn clear_what_was_left_unfinished(versions: &Path) {
    names_in(versions)
        .iter()
        .filter(|name| name.ends_with(UNFINISHED_SUFFIX) || name.ends_with(REMOVING_SUFFIX))
        .for_each(|name| {
            let _ = fs::remove_dir_all(versions.join(name));
        });
}

fn kept_version_folder(folder: &Path, id: &str) -> Result<PathBuf, StorageError> {
    let version = versions_folder(folder).join(id);
    if BackupName::read(id).is_none() || !is_a_folder(&version) {
        return Err(StorageError::NotRead("that version is no longer kept".to_string()));
    }
    inside(folder, &version, VERSIONS_FOLDER_CALLED).map_err(|e| StorageError::NotRead(e.to_string()))?;
    Ok(version)
}

pub fn rename_version(folder: &Path, id: &str, typed: &str) -> Result<KeptVersion, StorageError> {
    let version = kept_version_folder(folder, id)?;
    let current = version_read_in(&version);
    let Some(was) = current.name() else {
        return Err(refused("a version that can't be read can't be renamed"));
    };
    let others: Vec<String> = names_kept(folder).into_iter().filter(|other| other != was).collect();
    let name = version_name_checked(typed, others.iter().map(String::as_str)).map_err(refused)?;
    let text = version_text(&name)?;
    write_into_folder(&version, VERSION_FILE, &RENAMING, |unfinished| write_and_flush_to_disk(unfinished, text.as_bytes()))?;
    Ok(KeptVersion { id: id.to_string(), read: VersionRead::Named(name) })
}

pub fn delete_version(folder: &Path, id: &str) -> Result<(), StorageError> {
    let version = kept_version_folder(folder, id)?;
    let versions = versions_folder(folder);
    let removing = versions.join(format!("{id}{REMOVING_SUFFIX}"));
    let not_deleted = |e: std::io::Error| refused(format!("the version could not be deleted: {e}"));
    if is_a_folder(&removing) {
        fs::remove_dir_all(&removing).map_err(not_deleted)?;
    }
    fs::rename(&version, &removing).and_then(|()| flush_folder_to_disk(&versions)).map_err(not_deleted)?;
    let _ = fs::remove_dir_all(&removing);
    Ok(())
}

pub fn open_version(folder: &Path, id: &str) -> Result<Backup, StorageError> {
    kept_copy_opened(&kept_version_folder(folder, id)?, "its song file is missing")
}

pub fn kept_version_name(folder: &Path, id: &str) -> Option<String> {
    let version = kept_version_folder(folder, id).ok()?;
    version_read_in(&version).name().map(str::to_string)
}

pub(crate) fn carry_versions(from: &Path, to: &Path, carried: &mut HashMap<FileIdentity, PathBuf>) -> Result<(), StorageError> {
    let from_versions = versions_folder(from);
    let ids = backups_newest_first(names_in(&from_versions).iter().map(String::as_str));
    if ids.is_empty() {
        return Ok(());
    }
    let to_versions = versions_folder(to);
    fs::create_dir_all(&to_versions).map_err(refused)?;
    ids.iter().try_for_each(|id| carry_version(from, &from_versions.join(id), to, id, carried))
}

fn carry_version(from: &Path, version: &Path, to: &Path, id: &str, carried: &mut HashMap<FileIdentity, PathBuf>) -> Result<(), StorageError> {
    let called = match version_read_in(version) {
        VersionRead::Named(name) => format!("\u{201c}{name}\u{201d}"),
        _ => format!("kept {id}"),
    };
    let not_carried = |why: String| refused(format!("the version {called} could not be copied: {why}"));
    let to_versions = versions_folder(to);
    if let Some(free) = place_to_carry(version, &to_versions, id) {
        let unfinished = to_versions.join(format!("{free}{UNFINISHED_SUFFIX}"));
        let _ = fs::remove_dir_all(&unfinished);
        copied_folder_then_moved(version, &unfinished, &to_versions.join(&free), &to_versions).map_err(|e| not_carried(e.to_string()))?;
    }
    let Some(project) = read_whole(version, PROJECT_FILE, &PROJECT_FILE_LIMIT).ok().and_then(|bytes| opened_from_saved_bytes(bytes).ok()) else {
        return Ok(());
    };
    audio_files_named(&project.project)
        .into_iter()
        .filter(|file| audio_file_in(from, file).is_file())
        .try_for_each(|file| carry_audio(from, to, file, carried))
        .map_err(|e| not_carried(e.to_string()))
}

fn place_to_carry(version: &Path, to_versions: &Path, id: &str) -> Option<String> {
    let there = to_versions.join(id);
    if !is_a_folder(&there) {
        return Some(id.to_string());
    }
    let same = |file: &str| matches!((fs::read(version.join(file)), fs::read(there.join(file))), (Ok(one), Ok(other)) if one == other);
    if [PROJECT_FILE, CHAT_FILE, VERSION_FILE].into_iter().all(same) {
        return None;
    }
    let read = BackupName::read(id)?;
    Some(backup_name_free(read.at(), |free| to_versions.join(free).exists()))
}

fn copied_folder_then_moved(version: &Path, unfinished: &Path, to: &Path, to_versions: &Path) -> std::io::Result<()> {
    fs::create_dir(unfinished)?;
    let copied = files_copied_into(version, unfinished, &[PROJECT_FILE, CHAT_FILE, VERSION_FILE])
        .and_then(|()| fs::rename(unfinished, to))
        .and_then(|()| flush_folder_to_disk(to_versions));
    if copied.is_err() {
        let _ = fs::remove_dir_all(unfinished);
    }
    copied
}
