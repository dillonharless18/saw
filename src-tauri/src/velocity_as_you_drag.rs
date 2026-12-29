use std::path::Path;

use tauri::{AppHandle, Emitter};

use crate::settings::{AppSettings, SettingChange, keep_setting, settings_file, settings_in};

const VELOCITY_AS_YOU_DRAG_CHANGED: &str = "velocity-as-you-drag";

fn shown_in(file: &Path) -> bool {
    settings_in(file).show_velocity_as_you_drag
}

fn shown_on_disk(app: &AppHandle) -> bool {
    settings_file(app).map_or(AppSettings::default().show_velocity_as_you_drag, |file| shown_in(&file))
}

#[tauri::command]
pub(crate) fn velocity_as_you_drag(app: AppHandle) -> bool {
    shown_on_disk(&app)
}

#[tauri::command]
pub(crate) fn set_velocity_as_you_drag(app: AppHandle, on: bool) -> Result<(), String> {
    keep_setting(&app, SettingChange::ShowVelocityAsYouDrag(on))?;
    app.emit(VELOCITY_AS_YOU_DRAG_CHANGED, on).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::settings::{change_settings_in, settings_file_in, settings_from};

    fn shown_from(text: &str) -> bool {
        settings_from(text).show_velocity_as_you_drag
    }

    fn scratch(name: &str) -> PathBuf {
        saw_test_folders::scratch(&format!("velocity-as-you-drag-{name}"))
    }

    #[test]
    fn velocity_as_you_drag_reads_as_written_and_as_on_from_anything_else() {
        assert!(!shown_from(r#"{"showVelocityAsYouDrag": false}"#));
        assert!(shown_from(r#"{"showVelocityAsYouDrag": true}"#));
        assert!(shown_from("{}"), "a file without the setting");
        assert!(shown_from(r#"{"showVelocityAsYouDrag": "no"}"#), "a setting of the wrong kind");
        assert!(shown_from("not json"));
    }

    #[test]
    fn velocity_as_you_drag_is_on_when_there_is_no_settings_file() {
        assert!(shown_in(&settings_file_in(&scratch("missing"))));
    }

    #[test]
    fn velocity_as_you_drag_reads_back_what_was_written_and_keeps_the_other_settings() {
        let file = settings_file_in(&scratch("written").join("not yet made"));
        change_settings_in(&file, SettingChange::AskBeforeDiscardingAProposal(false)).unwrap();

        change_settings_in(&file, SettingChange::ShowVelocityAsYouDrag(false)).unwrap();
        assert!(!shown_in(&file));
        assert!(!settings_in(&file).ask_before_discarding_a_proposal, "the other settings are kept");

        change_settings_in(&file, SettingChange::ShowVelocityAsYouDrag(true)).unwrap();
        assert!(shown_in(&file));
    }

    #[test]
    fn the_page_hears_of_a_change_under_the_name_it_listens_for() {
        assert_eq!(VELOCITY_AS_YOU_DRAG_CHANGED, "velocity-as-you-drag");
    }
}
