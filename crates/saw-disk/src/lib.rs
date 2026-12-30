use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use saw_core::storage::{
    CHAT_FILE, CHAT_FILE_LIMIT, ChatEntry, ChatSummary, FileLimit, LyricsCard, PROJECT_FILE, PROJECT_FILE_LIMIT, SavedChat, StorageError, audio_files_named,
    TAUGHT_SOUNDS_FILE, TAUGHT_SOUNDS_FILE_LIMIT, TaughtSoundsRead, chat_from_saved_bytes, chat_text_to_save, OpenedFile, opened_from_saved_bytes,
    project_text_to_save, taught_sounds_read_from_bytes, taught_sounds_text_to_keep,
};
use saw_core::storage::{BACKUPS_FOLDER, BackupName, LocalTime, backup_name_free, backups_beyond_kept, backups_newest_first};
use saw_core::storage::{SAFETY_COPY_FILE, SAFETY_COPY_FILE_LIMIT, SAFETY_COPY_FOLDER, SafetyCopy, safety_copy_from_saved_bytes};
use saw_core::{Project, SetAside, TaughtSounds, TrackId};

pub mod export;
mod versions;

pub use versions::{KeptVersion, VersionToKeep, delete_version, keep_version, kept_version_name, kept_versions, open_version, rename_version};

pub fn save(folder: &Path, project: &Project) -> Result<(), StorageError> {
    write_whole(folder, PROJECT_FILE, &project_text_to_save(project)?)
}

pub fn save_carrying_audio(from: Option<&Path>, to: &Path, project: &Project) -> Result<(), StorageError> {
    let text = project_text_to_save(project)?;
    if let Some(from) = from.filter(|from| !is_the_same_folder(from, to)) {
        let mut carried = HashMap::new();
        audio_files_named(project).into_iter().try_for_each(|file| carry_audio(from, to, file, &mut carried))?;
        versions::carry_versions(from, to, &mut carried)?;
    }
    write_whole(to, PROJECT_FILE, &text)
}

fn is_the_same_folder(one: &Path, other: &Path) -> bool {
    matches!((fs::canonicalize(one), fs::canonicalize(other)), (Ok(one), Ok(other)) if one == other)
}

fn carry_audio(from: &Path, to: &Path, file: &str, carried: &mut HashMap<FileIdentity, PathBuf>) -> Result<(), StorageError> {
    let carry = |found: AudioFileFound| match carried.get(&found.identity) {
        Some(copy) => linked_into_place(copy, to, file),
        None => copied_into_place(&found.path, to, file).map(|()| {
            carried.insert(found.identity, audio_file_in(to, file));
        }),
    };
    audio_file_to_read(from, file)
        .map_err(|e| e.to_string())
        .and_then(carry)
        .map_err(|why| StorageError::NotWritten(format!("the audio file {file} could not be copied: {why}")))
}

fn linked_into_place(copy: &Path, to: &Path, file: &str) -> Result<(), String> {
    let named = audio_file_in(to, file);
    if is_the_same_file(copy, &named) {
        return Ok(());
    }
    put_into_its_folder(to, file, |unfinished| fs::hard_link(copy, unfinished))
}

fn is_the_same_file(one: &Path, other: &Path) -> bool {
    matches!((fs::metadata(one), fs::metadata(other)), (Ok(a), Ok(b)) if identity_of(&a, one) == identity_of(&b, other))
}

pub fn copy_audio_in(folder: &Path, from: &Path, file: &str) -> Result<(), StorageError> {
    copied_into_place(from, folder, file).map_err(|why| StorageError::NotWritten(format!("the audio could not be copied into the project: {why}")))
}

fn copied_into_place(source: &Path, to: &Path, file: &str) -> Result<(), String> {
    put_into_its_folder(to, file, |unfinished| {
        fs::copy(source, unfinished)?;
        File::open(unfinished)?.sync_all()
    })
}

fn put_into_its_folder(to: &Path, file: &str, put: impl FnOnce(&Path) -> std::io::Result<()>) -> Result<(), String> {
    let (folders_inside, file_name) = file.rsplit_once('/').unwrap_or(("", file));
    let folder = audio_file_in(to, folders_inside);
    let made_inside = |folder: &Path| folder_inside(to, folder).map_err(|e| e.to_string());
    made_inside(folder.ancestors().find(|made| made.exists()).unwrap_or(&folder))?;
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    made_inside(&folder)?;
    put_beside_then_move_into_place(&folder, file_name, &SAVING, put)
}

