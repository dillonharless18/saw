use std::fs;
use std::path::{Path, PathBuf};

use saw_core::{ClickSound, ToolbarItem, toolbar_items_known_in};
use serde::{Deserialize, Deserializer, Serialize};
use tauri::AppHandle;

use crate::files;
use crate::theme::Theme;
use crate::track_heads::TrackHeads;

const SETTINGS_FILE: &str = "settings.json";
const ASKING_BY_DEFAULT: bool = true;
const AI_APPS_CONNECT_BY_DEFAULT: bool = false;
const MIX_UNDO_BY_DEFAULT: bool = false;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppSettings {
    #[serde(default = "asking_by_default")]
    pub(crate) ask_before_discarding_a_proposal: bool,
    #[serde(default)]
    pub(crate) let_ai_apps_connect: bool,
    #[serde(default)]
    pub(crate) allowed_ai_apps: Vec<String>,
    #[serde(default)]
    pub(crate) undo_claudes_mix_changes: bool,
    #[serde(default, deserialize_with = "click_or_as_built")]
    pub(crate) click: ClickSound,
    #[serde(default, deserialize_with = "heads_or_all_shown")]
    pub(crate) track_heads: TrackHeads,
    #[serde(default, deserialize_with = "theme_or_system")]
    pub(crate) theme: Theme,
    #[serde(default, deserialize_with = "toolbar_or_none_hidden")]
    pub(crate) toolbar_hidden: Vec<ToolbarItem>,
}

fn toolbar_or_none_hidden<'de, D: Deserializer<'de>>(kept: D) -> Result<Vec<ToolbarItem>, D::Error> {
    Ok(toolbar_items_known_in(&serde_json::Value::deserialize(kept)?))
}

fn theme_or_system<'de, D: Deserializer<'de>>(kept: D) -> Result<Theme, D::Error> {
    Ok(Theme::deserialize(serde_json::Value::deserialize(kept)?).unwrap_or_default())
}

fn heads_or_all_shown<'de, D: Deserializer<'de>>(kept: D) -> Result<TrackHeads, D::Error> {
    Ok(TrackHeads::deserialize(serde_json::Value::deserialize(kept)?).unwrap_or_default())
}

fn click_or_as_built<'de, D: Deserializer<'de>>(kept: D) -> Result<ClickSound, D::Error> {
    Ok(ClickSound::deserialize(serde_json::Value::deserialize(kept)?).unwrap_or_default())
}

impl Default for AppSettings {
    fn default() -> Self {
        AppSettings {
            ask_before_discarding_a_proposal: ASKING_BY_DEFAULT,
            let_ai_apps_connect: AI_APPS_CONNECT_BY_DEFAULT,
            allowed_ai_apps: Vec::new(),
            undo_claudes_mix_changes: MIX_UNDO_BY_DEFAULT,
            click: ClickSound::AS_BUILT,
            track_heads: TrackHeads::ALL_SHOWN,
            theme: Theme::default(),
            toolbar_hidden: Vec::new(),
        }
    }
}

const fn asking_by_default() -> bool {
    ASKING_BY_DEFAULT
}

pub(crate) fn settings_file_in(config: &Path) -> PathBuf {
    config.join(SETTINGS_FILE)
}

pub(crate) fn settings_file(app: &AppHandle) -> Option<PathBuf> {
    files::config_folder(app).map(|config| settings_file_in(&config))
}

const NO_FOLDER: &str = "SAW cannot find its own folder, where it keeps its settings, so this was not kept. Check that SAW was opened from your own Mac account, then try again.";

pub(crate) fn keep_setting(app: &AppHandle, change: SettingChange) -> Result<(), String> {
    let file = settings_file(app).ok_or(NO_FOLDER)?;
    change_settings_in(&file, change).map_err(|error| format!("SAW could not keep this setting for the next launch: {error}"))
}

pub(crate) fn settings_from(text: &str) -> AppSettings {
    serde_json::from_str(text).unwrap_or_default()
}

