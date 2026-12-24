use std::fs;
use std::path::{Path, PathBuf};

use saw_core::{Arrangement, ClickSound, Layout, SavedLayout};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::brain::Brain;
use crate::chat_on_reopen::ChatOnReopen;
use crate::files;
use crate::small_jobs::SmallJobsCheaper;
use crate::strip::StripPlace;
use crate::theme::{ColourThemeName, Theme, YourColourTheme};

const SETTINGS_FILE: &str = "settings.json";
const ASKING_BY_DEFAULT: bool = true;
const AI_APPS_CONNECT_BY_DEFAULT: bool = false;
const MIX_UNDO_BY_DEFAULT: bool = false;
const REMEMBERING_BY_DEFAULT: bool = false;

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
    #[serde(default)]
    pub(crate) remember_my_preferences: bool,
    #[serde(default, deserialize_with = "saw_core::read_or_default")]
    pub(crate) click: ClickSound,
    #[serde(default, deserialize_with = "saw_core::read_or_default")]
    pub(crate) theme: Theme,
    #[serde(default, deserialize_with = "saw_core::read_or_default")]
    pub(crate) colour_theme: ColourThemeName,
    #[serde(default, deserialize_with = "crate::theme::your_colour_themes_readable")]
    pub(crate) your_colour_themes: Vec<YourColourTheme>,
    #[serde(flatten)]
    pub(crate) last_layout: Layout,
    #[serde(default, deserialize_with = "saw_core::saved_layouts_readable")]
    pub(crate) layouts: Vec<SavedLayout>,
    #[serde(default, deserialize_with = "saw_core::read_or_default")]
    pub(crate) arrangement: Arrangement,
    #[serde(default, deserialize_with = "saw_core::read_or_default")]
    pub(crate) brain: Brain,
    #[serde(default, deserialize_with = "saw_core::read_or_default")]
    pub(crate) chat_on_reopen: ChatOnReopen,
    #[serde(default, deserialize_with = "saw_core::read_or_default")]
    pub(crate) small_jobs_cheaper: SmallJobsCheaper,
    #[serde(default, deserialize_with = "crate::strip::strip_readable")]
    pub(crate) strip: Vec<StripPlace>,
}

