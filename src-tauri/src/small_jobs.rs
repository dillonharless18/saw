use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::settings::{SettingChange, keep_setting, settings_file, settings_in};

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(transparent)]
pub(crate) struct SmallJobsCheaper(pub(crate) bool);

impl Default for SmallJobsCheaper {
    fn default() -> Self {
        SmallJobsCheaper(true)
    }
}

#[tauri::command]
pub(crate) fn small_jobs_cheaper(app: AppHandle) -> bool {
    settings_file(&app).map_or_else(SmallJobsCheaper::default, |file| settings_in(&file).small_jobs_cheaper).0
}

#[tauri::command]
pub(crate) fn set_small_jobs_cheaper(app: AppHandle, on: bool) -> Result<(), String> {
    keep_setting(&app, SettingChange::SmallJobsCheaper(SmallJobsCheaper(on)))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;
    use crate::settings::{change_settings_in, settings_file_in, settings_from};

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("saw-small-jobs-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn the_page_reads_the_switch_as_a_plain_yes_or_no() {
        assert_eq!(serde_json::to_value(SmallJobsCheaper(false)).unwrap(), serde_json::json!(false));
    }

    #[test]
    fn with_none_kept_small_jobs_use_the_cheaper_model() {
        assert_eq!(SmallJobsCheaper::default(), SmallJobsCheaper(true));
        assert_eq!(settings_in(&settings_file_in(&scratch("missing"))).small_jobs_cheaper, SmallJobsCheaper(true));
        assert_eq!(settings_from(r#"{"undoClaudesMixChanges": true}"#).small_jobs_cheaper, SmallJobsCheaper(true));
    }

    #[test]
    fn the_switch_is_kept_between_launches_and_leaves_the_other_settings_alone() {
        let file = settings_file_in(&scratch("kept").join("not yet made"));
        change_settings_in(&file, SettingChange::UndoClaudesMixChanges(true)).unwrap();

        change_settings_in(&file, SettingChange::SmallJobsCheaper(SmallJobsCheaper(false))).unwrap();

        let kept = settings_in(&file);
        assert_eq!(kept.small_jobs_cheaper, SmallJobsCheaper(false));
        assert!(kept.undo_claudes_mix_changes);
    }

    #[test]
    fn a_switch_that_cannot_be_read_is_on_and_keeps_the_other_settings() {
        for unreadable in [r#"{"undoClaudesMixChanges": true, "smallJobsCheaper": "no"}"#, r#"{"undoClaudesMixChanges": true, "smallJobsCheaper": 0}"#] {
            let read = settings_from(unreadable);
            assert_eq!(read.small_jobs_cheaper, SmallJobsCheaper(true), "{unreadable}");
            assert!(read.undo_claudes_mix_changes, "the other settings are kept");
        }
    }
}
