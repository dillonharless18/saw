use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::files;
use crate::settings::{SettingChange, keep_setting, settings_file, settings_in};

const PREFERENCES_FILE: &str = "preferences.json";
const FORMAT: &str = "saw-preferences";
const VERSION: u32 = 1;
const MOST_BYTES: u64 = 256 * 1024;
const MOST_CHARACTERS: usize = 200;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub(crate) struct Preference {
    pub(crate) text: String,
    pub(crate) added: String,
}

#[derive(Deserialize)]
struct Header {
    format: String,
    version: u32,
}

#[derive(Serialize, Deserialize)]
struct PreferencesFile {
    format: String,
    version: u32,
    preferences: Vec<Preference>,
}

#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(tag = "action", rename_all = "camelCase")]
pub(crate) enum PreferenceChange {
    Add { text: String, added: String },
    Edit { at: usize, text: String },
    Delete { at: usize },
    DeleteAll,
}

pub(crate) fn preferences_file_in(config: &Path) -> PathBuf {
    config.join(PREFERENCES_FILE)
}

fn unreadable(file: &Path, why: &str) -> String {
    format!("SAW cannot read the preferences Claude remembers, in {}: {why}. The file is left as it is.", file.display())
}

pub(crate) fn preferences_from(text: &str) -> Result<Vec<Preference>, String> {
    const NOT_OURS: &str = "it is not a preferences file SAW can read";
    let header: Header = serde_json::from_str(text).map_err(|_| NOT_OURS.to_string())?;
    if header.format != FORMAT {
        return Err(NOT_OURS.to_string());
    }
    if header.version > VERSION {
        return Err("a newer SAW wrote it".to_string());
    }
    serde_json::from_str::<PreferencesFile>(text).map(|read| read.preferences).map_err(|_| NOT_OURS.to_string())
}

pub(crate) fn preferences_text(preferences: &[Preference]) -> String {
    serde_json::to_string_pretty(&PreferencesFile { format: FORMAT.to_string(), version: VERSION, preferences: preferences.to_vec() })
        .expect("preferences always turn into JSON")
}

fn kept_words(text: &str) -> Result<String, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        Err("A preference needs some words.".to_string())
    } else if trimmed.chars().count() > MOST_CHARACTERS {
        Err(format!("A preference is {MOST_CHARACTERS} characters at most."))
    } else {
        Ok(trimmed.to_string())
    }
}

fn place_in(preferences: &[Preference], at: usize) -> Result<usize, String> {
    if at < preferences.len() { Ok(at) } else { Err("That preference is no longer in the list.".to_string()) }
}

pub(crate) fn changed(preferences: Vec<Preference>, change: PreferenceChange) -> Result<Vec<Preference>, String> {
    match change {
        PreferenceChange::Add { text, added } => {
            let text = kept_words(&text)?;
            Ok(preferences.into_iter().chain([Preference { text, added }]).collect())
        }
        PreferenceChange::Edit { at, text } => {
            let at = place_in(&preferences, at)?;
            let text = kept_words(&text)?;
            Ok(preferences.into_iter().enumerate().map(|(place, each)| if place == at { Preference { text: text.clone(), ..each } } else { each }).collect())
        }
        PreferenceChange::Delete { at } => {
            let at = place_in(&preferences, at)?;
            Ok(preferences.into_iter().enumerate().filter(|(place, _)| *place != at).map(|(_, each)| each).collect())
        }
        PreferenceChange::DeleteAll => Ok(Vec::new()),
    }
}

fn text_in(file: &Path) -> std::io::Result<String> {
    if fs::metadata(file)?.len() > MOST_BYTES {
        return Err(std::io::Error::new(ErrorKind::InvalidData, "it is larger than a preferences file can be"));
    }
    fs::read_to_string(file)
}

pub(crate) fn preferences_in(file: &Path) -> Result<Vec<Preference>, String> {
    match text_in(file) {
        Ok(text) => preferences_from(&text).map_err(|why| unreadable(file, &why)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(unreadable(file, &error.to_string())),
    }
}

fn written(file: &Path, preferences: &[Preference]) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let beside = file.with_extension("json.new");
    let text = preferences_text(preferences);
    let _ = fs::remove_file(&beside);
    let mut written = File::create_new(&beside)?;
    written.write_all(text.as_bytes())?;
    written.sync_all()?;
    if fs::read_to_string(&beside)? != text {
        let _ = fs::remove_file(&beside);
        return Err(std::io::Error::other("it did not read back as written"));
    }
    fs::rename(&beside, file)
}

pub(crate) fn change_preferences_in(file: &Path, change: PreferenceChange) -> Result<Vec<Preference>, String> {
    let now = changed(preferences_in(file)?, change)?;
    written(file, &now).map_err(|error| format!("SAW could not keep the preferences Claude remembers: {error}"))?;
    Ok(now)
}

const NO_FOLDER: &str = "SAW cannot find its own folder, where it keeps the preferences Claude remembers. Check that SAW was opened from your own Mac account, then try again.";

fn preferences_file(app: &AppHandle) -> Result<PathBuf, String> {
    files::config_folder(app).map(|config| preferences_file_in(&config)).ok_or_else(|| NO_FOLDER.to_string())
}

#[tauri::command]
pub(crate) fn preferences(app: AppHandle) -> Result<Vec<Preference>, String> {
    preferences_in(&preferences_file(&app)?)
}

#[tauri::command]
pub(crate) fn change_preferences(app: AppHandle, change: PreferenceChange) -> Result<Vec<Preference>, String> {
    change_preferences_in(&preferences_file(&app)?, change)
}

