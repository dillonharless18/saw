use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use crate::settings::{SettingChange, keep_setting, settings_file, settings_in};

const THEME_CHANGED: &str = "theme";

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

pub(crate) fn window_look(theme: Theme) -> Option<tauri::Theme> {
    match theme {
        Theme::System => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    }
}

fn kept_on_disk(app: &AppHandle) -> Theme {
    settings_file(app).map_or(Theme::System, |file| settings_in(&file).theme)
}

pub(crate) fn start_as_kept(app: &AppHandle) {
    app.set_theme(window_look(kept_on_disk(app)));
}

#[tauri::command]
pub(crate) fn theme(app: AppHandle) -> Theme {
    kept_on_disk(&app)
}

#[tauri::command]
pub(crate) fn set_theme(app: AppHandle, theme: Theme) -> Result<(), String> {
    keep_setting(&app, SettingChange::Theme(theme))?;
    app.set_theme(window_look(theme));
    app.emit(THEME_CHANGED, theme).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_hears_of_a_change_under_the_name_it_listens_for() {
        assert_eq!(THEME_CHANGED, "theme");
    }

    #[test]
    fn the_page_reads_each_theme_by_the_name_it_knows() {
        let names = [Theme::System, Theme::Light, Theme::Dark].map(|theme| serde_json::to_value(theme).unwrap());

        assert_eq!(names, [serde_json::json!("system"), serde_json::json!("light"), serde_json::json!("dark")]);
    }

    #[test]
    fn the_window_follows_macos_with_system_and_is_held_light_or_dark_otherwise() {
        assert_eq!(window_look(Theme::System), None);
        assert_eq!(window_look(Theme::Light), Some(tauri::Theme::Light));
        assert_eq!(window_look(Theme::Dark), Some(tauri::Theme::Dark));
    }
}