fn folder_inside(to: &Path, folder: &Path) -> std::io::Result<()> {
    if !to.exists() {
        return Ok(());
    }
    inside(to, folder, AUDIO_FOLDER_CALLED).map(|_| ())
}

fn write_whole(folder: &Path, file_name: &str, text: &str) -> Result<(), StorageError> {
    write_into_folder(folder, file_name, &SAVING, |unfinished| write_and_flush_to_disk(unfinished, text.as_bytes()))
}

pub(crate) fn write_into_folder(
    folder: &Path,
    file_name: &str,
    writing: &Writing,
    put: impl FnOnce(&Path) -> std::io::Result<()>,
) -> Result<(), StorageError> {
    if is_taken_by_a_file(folder) {
        return Err(StorageError::NotWritten(format!("there is a file of that name, which is not {}", writing.a_folder)));
    }
    fs::create_dir_all(folder).map_err(not_written)?;
    put_beside_then_move_into_place(folder, file_name, writing, put).map_err(StorageError::NotWritten)
}

pub(crate) struct Writing {
    pub(crate) a_folder: &'static str,
    pub(crate) place_words: &'static str,
    pub(crate) retry_words: &'static str,
}

const SAVING: Writing = Writing { a_folder: "a project folder", place_words: "the project folder", retry_words: "save again" };

fn put_beside_then_move_into_place(
    folder: &Path,
    file_name: &str,
    writing: &Writing,
    put: impl FnOnce(&Path) -> std::io::Result<()>,
) -> Result<(), String> {
    let finished = folder.join(file_name);
    if is_a_folder(&finished) {
        return Err(format!("a folder named {file_name} is in the way in {}; move it and {}", writing.place_words, writing.retry_words));
    }
    let unfinished = unfinished_name_clear_of_folders(folder, file_name, writing)?;
    put_then_move(folder, &unfinished, &finished, put).map_err(|e| {
        let _ = fs::remove_file(&unfinished);
        e.to_string()
    })
}

fn put_then_move(folder: &Path, unfinished: &Path, finished: &Path, put: impl FnOnce(&Path) -> std::io::Result<()>) -> std::io::Result<()> {
    clear_away(unfinished)?;
    put(unfinished)?;
    fs::rename(unfinished, finished)?;
    flush_folder_to_disk(folder)
}

const UNFINISHED_SUFFIX: &str = ".saving";

const UNFINISHED_NAMES_TRIED: usize = 8;

fn is_a_folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|found| found.is_dir())
}

fn unfinished_name_clear_of_folders(folder: &Path, file_name: &str, writing: &Writing) -> Result<PathBuf, String> {
    let unfinished = format!("{file_name}{UNFINISHED_SUFFIX}");
    std::iter::once(unfinished.clone())
        .chain((1..UNFINISHED_NAMES_TRIED).map(|n| format!("{unfinished}-{n}")))
        .map(|name| folder.join(name))
        .find(|path| !is_a_folder(path))
        .ok_or_else(|| {
            format!(
                "folders named {unfinished} and {unfinished}-1 to -{} are in the way in {}; move them and {}",
                UNFINISHED_NAMES_TRIED - 1,
                writing.place_words,
                writing.retry_words
            )
        })
}

fn is_taken_by_a_file(folder: &Path) -> bool {
    folder.exists() && !folder.is_dir()
}

#[cfg(unix)]
fn flush_folder_to_disk(folder: &Path) -> std::io::Result<()> {
    File::open(folder)?.sync_all()
}

#[cfg(not(unix))]
fn flush_folder_to_disk(_folder: &Path) -> std::io::Result<()> {
    Ok(())
}

pub(crate) fn write_and_flush_to_disk(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = File::create_new(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

fn clear_away(path: &Path) -> std::io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        cleared => cleared,
    }
}

fn not_written(e: std::io::Error) -> StorageError {
    StorageError::NotWritten(e.to_string())
}

pub fn open(folder: &Path) -> Result<Project, StorageError> {
    open_with_what_was_left_behind(folder).map(|opened| opened.project)
}

pub fn open_with_what_was_left_behind(folder: &Path) -> Result<OpenedFile, StorageError> {
    let bytes = read_whole(folder, PROJECT_FILE, &PROJECT_FILE_LIMIT).map_err(|e| {
        if means_no_project_there(e.kind()) {
            StorageError::NotAProject
        } else {
            not_read(e)
        }
    })?;
    opened_from_saved_bytes(bytes)
}

