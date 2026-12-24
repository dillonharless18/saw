use serde::{Deserialize, Deserializer, Serialize};
use tauri::menu::MenuItem;
use tauri::{AppHandle, Emitter, Wry};

use crate::menus::VIEW_MENU_TITLE;
use crate::settings::{SettingChange, keep_setting, settings_file, settings_in};

pub(crate) const MENU_ID: &str = "customizeStrip";
const MENU_TEXT: &str = "Customize Strip\u{2026}";
const OPEN_CUSTOMIZE_STRIP: &str = "open-customize-strip";
const STRIP_CHANGED: &str = "strip";
const LONGEST_ICON_NAME: usize = 40;
const MOST_ICONS: usize = 64;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(try_from = "String", into = "String")]
pub(crate) struct IconName(String);

impl TryFrom<String> for IconName {
    type Error = String;

    fn try_from(written: String) -> Result<Self, Self::Error> {
        if written.is_empty() || written.len() > LONGEST_ICON_NAME || !written.chars().all(|each| each.is_ascii_alphanumeric()) {
            return Err(format!("An icon on the strip is named by up to {LONGEST_ICON_NAME} letters and numbers; \"{written}\" is not."));
        }
        Ok(IconName(written))
    }
}

impl From<IconName> for String {
    fn from(name: IconName) -> Self {
        name.0
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub(crate) struct StripPlace {
    pub(crate) id: IconName,
    pub(crate) shown: bool,
}

pub(crate) fn strip_readable<'de, D: Deserializer<'de>>(kept: D) -> Result<Vec<StripPlace>, D::Error> {
    let entries = Vec::<serde_json::Value>::deserialize(serde_json::Value::deserialize(kept)?).unwrap_or_default();
    Ok(entries.into_iter().filter_map(|entry| StripPlace::deserialize(entry).ok()).take(MOST_ICONS).collect())
}

pub(crate) fn strip_to_keep(strip: Vec<StripPlace>) -> Result<Vec<StripPlace>, String> {
    if strip.len() > MOST_ICONS {
        return Err(format!("The strip holds at most {MOST_ICONS} icons; this has {}.", strip.len()));
    }
    Ok(strip)
}

pub(crate) fn customize_strip_item(app: &AppHandle) -> tauri::Result<MenuItem<Wry>> {
    MenuItem::with_id(app, MENU_ID, MENU_TEXT, true, None::<&str>)
}

pub(crate) fn customize_strip_chosen(app: &AppHandle) {
    if let Err(error) = app.emit(OPEN_CUSTOMIZE_STRIP, ()) {
        eprintln!("warning: {VIEW_MENU_TITLE} \u{25b8} {MENU_TEXT} did not reach the window: {error}");
    }
}

#[tauri::command]
pub(crate) fn strip(app: AppHandle) -> Vec<StripPlace> {
    settings_file(&app).map_or_else(Vec::new, |file| settings_in(&file).strip)
}

#[tauri::command]
pub(crate) fn set_strip(app: AppHandle, strip: Vec<StripPlace>) -> Result<(), String> {
    let strip = strip_to_keep(strip)?;
    keep_setting(&app, SettingChange::Strip(strip.clone()))?;
    app.emit(STRIP_CHANGED, strip).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_item_is_view_customize_strip_and_the_page_hears_it_and_each_change_under_the_names_it_listens_for() {
        assert_eq!((VIEW_MENU_TITLE, MENU_TEXT, MENU_ID), ("View", "Customize Strip\u{2026}", "customizeStrip"));
        assert_eq!((OPEN_CUSTOMIZE_STRIP, STRIP_CHANGED), ("open-customize-strip", "strip"));
    }

    #[test]
    fn an_icon_is_named_by_letters_and_numbers_only() {
        assert!(IconName::try_from("teachSounds".to_string()).is_ok());
        assert!(IconName::try_from(String::new()).is_err());
        assert!(IconName::try_from("../x".to_string()).is_err());
        assert!(IconName::try_from("a".repeat(LONGEST_ICON_NAME + 1)).is_err());
    }

    #[test]
    fn a_strip_longer_than_any_saw_draws_is_refused() {
        let place = StripPlace { id: IconName("chat".to_string()), shown: true };
        assert!(strip_to_keep(vec![place.clone(); MOST_ICONS]).is_ok());
        assert!(strip_to_keep(vec![place; MOST_ICONS + 1]).is_err());
    }
}
