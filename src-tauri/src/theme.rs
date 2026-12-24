use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use crate::settings::{SettingChange, keep_setting, settings_file, settings_in};

const THEME_CHANGED: &str = "theme";
const COLOUR_THEME_CHANGED: &str = "colour-theme";
const SAWS_OWN_COLOURS: &str = "SAW";
const LONGEST_COLOUR_THEME_NAME: usize = 80;

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(try_from = "String", into = "String")]
pub(crate) struct ColourThemeName(String);

impl Default for ColourThemeName {
    fn default() -> Self {
        ColourThemeName(SAWS_OWN_COLOURS.to_string())
    }
}

impl TryFrom<String> for ColourThemeName {
    type Error = String;

    fn try_from(written: String) -> Result<Self, Self::Error> {
        let name = written.trim();
        let length = name.chars().count();
        if length == 0 {
            return Err("A colour theme needs a name; this one is empty.".to_string());
        }
        if length > LONGEST_COLOUR_THEME_NAME {
            return Err(format!("A colour theme's name is at most {LONGEST_COLOUR_THEME_NAME} characters; this one has {length}."));
        }
        if name.chars().any(char::is_control) {
            return Err("A colour theme's name is one line of plain text; this one has a line break or another character that cannot be shown.".to_string());
        }
        Ok(ColourThemeName(name.to_string()))
    }
}

impl From<ColourThemeName> for String {
    fn from(name: ColourThemeName) -> Self {
        name.0
    }
}

fn window_look(theme: Theme) -> Option<tauri::Theme> {
    match theme {
        Theme::System => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    }
}

fn kept_on_disk(app: &AppHandle) -> Theme {
    settings_file(app).map_or_else(Theme::default, |file| settings_in(&file).theme)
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

fn colour_theme_kept_on_disk(app: &AppHandle) -> ColourThemeName {
    settings_file(app).map_or_else(ColourThemeName::default, |file| settings_in(&file).colour_theme)
}

#[tauri::command]
pub(crate) fn colour_theme(app: AppHandle) -> ColourThemeName {
    colour_theme_kept_on_disk(&app)
}

#[tauri::command]
pub(crate) fn set_colour_theme(app: AppHandle, colour_theme: ColourThemeName) -> Result<(), String> {
    keep_setting(&app, SettingChange::ColourTheme(colour_theme.clone()))?;
    app.emit(COLOUR_THEME_CHANGED, colour_theme).map_err(|error| error.to_string())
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

    fn named(written: &str) -> Result<ColourThemeName, String> {
        ColourThemeName::try_from(written.to_string())
    }

    #[test]
    fn the_page_hears_of_a_colour_theme_change_under_the_name_it_listens_for() {
        assert_eq!(COLOUR_THEME_CHANGED, "colour-theme");
    }

    #[test]
    fn a_new_install_is_on_saws_own_colours() {
        assert_eq!(ColourThemeName::default(), named("SAW").unwrap());
    }

    #[test]
    fn the_page_reads_and_writes_a_colour_theme_as_its_name_alone() {
        assert_eq!(serde_json::to_value(named("Sunset").unwrap()).unwrap(), serde_json::json!("Sunset"));
        assert_eq!(serde_json::from_value::<ColourThemeName>(serde_json::json!("Sunset")).unwrap(), named("Sunset").unwrap());
        assert!(serde_json::from_value::<ColourThemeName>(serde_json::json!(7)).is_err());
    }

    #[test]
    fn a_colour_theme_is_kept_by_its_name_without_the_spaces_round_it() {
        assert_eq!(named("  Late Night \n").unwrap(), named("Late Night").unwrap());
        assert_eq!(named("saw-theme:1:345:60:-20:55:100:330:n").map(String::from).unwrap(), "saw-theme:1:345:60:-20:55:100:330:n");
    }

    #[test]
    fn a_name_that_is_empty_or_too_long_or_not_one_line_of_text_is_refused_in_words() {
        assert_eq!(named("   ").unwrap_err(), "A colour theme needs a name; this one is empty.");
        assert!(named(&"n".repeat(LONGEST_COLOUR_THEME_NAME)).is_ok());
        assert_eq!(named(&"n".repeat(LONGEST_COLOUR_THEME_NAME + 1)).unwrap_err(), "A colour theme's name is at most 80 characters; this one has 81.");
        assert_eq!(
            named("Sun\nset").unwrap_err(),
            "A colour theme's name is one line of plain text; this one has a line break or another character that cannot be shown."
        );
    }
}