fn read_whole(folder: &Path, file_name: &str, limit: &FileLimit) -> std::io::Result<Vec<u8>> {
    let (found, path) = ordinary_file_inside(folder, &folder.join(file_name), limit.called)?;
    check_held(found.len(), limit)?;
    let bytes = read_enough_to_tell_it_is_too_large(&path, limit.largest_bytes)?;
    check_held(bytes.len() as u64, limit)?;
    Ok(bytes)
}

fn ordinary_file_inside(folder: &Path, path: &Path, called: &str) -> std::io::Result<(fs::Metadata, PathBuf)> {
    let found = ordinary_file_at(path, called)?;
    Ok((found, inside(folder, path, called)?))
}

fn ordinary_file_at(path: &Path, called: &str) -> std::io::Result<fs::Metadata> {
    let found = fs::metadata(path)?;
    if !found.is_file() {
        return Err(std::io::Error::other(format!("the {called} is not an ordinary file")));
    }
    Ok(found)
}

fn inside(folder: &Path, path: &Path, called: &str) -> std::io::Result<PathBuf> {
    let resolved = fs::canonicalize(path)?;
    if !resolved.starts_with(fs::canonicalize(folder)?) {
        return Err(std::io::Error::other(format!("the {called} lies outside the project folder")));
    }
    Ok(resolved)
}

fn check_held(bytes: u64, limit: &FileLimit) -> std::io::Result<()> {
    if !limit.holds(bytes) {
        return Err(std::io::Error::other(limit.larger_than_read()));
    }
    Ok(())
}

fn read_enough_to_tell_it_is_too_large(path: &Path, largest_bytes: u64) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?.take(largest_bytes + 1).read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn means_no_project_there(kind: ErrorKind) -> bool {
    matches!(kind, ErrorKind::NotFound | ErrorKind::NotADirectory)
}

fn not_read(e: std::io::Error) -> StorageError {
    StorageError::NotRead(e.to_string())
}

pub fn audio_file_in(folder: &Path, file: &str) -> PathBuf {
    file.split('/').fold(folder.to_path_buf(), |path, part| path.join(part))
}

const AUDIO_FILE_CALLED: &str = "audio file";

const AUDIO_FOLDER_CALLED: &str = "audio folder";

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FileIdentity(Identity);

#[cfg(unix)]
type Identity = (u64, u64);

#[cfg(not(unix))]
type Identity = PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioFileFound {
    pub path: PathBuf,
    pub identity: FileIdentity,
}

pub fn audio_file_to_read(folder: &Path, file: &str) -> std::io::Result<AudioFileFound> {
    let named = audio_file_in(folder, file);
    let (found, path) = ordinary_file_inside(folder, &named, AUDIO_FILE_CALLED)?;
    Ok(AudioFileFound { identity: identity_of(&found, &path), path })
}

#[cfg(unix)]
fn identity_of(found: &fs::Metadata, _path: &Path) -> FileIdentity {
    use std::os::unix::fs::MetadataExt;
    FileIdentity((found.dev(), found.ino()))
}

#[cfg(not(unix))]
fn identity_of(_found: &fs::Metadata, path: &Path) -> FileIdentity {
    FileIdentity(path.to_path_buf())
}

pub fn remember_last(marker: &Path, folder: &Path) {
    let Some(folder) = folder.to_str() else {
        return;
    };
    if let Some(parent) = marker.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(marker, folder);
}

pub fn last_project(marker: &Path) -> Option<PathBuf> {
    let noted = fs::read_to_string(marker).ok()?;
    let noted = noted.trim();
    (!noted.is_empty()).then(|| PathBuf::from(noted))
}

pub fn forget_last(marker: &Path) {
    let _ = fs::remove_file(marker);
}

fn last_written(file: &Path) -> SystemTime {
    fs::metadata(file).and_then(|found| found.modified()).unwrap_or_else(|_| SystemTime::now())
}

pub fn save_chat(folder: &Path, entries: &[ChatEntry], lyrics: &[LyricsCard], summary: Option<&ChatSummary>, set_aside: &[SetAside]) -> Result<(), StorageError> {
    write_whole(folder, CHAT_FILE, &chat_text_to_save(entries, lyrics, summary, set_aside)?)
}

