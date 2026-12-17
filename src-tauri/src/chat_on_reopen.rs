use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::settings::{SettingChange, keep_setting, settings_file, settings_in};

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ChatOnReopen {
    Whole,
    #[default]
    Summary,
    Nothing,
}

#[tauri::command]
pub(crate) fn chat_on_reopen(app: AppHandle) -> ChatOnReopen {
    settings_file(&app).map_or_else(ChatOnReopen::default, |file| settings_in(&file).chat_on_reopen)
}

#[tauri::command]
pub(crate) fn set_chat_on_reopen(app: AppHandle, choice: ChatOnReopen) -> Result<(), String> {
    keep_setting(&app, SettingChange::ChatOnReopen(choice))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;
    use crate::settings::{change_settings_in, settings_file_in, settings_from};

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("saw-chat-on-reopen-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn the_page_reads_each_choice_by_the_name_it_knows() {
        for (choice, name) in [(ChatOnReopen::Whole, "whole"), (ChatOnReopen::Summary, "summary"), (ChatOnReopen::Nothing, "nothing")] {
            assert_eq!(serde_json::to_value(choice).unwrap(), serde_json::json!(name));
        }
    }

    #[test]
    fn with_none_kept_a_reopened_chat_comes_back_as_a_summary_as_before() {
        assert_eq!(ChatOnReopen::default(), ChatOnReopen::Summary);
        assert_eq!(settings_in(&settings_file_in(&scratch("missing"))).chat_on_reopen, ChatOnReopen::Summary);
        assert_eq!(settings_from(r#"{"undoClaudesMixChanges": true}"#).chat_on_reopen, ChatOnReopen::Summary);
    }

    #[test]
    fn the_choice_is_kept_between_launches_and_leaves_the_other_settings_alone() {
        let file = settings_file_in(&scratch("kept").join("not yet made"));
        change_settings_in(&file, SettingChange::UndoClaudesMixChanges(true)).unwrap();

        change_settings_in(&file, SettingChange::ChatOnReopen(ChatOnReopen::Whole)).unwrap();

        let kept = settings_in(&file);
        assert_eq!(kept.chat_on_reopen, ChatOnReopen::Whole);
        assert!(kept.undo_claudes_mix_changes);
    }

    #[test]
    fn a_choice_that_cannot_be_read_gives_the_summary_and_keeps_the_other_settings() {
        for unreadable in [r#"{"undoClaudesMixChanges": true, "chatOnReopen": "everything"}"#, r#"{"undoClaudesMixChanges": true, "chatOnReopen": 2}"#] {
            let read = settings_from(unreadable);
            assert_eq!(read.chat_on_reopen, ChatOnReopen::Summary, "{unreadable}");
            assert!(read.undo_claudes_mix_changes, "the other settings are kept");
        }
    }
}