pub(crate) fn settings_in(file: &Path) -> AppSettings {
    fs::read_to_string(file).map_or_else(|_| AppSettings::default(), |text| settings_from(&text))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SettingChange {
    AskBeforeDiscardingAProposal(bool),
    LetAiAppsConnect(bool),
    AllowedAiApps(Vec<String>),
    UndoClaudesMixChanges(bool),
    Click(ClickSound),
    TrackHeads(TrackHeads),
    Theme(Theme),
    ToolbarHidden(Vec<ToolbarItem>),
}

pub(crate) fn changed(settings: AppSettings, change: SettingChange) -> AppSettings {
    match change {
        SettingChange::AskBeforeDiscardingAProposal(on) => AppSettings { ask_before_discarding_a_proposal: on, ..settings },
        SettingChange::LetAiAppsConnect(on) => AppSettings { let_ai_apps_connect: on, ..settings },
        SettingChange::AllowedAiApps(apps) => AppSettings { allowed_ai_apps: apps, ..settings },
        SettingChange::UndoClaudesMixChanges(on) => AppSettings { undo_claudes_mix_changes: on, ..settings },
        SettingChange::Click(click) => AppSettings { click, ..settings },
        SettingChange::TrackHeads(track_heads) => AppSettings { track_heads, ..settings },
        SettingChange::Theme(theme) => AppSettings { theme, ..settings },
        SettingChange::ToolbarHidden(toolbar_hidden) => AppSettings { toolbar_hidden, ..settings },
    }
}

pub(crate) fn change_settings_in(file: &Path, change: SettingChange) -> std::io::Result<()> {
    let settings = changed(settings_in(file), change);
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(file, serde_json::to_string(&settings)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("saw-settings-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn ai_apps_are_kept_out_until_the_user_lets_them_connect() {
        assert!(!AppSettings::default().let_ai_apps_connect);
        assert!(!settings_from(r#"{"askBeforeDiscardingAProposal": false}"#).let_ai_apps_connect, "a file from before the switch");
        assert!(settings_from(r#"{"letAiAppsConnect": true}"#).let_ai_apps_connect);
    }

    #[test]
    fn changing_one_setting_keeps_the_other() {
        let file = settings_file_in(&scratch("both"));

        change_settings_in(&file, SettingChange::LetAiAppsConnect(true)).unwrap();
        change_settings_in(&file, SettingChange::AskBeforeDiscardingAProposal(false)).unwrap();

        assert_eq!(
            settings_in(&file),
            AppSettings {
                ask_before_discarding_a_proposal: false,
                let_ai_apps_connect: true,
                allowed_ai_apps: Vec::new(),
                undo_claudes_mix_changes: false,
                click: ClickSound::AS_BUILT,
                track_heads: TrackHeads::ALL_SHOWN,
                theme: Theme::System,
                toolbar_hidden: Vec::new()
            }
        );
    }

    #[test]
    fn the_apps_allowed_are_kept_and_a_file_from_before_allows_none() {
        let file = settings_file_in(&scratch("allowed"));

        change_settings_in(&file, SettingChange::AllowedAiApps(vec!["Cursor".to_string(), "Zed".to_string()])).unwrap();

        assert_eq!(settings_in(&file).allowed_ai_apps, ["Cursor", "Zed"]);
        assert!(settings_from(r#"{"letAiAppsConnect": true}"#).allowed_ai_apps.is_empty());
    }

    #[test]
    fn each_change_sets_its_own_setting_and_leaves_the_rest() {
        let start = AppSettings { allowed_ai_apps: vec!["Zed".to_string()], ..AppSettings::default() };

        assert_eq!(
            changed(start.clone(), SettingChange::AskBeforeDiscardingAProposal(false)),
            AppSettings { ask_before_discarding_a_proposal: false, ..start.clone() }
        );
        assert_eq!(changed(start.clone(), SettingChange::LetAiAppsConnect(true)), AppSettings { let_ai_apps_connect: true, ..start.clone() });
        assert_eq!(changed(start.clone(), SettingChange::AllowedAiApps(Vec::new())), AppSettings { allowed_ai_apps: Vec::new(), ..start.clone() });
        assert_eq!(changed(start.clone(), SettingChange::UndoClaudesMixChanges(true)), AppSettings { undo_claudes_mix_changes: true, ..start.clone() });
        let quieter = ClickSound::new(40, -3, 60).unwrap();
        assert_eq!(changed(start.clone(), SettingChange::Click(quieter)), AppSettings { click: quieter, ..start.clone() });
        let no_pan = TrackHeads { pan: false, ..TrackHeads::ALL_SHOWN };
        assert_eq!(changed(start.clone(), SettingChange::TrackHeads(no_pan)), AppSettings { track_heads: no_pan, ..start.clone() });
        assert_eq!(changed(start.clone(), SettingChange::Theme(Theme::Dark)), AppSettings { theme: Theme::Dark, ..start.clone() });
        assert_eq!(
            changed(start.clone(), SettingChange::ToolbarHidden(vec![ToolbarItem::Tempo])),
            AppSettings { toolbar_hidden: vec![ToolbarItem::Tempo], ..start }
        );
    }

    #[test]
    fn the_click_is_kept_and_a_file_from_before_or_one_out_of_range_gives_the_click_as_built_alone() {
        let file = settings_file_in(&scratch("click"));
        let quieter = ClickSound::new(40, -3, 60).unwrap();

        change_settings_in(&file, SettingChange::Click(quieter)).unwrap();

        assert_eq!(settings_in(&file).click, quieter);
        assert_eq!(settings_from(r#"{"undoClaudesMixChanges": true}"#).click, ClickSound::AS_BUILT);
        let out_of_range = settings_from(r#"{"undoClaudesMixChanges": true, "click": {"volume": 40, "semitones": 30, "lengthMs": 60}}"#);
        assert_eq!(out_of_range.click, ClickSound::AS_BUILT);
        assert!(out_of_range.undo_claudes_mix_changes, "the other settings are kept");
    }

    #[test]
    fn the_track_heads_are_kept_and_a_file_from_before_or_one_unreadable_shows_every_part() {
        let file = settings_file_in(&scratch("heads"));
        let bare = TrackHeads { pan: false, send: false, notes_behind: false };

        change_settings_in(&file, SettingChange::TrackHeads(bare)).unwrap();

        assert_eq!(settings_in(&file).track_heads, bare);
        assert_eq!(settings_from(r#"{"undoClaudesMixChanges": true}"#).track_heads, TrackHeads::ALL_SHOWN);
        let unreadable = settings_from(r#"{"undoClaudesMixChanges": true, "trackHeads": {"pan": "hidden"}}"#);
        assert_eq!(unreadable.track_heads, TrackHeads::ALL_SHOWN);
        assert!(unreadable.undo_claudes_mix_changes, "the other settings are kept");
        assert_eq!(settings_from(r#"{"trackHeads": {"send": false}}"#).track_heads, TrackHeads { send: false, ..TrackHeads::ALL_SHOWN }, "a part not named stays shown");
    }

    #[test]
    fn the_theme_is_kept_and_a_file_from_before_or_one_unreadable_follows_the_system() {
        let file = settings_file_in(&scratch("theme"));

        change_settings_in(&file, SettingChange::Theme(Theme::Light)).unwrap();

        assert_eq!(settings_in(&file).theme, Theme::Light);
        assert_eq!(settings_from(r#"{"undoClaudesMixChanges": true}"#).theme, Theme::System);
        let unreadable = settings_from(r#"{"undoClaudesMixChanges": true, "theme": "purple"}"#);
        assert_eq!(unreadable.theme, Theme::System);
        assert!(unreadable.undo_claudes_mix_changes, "the other settings are kept");
    }

    #[test]
    fn the_toolbar_last_used_is_kept_and_a_file_from_before_or_one_unreadable_hides_nothing() {
        let file = settings_file_in(&scratch("toolbar"));

        change_settings_in(&file, SettingChange::ToolbarHidden(vec![ToolbarItem::Cycle, ToolbarItem::Tempo])).unwrap();

        assert_eq!(settings_in(&file).toolbar_hidden, [ToolbarItem::Cycle, ToolbarItem::Tempo]);
        assert!(settings_from(r#"{"undoClaudesMixChanges": true}"#).toolbar_hidden.is_empty());
        let unreadable = settings_from(r#"{"undoClaudesMixChanges": true, "toolbarHidden": "tempo"}"#);
        assert!(unreadable.toolbar_hidden.is_empty());
        assert!(unreadable.undo_claudes_mix_changes, "the other settings are kept");
        assert_eq!(settings_from(r#"{"toolbarHidden": ["tempo", "loudness_meter"]}"#).toolbar_hidden, [ToolbarItem::Tempo], "a control a newer SAW names is passed over");
    }

    #[test]
    fn the_settings_file_is_settings_json_in_the_app_config_folder() {
        assert_eq!(settings_file_in(Path::new("/config")), PathBuf::from("/config/settings.json"));
    }
}