impl Default for AppSettings {
    fn default() -> Self {
        AppSettings {
            ask_before_discarding_a_proposal: ASKING_BY_DEFAULT,
            let_ai_apps_connect: AI_APPS_CONNECT_BY_DEFAULT,
            allowed_ai_apps: Vec::new(),
            undo_claudes_mix_changes: MIX_UNDO_BY_DEFAULT,
            remember_my_preferences: REMEMBERING_BY_DEFAULT,
            click: ClickSound::AS_BUILT,
            theme: Theme::default(),
            colour_theme: ColourThemeName::default(),
            your_colour_themes: Vec::new(),
            last_layout: Layout::DEFAULT,
            layouts: Vec::new(),
            arrangement: Arrangement::Write,
            brain: Brain::default(),
            chat_on_reopen: ChatOnReopen::default(),
            small_jobs_cheaper: SmallJobsCheaper::default(),
            strip: Vec::new(),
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
    RememberMyPreferences(bool),
    Click(ClickSound),
    Theme(Theme),
    ColourTheme(ColourThemeName),
    YourColourThemes(Vec<YourColourTheme>, ColourThemeName),
    LastLayout(Layout),
    Layouts(Vec<SavedLayout>),
    Arrangement(Arrangement),
    Brain(Brain),
    ChatOnReopen(ChatOnReopen),
    SmallJobsCheaper(SmallJobsCheaper),
    Strip(Vec<StripPlace>),
}

pub(crate) fn changed(settings: AppSettings, change: SettingChange) -> AppSettings {
    match change {
        SettingChange::AskBeforeDiscardingAProposal(on) => AppSettings { ask_before_discarding_a_proposal: on, ..settings },
        SettingChange::LetAiAppsConnect(on) => AppSettings { let_ai_apps_connect: on, ..settings },
        SettingChange::AllowedAiApps(apps) => AppSettings { allowed_ai_apps: apps, ..settings },
        SettingChange::UndoClaudesMixChanges(on) => AppSettings { undo_claudes_mix_changes: on, ..settings },
        SettingChange::RememberMyPreferences(on) => AppSettings { remember_my_preferences: on, ..settings },
        SettingChange::Click(click) => AppSettings { click, ..settings },
        SettingChange::Theme(theme) => AppSettings { theme, ..settings },
        SettingChange::ColourTheme(colour_theme) => AppSettings { colour_theme, ..settings },
        SettingChange::YourColourThemes(your_colour_themes, colour_theme) => AppSettings { your_colour_themes, colour_theme, ..settings },
        SettingChange::LastLayout(last_layout) => AppSettings { last_layout, ..settings },
        SettingChange::Layouts(layouts) => AppSettings { layouts, ..settings },
        SettingChange::Arrangement(arrangement) => AppSettings { arrangement, ..settings },
        SettingChange::Brain(brain) => AppSettings { brain, ..settings },
        SettingChange::ChatOnReopen(chat_on_reopen) => AppSettings { chat_on_reopen, ..settings },
        SettingChange::SmallJobsCheaper(small_jobs_cheaper) => AppSettings { small_jobs_cheaper, ..settings },
        SettingChange::Strip(strip) => AppSettings { strip, ..settings },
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
    use saw_core::{ToolbarItem, TrackHeads};

    fn colour_theme_named(name: &str) -> ColourThemeName {
        ColourThemeName::try_from(name.to_string()).unwrap()
    }

    fn scratch(name: &str) -> PathBuf {
        saw_test_folders::scratch(&format!("settings-{name}"))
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
                remember_my_preferences: false,
                click: ClickSound::AS_BUILT,
                theme: Theme::System,
                colour_theme: colour_theme_named("SAW"),
                your_colour_themes: Vec::new(),
                last_layout: Layout::DEFAULT,
                layouts: Vec::new(),
                arrangement: Arrangement::Write,
                brain: Brain::default(),
                chat_on_reopen: ChatOnReopen::Summary,
                small_jobs_cheaper: SmallJobsCheaper(true),
                strip: Vec::new(),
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
        assert_eq!(changed(start.clone(), SettingChange::RememberMyPreferences(true)), AppSettings { remember_my_preferences: true, ..start.clone() });
        let quieter = ClickSound::new(40, -3, 60).unwrap();
        assert_eq!(changed(start.clone(), SettingChange::Click(quieter)), AppSettings { click: quieter, ..start.clone() });
        assert_eq!(changed(start.clone(), SettingChange::Theme(Theme::Dark)), AppSettings { theme: Theme::Dark, ..start.clone() });
        let sunset = colour_theme_named("Sunset");
        assert_eq!(changed(start.clone(), SettingChange::ColourTheme(sunset.clone())), AppSettings { colour_theme: sunset, ..start.clone() });
        let mixing = Layout { clips_shown: true, ..Layout::DEFAULT };
        assert_eq!(changed(start.clone(), SettingChange::LastLayout(mixing.clone())), AppSettings { last_layout: mixing.clone(), ..start.clone() });
        let saved = vec![SavedLayout { name: "Mixing".to_string(), layout: mixing, arrangement: Arrangement::Mix }];
        assert_eq!(changed(start.clone(), SettingChange::Layouts(saved.clone())), AppSettings { layouts: saved, ..start.clone() });
        assert_eq!(changed(start.clone(), SettingChange::Arrangement(Arrangement::Mix)), AppSettings { arrangement: Arrangement::Mix, ..start.clone() });
        let sonnet = Brain { model: crate::brain::ClaudeModel::Sonnet5_5, ..Brain::default() };
        assert_eq!(changed(start.clone(), SettingChange::Brain(sonnet)), AppSettings { brain: sonnet, ..start.clone() });
        assert_eq!(changed(start.clone(), SettingChange::ChatOnReopen(ChatOnReopen::Nothing)), AppSettings { chat_on_reopen: ChatOnReopen::Nothing, ..start.clone() });
        assert_eq!(
            changed(start.clone(), SettingChange::SmallJobsCheaper(SmallJobsCheaper(false))),
            AppSettings { small_jobs_cheaper: SmallJobsCheaper(false), ..start.clone() }
        );
        let lens_off: Vec<StripPlace> = serde_json::from_str(r#"[{"id": "lens", "shown": false}]"#).unwrap();
        assert_eq!(changed(start.clone(), SettingChange::Strip(lens_off.clone())), AppSettings { strip: lens_off, ..start });
    }

    #[test]
    fn the_strip_is_kept_for_saw_and_a_file_from_before_has_none_and_an_icon_that_cannot_be_read_is_passed_over() {
        let file = settings_file_in(&scratch("strip"));
        let kept: Vec<StripPlace> = serde_json::from_str(r#"[{"id": "lens", "shown": true}, {"id": "chat", "shown": false}]"#).unwrap();

        change_settings_in(&file, SettingChange::Strip(kept.clone())).unwrap();

        assert_eq!(settings_in(&file).strip, kept);
        assert!(settings_from(r#"{"undoClaudesMixChanges": true}"#).strip.is_empty());
        let unreadable = settings_from(r#"{"undoClaudesMixChanges": true, "strip": [{"id": "lens", "shown": true}, {"id": "../x", "shown": true}, {"id": "chat"}, 7, {"id": "chat", "shown": false}]}"#);
        assert_eq!(unreadable.strip, kept);
        assert!(unreadable.undo_claudes_mix_changes, "the other settings are kept");
        assert!(settings_from(r#"{"strip": "lens"}"#).strip.is_empty());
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
    fn the_colour_theme_is_kept_by_name_and_a_file_from_before_or_one_unreadable_is_on_saws_own() {
        let file = settings_file_in(&scratch("colour-theme"));

        change_settings_in(&file, SettingChange::ColourTheme(colour_theme_named("Sunset"))).unwrap();
        change_settings_in(&file, SettingChange::Theme(Theme::Light)).unwrap();

        assert_eq!(settings_in(&file).colour_theme, colour_theme_named("Sunset"));
        assert_eq!(settings_in(&file).theme, Theme::Light, "the theme goes on choosing the side");
        assert_eq!(settings_from(r#"{"undoClaudesMixChanges": true, "theme": "dark"}"#).colour_theme, colour_theme_named("SAW"));
        let unreadable = settings_from(r#"{"undoClaudesMixChanges": true, "colourTheme": ["Sunset"]}"#);
        assert_eq!(unreadable.colour_theme, colour_theme_named("SAW"));
        assert!(unreadable.undo_claudes_mix_changes, "the other settings are kept");
        assert_eq!(settings_from(r#"{"colourTheme": "A theme a newer SAW made"}"#).colour_theme, colour_theme_named("A theme a newer SAW made"));
    }

    #[test]
    fn your_colour_themes_are_kept_with_the_kept_name_in_one_change_and_a_file_from_before_has_none() {
        let file = settings_file_in(&scratch("your-colour-themes"));
        let dusk: YourColourTheme = serde_json::from_value(serde_json::json!({ "name": "Dusk", "line": "saw-theme:1:345:60:-20:55:100:330:n" })).unwrap();

        change_settings_in(&file, SettingChange::Theme(Theme::Dark)).unwrap();
        change_settings_in(&file, SettingChange::YourColourThemes(vec![dusk.clone()], colour_theme_named("Dusk"))).unwrap();

        let read = settings_in(&file);
        assert_eq!(read.your_colour_themes, [dusk]);
        assert_eq!(read.colour_theme, colour_theme_named("Dusk"));
        assert_eq!(read.theme, Theme::Dark, "the other settings are kept");
        assert!(settings_from(r#"{"colourTheme": "Sunset"}"#).your_colour_themes.is_empty());
        let unreadable = settings_from(r#"{"undoClaudesMixChanges": true, "yourColourThemes": {"Dusk": 1}}"#);
        assert!(unreadable.your_colour_themes.is_empty());
        assert!(unreadable.undo_claudes_mix_changes, "the other settings are kept");
    }

    #[test]
    fn the_layout_last_used_is_kept_where_an_older_saw_kept_its_toolbar_and_track_heads() {
        let file = settings_file_in(&scratch("last-layout"));
        let bare = Layout { toolbar_hidden: vec![ToolbarItem::Cycle, ToolbarItem::Tempo], track_heads: TrackHeads { pan: false, ..TrackHeads::ALL_SHOWN }, ..Layout::DEFAULT };

        change_settings_in(&file, SettingChange::LastLayout(bare.clone())).unwrap();

        assert_eq!(settings_in(&file).last_layout, bare);
        let older = settings_from(r#"{"undoClaudesMixChanges": true, "toolbarHidden": ["tempo", "loudness_meter"], "trackHeads": {"pan": false}}"#);
        assert_eq!(older.last_layout, Layout { toolbar_hidden: vec![ToolbarItem::Tempo], track_heads: TrackHeads { pan: false, ..TrackHeads::ALL_SHOWN }, ..Layout::DEFAULT });
        assert!(older.undo_claudes_mix_changes, "the other settings are kept");
        assert_eq!(settings_from(r#"{"undoClaudesMixChanges": true}"#).last_layout, Layout::DEFAULT);
        let unreadable = settings_from(r#"{"undoClaudesMixChanges": true, "toolbarHidden": "tempo", "trackHeads": {"pan": "hidden"}}"#);
        assert_eq!(unreadable.last_layout, Layout::DEFAULT);
        assert!(unreadable.undo_claudes_mix_changes, "the other settings are kept");
    }

    #[test]
    fn the_saved_layouts_are_kept_and_one_that_cannot_be_read_or_has_no_name_or_a_name_taken_is_passed_over() {
        let file = settings_file_in(&scratch("layouts"));
        let saved = vec![SavedLayout { name: "Mixing".to_string(), layout: Layout { sound_menus: true, ..Layout::DEFAULT }, arrangement: Arrangement::Mix }];

        change_settings_in(&file, SettingChange::Layouts(saved.clone())).unwrap();

        assert_eq!(settings_in(&file).layouts, saved);
        assert!(settings_from(r#"{"undoClaudesMixChanges": true}"#).layouts.is_empty());
        let mixed = settings_from(r#"{"undoClaudesMixChanges": true, "layouts": [{"layout": {}}, {"name": " ", "layout": {}}, {"name": "Writing", "layout": {"clipsShown": true, "zoom": 3}}, {"name": "writing", "layout": {}}, 7]}"#);
        assert_eq!(mixed.layouts, [SavedLayout { name: "Writing".to_string(), layout: Layout { clips_shown: true, ..Layout::DEFAULT }, arrangement: Arrangement::Write }]);
        assert!(settings_from(r#"{"undoClaudesMixChanges": true, "layouts": "Mix"}"#).undo_claudes_mix_changes, "the other settings are kept");
    }

    #[test]
    fn write_or_mix_is_kept_and_a_file_from_before_or_one_unreadable_opens_in_write() {
        let file = settings_file_in(&scratch("arrangement"));

        change_settings_in(&file, SettingChange::Arrangement(Arrangement::Mix)).unwrap();

        assert_eq!(settings_in(&file).arrangement, Arrangement::Mix);
        assert_eq!(settings_from(r#"{"undoClaudesMixChanges": true}"#).arrangement, Arrangement::Write);
        let unreadable = settings_from(r#"{"undoClaudesMixChanges": true, "arrangement": "sideways"}"#);
        assert_eq!(unreadable.arrangement, Arrangement::Write);
        assert!(unreadable.undo_claudes_mix_changes, "the other settings are kept");
    }

    #[test]
    fn remembering_preferences_is_off_until_the_user_turns_it_on_and_is_kept() {
        let file = settings_file_in(&scratch("remembering"));
        assert!(!AppSettings::default().remember_my_preferences);
        assert!(!settings_from(r#"{"undoClaudesMixChanges": true}"#).remember_my_preferences, "a file from before the switch");

        change_settings_in(&file, SettingChange::RememberMyPreferences(true)).unwrap();

        assert!(settings_in(&file).remember_my_preferences);
    }

    #[test]
    fn the_settings_file_is_settings_json_in_the_app_config_folder() {
        assert_eq!(settings_file_in(Path::new("/config")), PathBuf::from("/config/settings.json"));
    }
}