#[tauri::command]
pub(crate) fn remembering_preferences(app: AppHandle) -> bool {
    settings_file(&app).is_some_and(|file| settings_in(&file).remember_my_preferences)
}

#[tauri::command]
pub(crate) fn set_remembering_preferences(app: AppHandle, on: bool) -> Result<(), String> {
    keep_setting(&app, SettingChange::RememberMyPreferences(on))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("saw-preferences-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    fn fact(text: &str, added: &str) -> Preference {
        Preference { text: text.to_string(), added: added.to_string() }
    }

    fn add(text: &str, added: &str) -> PreferenceChange {
        PreferenceChange::Add { text: text.to_string(), added: added.to_string() }
    }

    #[test]
    fn the_file_is_preferences_json_in_saws_own_folder() {
        assert_eq!(preferences_file_in(Path::new("/config")), PathBuf::from("/config/preferences.json"));
    }

    #[test]
    fn a_missing_file_is_an_empty_list() {
        assert_eq!(preferences_in(&preferences_file_in(&scratch("missing"))), Ok(Vec::new()));
    }

    #[test]
    fn the_facts_are_saved_and_load_back_with_their_dates() {
        let file = preferences_file_in(&scratch("saved").join("not yet made"));

        change_preferences_in(&file, add("Likes swung drums", "2026-12-15")).unwrap();
        let now = change_preferences_in(&file, add("  Writes in D minor  ", "2026-12-16")).unwrap();

        let kept = vec![fact("Likes swung drums", "2026-12-15"), fact("Writes in D minor", "2026-12-16")];
        assert_eq!(now, kept);
        assert_eq!(preferences_in(&file), Ok(kept));
    }

    #[test]
    fn an_unreadable_file_is_refused_in_words_and_left_untouched() {
        let file = preferences_file_in(&scratch("unreadable"));
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        for text in ["not json", r#"{"format":"saw-settings","version":1,"preferences":[]}"#, r#"{"format":"saw-preferences","version":2,"preferences":[]}"#] {
            fs::write(&file, text).unwrap();

            let read = preferences_in(&file).unwrap_err();
            let refused = change_preferences_in(&file, PreferenceChange::DeleteAll).unwrap_err();

            assert!(read.starts_with("SAW cannot read the preferences Claude remembers"), "{read}");
            assert!(read.contains("left as it is"), "{read}");
            assert_eq!(refused, read);
            assert_eq!(fs::read_to_string(&file).unwrap(), text);
        }
    }

    #[test]
    fn a_newer_saws_file_says_so_whatever_its_shape() {
        assert!(preferences_from(r#"{"format":"saw-preferences","version":2,"preferences":[]}"#).unwrap_err().contains("newer SAW"));
        assert!(preferences_from(r#"{"format":"saw-preferences","version":2,"facts":{}}"#).unwrap_err().contains("newer SAW"));
    }

    #[test]
    fn a_file_larger_than_a_preferences_file_can_be_is_refused_and_left_untouched() {
        let file = preferences_file_in(&scratch("large"));
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let text = " ".repeat(MOST_BYTES as usize + 1);
        fs::write(&file, &text).unwrap();

        assert!(preferences_in(&file).unwrap_err().contains("larger than a preferences file can be"));
        assert!(change_preferences_in(&file, PreferenceChange::DeleteAll).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), text);
    }

    #[test]
    fn a_fact_longer_than_a_preference_can_be_is_refused() {
        assert!(changed(Vec::new(), add(&"x".repeat(MOST_CHARACTERS + 1), "2026-12-15")).is_err());
        assert_eq!(changed(Vec::new(), add(&"x".repeat(MOST_CHARACTERS), "2026-12-15")).map(|list| list.len()), Ok(1));
    }

    #[test]
    fn a_fact_is_edited_or_deleted_by_its_place_and_delete_all_empties_the_list() {
        let list = vec![fact("a", "2026-12-01"), fact("b", "2026-12-02"), fact("c", "2026-12-03")];

        assert_eq!(changed(list.clone(), PreferenceChange::Edit { at: 1, text: " B ".to_string() }), Ok(vec![fact("a", "2026-12-01"), fact("B", "2026-12-02"), fact("c", "2026-12-03")]));
        assert_eq!(changed(list.clone(), PreferenceChange::Delete { at: 0 }), Ok(vec![fact("b", "2026-12-02"), fact("c", "2026-12-03")]));
        assert_eq!(changed(list, PreferenceChange::DeleteAll), Ok(Vec::new()));
    }

    #[test]
    fn a_fact_with_no_words_or_a_place_not_in_the_list_is_refused() {
        let list = vec![fact("a", "2026-12-01")];

        assert!(changed(list.clone(), add("   ", "2026-12-15")).is_err());
        assert!(changed(list.clone(), PreferenceChange::Edit { at: 0, text: String::new() }).is_err());
        assert!(changed(list.clone(), PreferenceChange::Edit { at: 1, text: "b".to_string() }).is_err());
        assert!(changed(list, PreferenceChange::Delete { at: 1 }).is_err());
    }

    #[test]
    fn a_change_comes_from_the_ui_by_its_action() {
        let read = |json: &str| serde_json::from_str::<PreferenceChange>(json).unwrap();

        assert_eq!(read(r#"{"action":"add","text":"x","added":"2026-12-15"}"#), add("x", "2026-12-15"));
        assert_eq!(read(r#"{"action":"edit","at":2,"text":"x"}"#), PreferenceChange::Edit { at: 2, text: "x".to_string() });
        assert_eq!(read(r#"{"action":"delete","at":0}"#), PreferenceChange::Delete { at: 0 });
        assert_eq!(read(r#"{"action":"deleteAll"}"#), PreferenceChange::DeleteAll);
    }
}
