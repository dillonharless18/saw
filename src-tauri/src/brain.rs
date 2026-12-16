use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::settings::{SettingChange, keep_setting, settings_file, settings_in};

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Provider {
    #[default]
    Anthropic,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ClaudeModel {
    #[default]
    #[serde(rename = "claude-opus-5-5")]
    Opus5_5,
    #[serde(rename = "claude-sonnet-5-5")]
    Sonnet5_5,
    #[serde(rename = "claude-haiku-5-5")]
    Haiku5_5,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Effort {
    Low,
    #[default]
    Medium,
    High,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Brain {
    pub(crate) provider: Provider,
    pub(crate) model: ClaudeModel,
    pub(crate) effort: Effort,
}

#[tauri::command]
pub(crate) fn brain(app: AppHandle) -> Brain {
    settings_file(&app).map_or_else(Brain::default, |file| settings_in(&file).brain)
}

#[tauri::command]
pub(crate) fn set_brain(app: AppHandle, brain: Brain) -> Result<(), String> {
    keep_setting(&app, SettingChange::Brain(brain))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;
    use crate::settings::{change_settings_in, settings_file_in, settings_from};

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("saw-brain-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    const SONNET_AT_LOW: Brain = Brain { provider: Provider::Anthropic, model: ClaudeModel::Sonnet5_5, effort: Effort::Low };

    #[test]
    fn the_page_reads_the_brain_by_the_names_it_knows() {
        assert_eq!(
            serde_json::to_value(SONNET_AT_LOW).unwrap(),
            serde_json::json!({"provider": "anthropic", "model": "claude-sonnet-5-5", "effort": "low"})
        );
        assert_eq!(
            serde_json::to_value(Brain { model: ClaudeModel::Haiku5_5, effort: Effort::High, ..Brain::default() }).unwrap(),
            serde_json::json!({"provider": "anthropic", "model": "claude-haiku-5-5", "effort": "high"})
        );
    }

    #[test]
    fn with_none_kept_claude_is_opus_5_5_at_effort_medium_as_before() {
        assert_eq!(Brain::default(), Brain { provider: Provider::Anthropic, model: ClaudeModel::Opus5_5, effort: Effort::Medium });
        assert_eq!(settings_in(&settings_file_in(&scratch("missing"))).brain, Brain::default());
        assert_eq!(settings_from(r#"{"undoClaudesMixChanges": true}"#).brain, Brain::default());
    }

    #[test]
    fn the_brain_chosen_is_kept_between_launches_and_leaves_the_other_settings_alone() {
        let file = settings_file_in(&scratch("kept").join("not yet made"));
        change_settings_in(&file, SettingChange::UndoClaudesMixChanges(true)).unwrap();

        change_settings_in(&file, SettingChange::Brain(SONNET_AT_LOW)).unwrap();

        let kept = settings_in(&file);
        assert_eq!(kept.brain, SONNET_AT_LOW);
        assert!(kept.undo_claudes_mix_changes);
    }

    #[test]
    fn a_brain_that_cannot_be_read_gives_opus_5_5_at_medium_and_keeps_the_other_settings() {
        for unreadable in [
            r#"{"undoClaudesMixChanges": true, "brain": {"provider": "anthropic", "model": "claude-unheard-of", "effort": "low"}}"#,
            r#"{"undoClaudesMixChanges": true, "brain": {"provider": "ollama", "model": "claude-haiku-5-5", "effort": "low"}}"#,
            r#"{"undoClaudesMixChanges": true, "brain": {"model": "claude-haiku-5-5"}}"#,
            r#"{"undoClaudesMixChanges": true, "brain": "haiku"}"#,
        ] {
            let read = settings_from(unreadable);
            assert_eq!(read.brain, Brain::default(), "{unreadable}");
            assert!(read.undo_claudes_mix_changes, "the other settings are kept");
        }
    }
}
