use std::path::PathBuf;
use std::time::SystemTime;

use saw_core::storage::{LocalTime, StorageError, VersionRead, backup_label, project_text_to_save};
use saw_disk::{self as disk, KeptVersion, VersionToKeep};
use serde::Serialize;

use crate::backups::local_time_of;
use crate::{AppState, files, safety_copy, session_taken_now};

const NOT_SAVED_YET: &str = "Save the song first: its versions are kept in its folder.";

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum VersionState {
    Named,
    Damaged,
    Newer,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct KeptVersionView {
    id: String,
    name: Option<String>,
    kept: String,
    state: VersionState,
}

pub(crate) fn view_of(KeptVersion { id, read }: KeptVersion) -> KeptVersionView {
    let kept = backup_label(&id).unwrap_or_else(|| id.clone());
    let (name, state) = match read {
        VersionRead::Named(name) => (Some(name), VersionState::Named),
        VersionRead::Damaged => (None, VersionState::Damaged),
        VersionRead::MadeByANewerSaw => (None, VersionState::Newer),
    };
    KeptVersionView { id, name, kept, state }
}

fn song_folder(state: &AppState) -> Result<PathBuf, String> {
    files::known_folder(state)?.ok_or_else(|| NOT_SAVED_YET.to_string())
}

fn listed_in(state: &AppState) -> Result<Vec<KeptVersionView>, String> {
    Ok(match files::known_folder(state)? {
        Some(folder) => disk::kept_versions(&folder).into_iter().map(view_of).collect(),
        None => Vec::new(),
    })
}

pub(crate) fn kept_in(state: &AppState, name: &str, at: LocalTime) -> Result<Vec<KeptVersionView>, String> {
    crate::plugin_tracks::settled_in(state)?;
    let folder = song_folder(state)?;
    let (project_text, set_aside) = {
        let session = session_taken_now(&state.session)?;
        (project_text_to_save(session.project()).map_err(|e| e.to_string())?, session.set_aside_to_save(SystemTime::now()))
    };
    let chat_text = safety_copy::conversation_text_now(state, &set_aside)?;
    disk::keep_version(&folder, VersionToKeep { name, project_text: &project_text, chat_text: &chat_text }, at).map_err(|e| refused_words(&e))?;
    listed_in(state)
}

pub(crate) fn refused_words(error: &StorageError) -> String {
    match error {
        StorageError::NotWritten(why) | StorageError::NotRead(why) => why.clone(),
        error => error.to_string(),
    }
}

#[tauri::command]
pub(crate) fn kept_versions(state: tauri::State<'_, AppState>) -> Result<Vec<KeptVersionView>, String> {
    listed_in(&state)
}

#[tauri::command(async)]
pub(crate) fn keep_version(state: tauri::State<'_, AppState>, name: String) -> Result<Vec<KeptVersionView>, String> {
    kept_in(&state, &name, local_time_of(SystemTime::now()))
}

#[tauri::command(async)]
pub(crate) fn rename_kept_version(state: tauri::State<'_, AppState>, id: String, name: String) -> Result<Vec<KeptVersionView>, String> {
    disk::rename_version(&song_folder(&state)?, &id, &name).map_err(|e| refused_words(&e))?;
    listed_in(&state)
}

#[tauri::command(async)]
pub(crate) fn delete_kept_version(state: tauri::State<'_, AppState>, id: String) -> Result<Vec<KeptVersionView>, String> {
    disk::delete_version(&song_folder(&state)?, &id).map_err(|e| format!("Could not delete the version: {}", refused_words(&e)))?;
    listed_in(&state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_reaches_the_page_in_its_own_words() {
        assert_eq!(refused_words(&StorageError::NotRead("that version is no longer kept".to_string())), "that version is no longer kept");
        assert_eq!(refused_words(&StorageError::NotWritten("A version called \u{201c}x\u{201d} is already kept.".to_string())), "A version called \u{201c}x\u{201d} is already kept.");
        assert!(refused_words(&StorageError::NotAProject).contains("not a SAW project"));
    }

    #[test]
    fn the_page_sees_each_version_by_its_name_and_when_it_was_kept_or_why_it_cannot_be_read() {
        let named = KeptVersion { id: "2026-12-17 14.03.22".to_string(), read: VersionRead::Named("before the chorus".to_string()) };
        let damaged = KeptVersion { id: "2026-12-17 09.00.05 2".to_string(), read: VersionRead::Damaged };
        let newer = KeptVersion { id: "2026-12-18 09.00.05".to_string(), read: VersionRead::MadeByANewerSaw };

        assert_eq!(
            [named, damaged, newer].map(view_of),
            [
                KeptVersionView { id: "2026-12-17 14.03.22".to_string(), name: Some("before the chorus".to_string()), kept: "Dec 17, 2026 at 2:03:22 PM".to_string(), state: VersionState::Named },
                KeptVersionView { id: "2026-12-17 09.00.05 2".to_string(), name: None, kept: "Dec 17, 2026 at 9:00:05 AM (2)".to_string(), state: VersionState::Damaged },
                KeptVersionView { id: "2026-12-18 09.00.05".to_string(), name: None, kept: "Dec 18, 2026 at 9:00:05 AM".to_string(), state: VersionState::Newer },
            ]
        );
        assert_eq!(serde_json::to_value(VersionState::Newer).unwrap(), "newer");
    }
}
