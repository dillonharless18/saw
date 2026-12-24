use std::path::Path;

use tauri::{AppHandle, Emitter};

use crate::settings::{AppSettings, SettingChange, keep_setting, settings_file, settings_in};

const ASKING_CHANGED: &str = "asking-before-discarding";

fn asking_in(file: &Path) -> bool {
    settings_in(file).ask_before_discarding_a_proposal
}

fn asking_on_disk(app: &AppHandle) -> bool {
    settings_file(app).map_or(AppSettings::default().ask_before_discarding_a_proposal, |file| asking_in(&file))
}

#[tauri::command]
pub(crate) fn asking_before_discarding(app: AppHandle) -> bool {
    asking_on_disk(&app)
}

#[tauri::command]
pub(crate) fn set_asking_before_discarding(app: AppHandle, asking: bool) -> Result<(), String> {
    keep_setting(&app, SettingChange::AskBeforeDiscardingAProposal(asking))?;
    app.emit(ASKING_CHANGED, asking).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;
    use crate::settings::{change_settings_in, settings_file_in, settings_from};

    fn asking_from(text: &str) -> bool {
        settings_from(text).ask_before_discarding_a_proposal
    }

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("saw-asking-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn asking_reads_as_written_and_as_on_from_anything_else() {
        assert!(!asking_from(r#"{"askBeforeDiscardingAProposal": false}"#));
        assert!(asking_from(r#"{"askBeforeDiscardingAProposal": true}"#));
        assert!(asking_from("{}"), "a file without the setting");
        assert!(asking_from(r#"{"askBeforeDiscardingAProposal": "no"}"#), "a setting of the wrong kind");
        assert!(asking_from("not json"));
        assert!(asking_from(""));
    }

    #[test]
    fn asking_is_on_when_there_is_no_settings_file() {
        assert!(asking_in(&settings_file_in(&scratch("missing"))));
    }

    #[test]
    fn asking_is_on_when_the_settings_file_cannot_be_read() {
        let config = scratch("unreadable");
        let file = settings_file_in(&config);
        fs::create_dir_all(&file).unwrap();
        assert!(asking_in(&file), "a folder where the file should be");

        let config = scratch("not-text");
        let file = settings_file_in(&config);
        fs::create_dir_all(&config).unwrap();
        fs::write(&file, [0xff, 0xfe, 0x00]).unwrap();
        assert!(asking_in(&file), "bytes that are not text");
    }

    #[test]
    fn asking_reads_back_what_was_written_making_the_folder_if_need_be() {
        let file = settings_file_in(&scratch("written").join("not yet made"));

        change_settings_in(&file, SettingChange::AskBeforeDiscardingAProposal(false)).unwrap();
        assert!(!asking_in(&file));
        assert_eq!(fs::read_to_string(&file).unwrap(), r#"{"askBeforeDiscardingAProposal":false,"letAiAppsConnect":false,"allowedAiApps":[],"undoClaudesMixChanges":false,"rememberMyPreferences":false,"click":{"volume":100,"semitones":0,"lengthMs":30},"theme":"system","colourTheme":"SAW","yourColourThemes":[],"toolbarHidden":[],"trackHeads":{"pan":true,"notesBehind":true},"othersShown":true,"clipsShown":false,"soundMenus":false,"paneWidths":{"trackList":280,"chat":340},"songMapHeight":132,"layouts":[],"arrangement":"write","brain":{"provider":"anthropic","model":"claude-opus-5-6","effort":"medium"},"chatOnReopen":"summary","smallJobsCheaper":true}"#);

        change_settings_in(&file, SettingChange::AskBeforeDiscardingAProposal(true)).unwrap();
        assert!(asking_in(&file));
    }

    #[test]
    fn the_page_hears_of_a_change_under_the_name_it_listens_for() {
        assert_eq!(ASKING_CHANGED, "asking-before-discarding");
    }
}