pub fn open_chat(folder: &Path, kit_tracks: &HashSet<TrackId>) -> Result<SavedChat, StorageError> {
    let Some(bytes) = read_if_there(folder, CHAT_FILE, &CHAT_FILE_LIMIT)? else {
        return Ok(SavedChat::default());
    };
    chat_from_saved_bytes(bytes, last_written(&folder.join(CHAT_FILE)), kit_tracks)
}

fn read_if_there(folder: &Path, file_name: &str, limit: &FileLimit) -> Result<Option<Vec<u8>>, StorageError> {
    match read_whole(folder, file_name, limit) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(not_read(e)),
    }
}

const KEEPING_SAFE: Writing = Writing {
    a_folder: "a folder",
    place_words: "the folder SAW keeps its safety copy in",
    retry_words: "edit again",
};

pub fn safety_copy_folder(place: &Path) -> PathBuf {
    place.join(SAFETY_COPY_FOLDER)
}

pub fn keep_safety_copy(place: &Path, text: &str) -> Result<(), StorageError> {
    if !place.is_dir() {
        return Err(StorageError::NotWritten(format!("{} is no longer there", place.display())));
    }
    let folder = safety_copy_folder_inside(place).map_err(not_written)?;
    write_into_folder(&folder, SAFETY_COPY_FILE, &KEEPING_SAFE, |unfinished| write_and_flush_to_disk(unfinished, text.as_bytes()))
}

const SAFETY_COPY_FOLDER_CALLED: &str = "safety copy folder";

fn safety_copy_folder_inside(place: &Path) -> std::io::Result<PathBuf> {
    let folder = safety_copy_folder(place);
    if fs::symlink_metadata(&folder).is_ok() {
        inside(place, &folder, SAFETY_COPY_FOLDER_CALLED).map_err(|e| std::io::Error::other(e.to_string()))?;
    }
    Ok(folder)
}

pub fn safety_copy_written(place: &Path) -> Option<SystemTime> {
    written_at(&safety_copy_folder_inside(place).ok()?.join(SAFETY_COPY_FILE))
}

pub fn project_written(folder: &Path) -> Option<SystemTime> {
    written_at(&folder.join(PROJECT_FILE))
}

fn written_at(file: &Path) -> Option<SystemTime> {
    fs::metadata(file).ok().filter(fs::Metadata::is_file).and_then(|found| found.modified().ok())
}

pub fn open_safety_copy(place: &Path) -> Result<SafetyCopy, StorageError> {
    let folder = safety_copy_folder_inside(place).map_err(not_read)?;
    let bytes = read_whole(&folder, SAFETY_COPY_FILE, &SAFETY_COPY_FILE_LIMIT).map_err(not_read)?;
    safety_copy_from_saved_bytes(bytes, last_written(&folder.join(SAFETY_COPY_FILE)))
}

pub fn forget_safety_copy(place: &Path) -> std::io::Result<()> {
    let Ok(folder) = safety_copy_folder_inside(place) else {
        return Ok(());
    };
    clear_away(&folder.join(SAFETY_COPY_FILE))?;
    match fs::remove_dir(&folder) {
        Err(e) if e.kind() != ErrorKind::NotFound && !is_a_folder_with_more_in_it(&folder) => Err(e),
        _ => Ok(()),
    }
}

fn is_a_folder_with_more_in_it(folder: &Path) -> bool {
    fs::read_dir(folder).is_ok_and(|mut inside| inside.next().is_some())
}

#[derive(Debug, Clone, PartialEq)]
pub struct Backup {
    pub opened: OpenedFile,
    pub chat: SavedChat,
}

#[must_use]
pub struct BackupStarted {
    backups: PathBuf,
    name: String,
}

pub fn start_a_backup(folder: &Path, project: &Project, local: impl FnOnce(SystemTime) -> LocalTime) -> Result<Option<BackupStarted>, StorageError> {
    let saved = folder.join(PROJECT_FILE);
    let text = project_text_to_save(project)?;
    if !saved.is_file() || fs::read(&saved).is_ok_and(|bytes| bytes == text.as_bytes()) {
        return Ok(None);
    }
    let backups = folder.join(BACKUPS_FOLDER);
    let name = backup_name_free(local(last_written(&saved)), |name| backups.join(name).exists());
    copied_as_a_backup(folder, &backups, &name).map_err(|e| StorageError::NotWritten(format!("the backup could not be made: {e}")))?;
    Ok(Some(BackupStarted { backups, name }))
}

impl BackupStarted {
    fn unfinished(&self) -> PathBuf {
        self.backups.join(format!("{}{UNFINISHED_SUFFIX}", self.name))
    }

