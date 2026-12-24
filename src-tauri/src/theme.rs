use serde::{Deserialize, Deserializer, Serialize};
use tauri::{AppHandle, Emitter};

use crate::settings::{SettingChange, keep_setting, settings_file, settings_in};

const THEME_CHANGED: &str = "theme";
const COLOUR_THEME_CHANGED: &str = "colour-theme";
const SAWS_OWN_COLOURS: &str = "SAW";
const LONGEST_COLOUR_THEME_NAME: usize = 80;
const YOUR_COLOUR_THEMES_CHANGED: &str = "your-colour-themes";
const COLOUR_THEME_LINE_STARTS: &str = "saw-theme:";
const LONGEST_COLOUR_THEME_LINE: usize = 64;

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

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(try_from = "String", into = "String")]
pub(crate) struct ColourThemeLine(String);

impl TryFrom<String> for ColourThemeLine {
    type Error = String;

    fn try_from(written: String) -> Result<Self, Self::Error> {
        let line = written.trim();
        if !line.starts_with(COLOUR_THEME_LINE_STARTS) {
            return Err(format!("A colour theme's line starts with \"{COLOUR_THEME_LINE_STARTS}\"; this is not one."));
        }
        if line.len() > LONGEST_COLOUR_THEME_LINE || !line.chars().all(|each| each.is_ascii_graphic()) {
            return Err(format!("A colour theme's line is at most {LONGEST_COLOUR_THEME_LINE} letters, numbers and colons; this one is not."));
        }
        Ok(ColourThemeLine(line.to_string()))
    }
}

impl From<ColourThemeLine> for String {
    fn from(line: ColourThemeLine) -> Self {
        line.0
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub(crate) struct YourColourTheme {
    pub(crate) name: ColourThemeName,
    pub(crate) line: ColourThemeLine,
}

fn name_key(theme: &YourColourTheme) -> String {
    theme.name.0.to_lowercase()
}

fn name_used_twice(themes: &[YourColourTheme]) -> Option<&ColourThemeName> {
    themes.iter().enumerate().find(|(at, theme)| themes[..*at].iter().any(|earlier| name_key(earlier) == name_key(theme))).map(|(_, theme)| &theme.name)
}

fn first_of_each_name(themes: Vec<YourColourTheme>) -> Vec<YourColourTheme> {
    themes.into_iter().fold(Vec::new(), |mut kept, theme| {
        if !kept.iter().any(|earlier| name_key(earlier) == name_key(&theme)) {
            kept.push(theme);
        }
        kept
    })
}

pub(crate) fn your_colour_themes_readable<'de, D: Deserializer<'de>>(kept: D) -> Result<Vec<YourColourTheme>, D::Error> {
    let entries = Vec::<serde_json::Value>::deserialize(serde_json::Value::deserialize(kept)?).unwrap_or_default();
    Ok(first_of_each_name(entries.into_iter().filter_map(|entry| YourColourTheme::deserialize(entry).ok()).collect()))
}

pub(crate) fn themes_to_keep(themes: Vec<YourColourTheme>) -> Result<Vec<YourColourTheme>, String> {
    match name_used_twice(&themes) {
        Some(name) => Err(format!("You have two colour themes called {}; each needs a name of its own.", name.0)),
        None => Ok(themes),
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

fn your_colour_themes_kept_on_disk(app: &AppHandle) -> Vec<YourColourTheme> {
    settings_file(app).map_or_else(Vec::new, |file| settings_in(&file).your_colour_themes)
}

#[tauri::command]
pub(crate) fn your_colour_themes(app: AppHandle) -> Vec<YourColourTheme> {
    your_colour_themes_kept_on_disk(&app)
}

#[tauri::command]
pub(crate) fn keep_your_colour_themes(app: AppHandle, themes: Vec<YourColourTheme>, colour_theme: ColourThemeName) -> Result<(), String> {
    let themes = themes_to_keep(themes)?;
    keep_setting(&app, SettingChange::YourColourThemes(themes.clone(), colour_theme.clone()))?;
    app.emit(YOUR_COLOUR_THEMES_CHANGED, themes).map_err(|error| error.to_string())?;
    app.emit(COLOUR_THEME_CHANGED, colour_theme).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_hears_of_a_change_under_the_name_it_listens_for() {
        assert_eq!(THEME_CHANGED, "theme");
        assert_eq!(COLOUR_THEME_CHANGED, "colour-theme");
        assert_eq!(YOUR_COLOUR_THEMES_CHANGED, "your-colour-themes");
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
        assert_eq!(String::from(named("  Late Night \n").unwrap()), "Late Night");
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

    fn line(written: &str) -> Result<ColourThemeLine, String> {
        ColourThemeLine::try_from(written.to_string())
    }

    fn yours(name: &str, written: &str) -> YourColourTheme {
        YourColourTheme { name: named(name).unwrap(), line: line(written).unwrap() }
    }

    const SUNSET: &str = "saw-theme:1:345:60:-20:55:100:330:n";

    #[test]
    fn a_colour_themes_line_is_kept_as_written_and_one_that_is_not_a_line_is_refused_in_words() {
        assert_eq!(String::from(line(&format!(" {SUNSET}\n")).unwrap()), SUNSET);
        assert_eq!(line("sunset").unwrap_err(), "A colour theme's line starts with \"saw-theme:\"; this is not one.");
        assert_eq!(line("saw-theme:1:2 3").unwrap_err(), "A colour theme's line is at most 64 letters, numbers and colons; this one is not.");
        assert!(line(&format!("saw-theme:{}", "9".repeat(LONGEST_COLOUR_THEME_LINE))).is_err());
    }

    #[test]
    fn your_colour_themes_are_written_as_a_name_and_a_line() {
        assert_eq!(serde_json::to_value(yours("Dusk", SUNSET)).unwrap(), serde_json::json!({ "name": "Dusk", "line": SUNSET }));
    }

    #[test]
    fn your_colour_themes_are_read_one_by_one_passing_over_any_that_cannot_be_read_or_whose_name_is_taken() {
        let read: Vec<YourColourTheme> = your_colour_themes_readable(serde_json::json!([
            { "name": "Dusk", "line": SUNSET },
            { "name": "", "line": SUNSET },
            { "name": "Broken", "line": "not a line" },
            { "name": "DUSK", "line": SUNSET },
            7,
            { "name": "Moss", "line": SUNSET },
        ]))
        .unwrap();
        assert_eq!(read, [yours("Dusk", SUNSET), yours("Moss", SUNSET)]);
        assert_eq!(your_colour_themes_readable(serde_json::json!("not a list")).unwrap(), []);
    }

    #[test]
    fn two_of_your_colour_themes_with_one_name_are_refused_whatever_its_case() {
        assert_eq!(themes_to_keep(vec![yours("Dusk", SUNSET), yours("Moss", SUNSET)]).unwrap().len(), 2);
        assert_eq!(
            themes_to_keep(vec![yours("Dusk", SUNSET), yours("dusk", SUNSET)]).unwrap_err(),
            "You have two colour themes called dusk; each needs a name of its own."
        );
    }
}