    pub fn finish(self) -> Result<String, StorageError> {
        fs::rename(self.unfinished(), self.backups.join(&self.name))
            .and_then(|()| flush_folder_to_disk(&self.backups))
            .map_err(|e| StorageError::NotWritten(format!("the backup could not be made: {e}")))?;
        backups_beyond_kept(names_in(&self.backups).iter().map(String::as_str), &self.name)
            .iter()
            .try_for_each(|old| fs::remove_dir_all(self.backups.join(old)))
            .map_err(|e| StorageError::NotWritten(format!("the oldest backup could not be removed: {e}")))?;
        Ok(self.name)
    }

    pub fn give_up(self) {
        let _ = fs::remove_dir_all(self.unfinished());
    }
}

fn copied_as_a_backup(folder: &Path, backups: &Path, name: &str) -> std::io::Result<()> {
    fs::create_dir_all(backups)?;
    inside(folder, backups, "backups folder")?;
    let unfinished = backups.join(format!("{name}{UNFINISHED_SUFFIX}"));
    if is_a_folder(&unfinished) {
        fs::remove_dir_all(&unfinished)?;
    }
    fs::create_dir(&unfinished)?;
    let copied = files_copied_into(folder, &unfinished, &[PROJECT_FILE, CHAT_FILE]);
    if copied.is_err() {
        let _ = fs::remove_dir_all(&unfinished);
    }
    copied
}

pub(crate) fn files_copied_into(from: &Path, unfinished: &Path, files: &[&str]) -> std::io::Result<()> {
    files
        .iter()
        .filter(|file| ordinary_file_inside(from, &from.join(file), BACKED_UP_FILE_CALLED).is_ok())
        .try_for_each(|file| {
            fs::copy(from.join(file), unfinished.join(file))?;
            File::open(unfinished.join(file))?.sync_all()
        })
        .and_then(|()| flush_folder_to_disk(unfinished))
}

const BACKED_UP_FILE_CALLED: &str = "file to back up";

fn names_in(folder: &Path) -> Vec<String> {
    let Ok(inside) = fs::read_dir(folder) else {
        return Vec::new();
    };
    inside
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect()
}

pub fn backups(folder: &Path) -> Vec<String> {
    backups_newest_first(names_in(&folder.join(BACKUPS_FOLDER)).iter().map(String::as_str))
}

pub fn open_backup(folder: &Path, name: &str) -> Result<Backup, StorageError> {
    if BackupName::read(name).is_none() {
        return Err(StorageError::NotRead(format!("“{name}” is not one of the song's backups")));
    }
    kept_copy_opened(&folder.join(BACKUPS_FOLDER).join(name), "that backup is no longer there")
}

pub(crate) fn kept_copy_opened(kept: &Path, missing: &str) -> Result<Backup, StorageError> {
    let opened = open_with_what_was_left_behind(kept).map_err(|e| match e {
        StorageError::NotAProject => StorageError::NotRead(missing.to_string()),
        e => e,
    })?;
    let chat = open_chat(kept, &opened.project.kit_tracks())?;
    Ok(Backup { opened, chat })
}

const KEEPING: Writing = Writing {
    a_folder: "a folder",
    place_words: "SAW's taught-sounds folder",
    retry_words: "try again",
};

pub fn taught_sounds_read_in(folder: &Path) -> Result<TaughtSoundsRead, StorageError> {
    taught_sounds_read_from_bytes(read_if_there(folder, TAUGHT_SOUNDS_FILE, &TAUGHT_SOUNDS_FILE_LIMIT)?)
}

pub fn taught_sounds_file_in(folder: &Path) -> Result<TaughtSounds, StorageError> {
    taught_sounds_read_in(folder).map(|read| read.taught)
}

pub fn write_taught_sounds_file(folder: &Path, taught: &TaughtSounds) -> Result<(), StorageError> {
    let text = taught_sounds_text_to_keep(taught)?;
    write_into_folder(folder, TAUGHT_SOUNDS_FILE, &KEEPING, |unfinished| write_and_flush_to_disk(unfinished, text.as_bytes()))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::audio_file_in;

    #[test]
    fn an_audio_clips_file_is_found_in_the_project_folder_part_by_part() {
        let folder = Path::new("/projects/Song.saw");

        assert_eq!(audio_file_in(folder, "audio/take 2.wav"), folder.join("audio").join("take 2.wav"));
    }
}
