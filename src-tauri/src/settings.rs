use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use saw_core::{Arrangement, ClickSound, Layout, SavedLayout};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::brain::Brain;
use crate::chat_on_reopen::ChatOnReopen;
use crate::kept_file::{self, text_written};
use crate::{backups, files};
use crate::small_jobs::SmallJobsCheaper;
use crate::strip::StripPlace;
use crate::theme::{ColourThemeName, Theme, YourColourTheme};

const SETTINGS_NAME: &str = "settings";
const SETTINGS_FILE: &str = "settings.json";
const ASKING_BY_DEFAULT: bool = true;
const AI_APPS_CONNECT_BY_DEFAULT: bool = false;
const MIX_UNDO_BY_DEFAULT: bool = false;
const REMEMBERING_BY_DEFAULT: bool = false;
const VELOCITY_AS_YOU_DRAG_BY_DEFAULT: bool = true;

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
    #[serde(default = "velocity_as_you_drag_by_default")]
    pub(crate) show_velocity_as_you_drag: bool,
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
            show_velocity_as_you_drag: VELOCITY_AS_YOU_DRAG_BY_DEFAULT,
        }
    }
}

const fn asking_by_default() -> bool {
    ASKING_BY_DEFAULT
}

const fn velocity_as_you_drag_by_default() -> bool {
    VELOCITY_AS_YOU_DRAG_BY_DEFAULT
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

#[cfg(test)]
pub(crate) fn settings_from(text: &str) -> AppSettings {
    settings_read_from(Ok(text.as_bytes().to_vec())).settings()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SettingsRead {
    NoneYet,
    Read(AppSettings),
    Damaged,
    CannotOpen(String),
}

impl SettingsRead {
    fn settings(self) -> AppSettings {
        match self {
            SettingsRead::Read(settings) => settings,
            SettingsRead::NoneYet | SettingsRead::Damaged | SettingsRead::CannotOpen(_) => AppSettings::default(),
        }
    }
}

pub(crate) fn settings_read_from(found: std::io::Result<Vec<u8>>) -> SettingsRead {
    match found {
        Ok(bytes) => std::str::from_utf8(&bytes)
            .ok()
            .and_then(|text| serde_json::from_str(text).ok())
            .map_or(SettingsRead::Damaged, SettingsRead::Read),
        Err(error) if error.kind() == ErrorKind::NotFound => SettingsRead::NoneYet,
        Err(error) => SettingsRead::CannotOpen(why_not_opened(&error)),
    }
}

fn why_not_opened(error: &std::io::Error) -> String {
    match error.kind() {
        ErrorKind::PermissionDenied => "SAW is not allowed to open it".to_string(),
        _ => format!("it could not be opened ({error})"),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Keeping {
    Write(AppSettings),
    SetAsideThenWrite(AppSettings),
    Refuse(String),
}

fn keeping(read: SettingsRead, change: SettingChange) -> Keeping {
    match read {
        SettingsRead::NoneYet => Keeping::Write(changed(AppSettings::default(), change)),
        SettingsRead::Read(settings) => Keeping::Write(changed(settings, change)),
        SettingsRead::Damaged => Keeping::SetAsideThenWrite(changed(AppSettings::default(), change)),
        SettingsRead::CannotOpen(why) => Keeping::Refuse(why),
    }
}

const STARTED_ON_THE_DEFAULTS: &str = "SAW could not read its settings, so it started with the defaults.";

pub(crate) fn set_aside_notice(aside: &Path) -> String {
    format!("{STARTED_ON_THE_DEFAULTS} The old settings file is kept at {}.", aside.display())
}

pub(crate) fn launch_notice(file: &Path, set_aside: Result<Option<PathBuf>, String>) -> Option<String> {
    match set_aside {
        Ok(aside) => aside.map(|aside| set_aside_notice(&aside)),
        Err(why) => Some(format!(
            "{STARTED_ON_THE_DEFAULTS} The old settings file, {}, could not be set aside ({why}), so no setting is kept until it is moved or removed.",
            file.display()
        )),
    }
}

static KEEPING: Mutex<()> = Mutex::new(());

fn kept_alone() -> MutexGuard<'static, ()> {
    KEEPING.lock().unwrap_or_else(PoisonError::into_inner)
}

fn read_in(file: &Path) -> SettingsRead {
    settings_read_from(fs::read(file))
}

pub(crate) fn settings_read_in(file: &Path) -> SettingsRead {
    let _alone = kept_alone();
    read_in(file)
}

pub(crate) fn settings_in(file: &Path) -> AppSettings {
    settings_read_in(file).settings()
}

fn set_aside(file: &Path, date: &str) -> Result<PathBuf, String> {
    kept_file::set_aside(file, SETTINGS_NAME, "settings files", date)
}

pub(crate) fn damaged_set_aside_in(file: &Path, date: &str) -> Result<Option<PathBuf>, String> {
    let _alone = kept_alone();
    match read_in(file) {
        SettingsRead::Damaged => set_aside(file, date).map(Some),
        SettingsRead::NoneYet | SettingsRead::Read(_) | SettingsRead::CannotOpen(_) => Ok(None),
    }
}

#[derive(Default)]
pub(crate) struct SetAsideAtLaunch(Mutex<Option<String>>);

pub(crate) fn set_aside_at_launch(app: &AppHandle) {
    let Some(file) = settings_file(app) else {
        return;
    };
    if let Some(notice) = launch_notice(&file, damaged_set_aside_in(&file, &today())) {
        eprintln!("warning: {notice}");
        *app.state::<SetAsideAtLaunch>().0.lock().unwrap_or_else(PoisonError::into_inner) = Some(notice);
    }
}

#[tauri::command]
pub(crate) fn settings_set_aside_notice(told: tauri::State<'_, SetAsideAtLaunch>) -> Option<String> {
    told.0.lock().unwrap_or_else(PoisonError::into_inner).take()
}

fn today() -> String {
    backups::local_time_of(SystemTime::now()).date()
}

fn left_alone(file: &Path, why: &str) -> std::io::Error {
    std::io::Error::other(format!("its settings file, {}, cannot be read: {why}. The file is left as it is", file.display()))
}

pub(crate) fn change_settings_in(file: &Path, change: SettingChange) -> std::io::Result<()> {
    let _alone = kept_alone();
    let settings = match keeping(read_in(file), change) {
        Keeping::Write(settings) => settings,
        Keeping::SetAsideThenWrite(settings) => {
            let aside = set_aside(file, &today()).map_err(|why| left_alone(file, &why))?;
            eprintln!("warning: {}", set_aside_notice(&aside));
            settings
        }
        Keeping::Refuse(why) => return Err(left_alone(file, &why)),
    };
    text_written(file, &serde_json::to_string(&settings)?)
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
    ShowVelocityAsYouDrag(bool),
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
        SettingChange::ShowVelocityAsYouDrag(show_velocity_as_you_drag) => AppSettings { show_velocity_as_you_drag, ..settings },
    }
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
                show_velocity_as_you_drag: true,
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
        assert_eq!(changed(start.clone(), SettingChange::ShowVelocityAsYouDrag(false)), AppSettings { show_velocity_as_you_drag: false, ..start.clone() });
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

    fn damaged_files_beside(file: &Path) -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = fs::read_dir(file.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.file_name().unwrap().to_string_lossy().starts_with("settings.damaged-"))
            .collect();
        found.sort();
        found
    }

    fn mixing() -> Vec<SavedLayout> {
        vec![SavedLayout { name: "Mixing".to_string(), layout: Layout { sound_menus: true, ..Layout::DEFAULT }, arrangement: Arrangement::Mix }]
    }

    fn written(file: &Path, bytes: &[u8]) {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, bytes).unwrap();
    }

    #[test]
    fn a_file_not_made_yet_reads_as_none_yet_and_as_the_defaults() {
        let file = settings_file_in(&scratch("none-yet"));

        assert_eq!(settings_read_in(&file), SettingsRead::NoneYet);
        assert_eq!(settings_in(&file), AppSettings::default());
    }

    #[test]
    fn a_file_saw_wrote_reads_as_read() {
        let file = settings_file_in(&scratch("read"));

        change_settings_in(&file, SettingChange::Layouts(mixing())).unwrap();

        assert_eq!(settings_read_in(&file), SettingsRead::Read(AppSettings { layouts: mixing(), ..AppSettings::default() }));
    }

    #[test]
    fn a_file_cut_short_empty_not_json_not_an_object_or_not_text_reads_as_damaged_and_as_the_defaults() {
        let file = settings_file_in(&scratch("damaged"));
        for bytes in [&br#"{"letAiAppsConnect": tr"#[..], b"", b"not json", b"7", b"[]", &[0xff, 0xfe, 0x7b, 0x7d]] {
            written(&file, bytes);

            assert_eq!(settings_read_in(&file), SettingsRead::Damaged, "{}", String::from_utf8_lossy(bytes));
            assert_eq!(settings_in(&file), AppSettings::default());
        }
    }

    #[test]
    fn one_field_that_cannot_be_read_still_falls_back_alone_and_the_file_reads() {
        assert_eq!(
            settings_read_from(Ok(br#"{"undoClaudesMixChanges": true, "theme": "purple"}"#.to_vec())),
            SettingsRead::Read(AppSettings { undo_claudes_mix_changes: true, ..AppSettings::default() })
        );
    }

    #[test]
    fn a_file_that_cannot_be_opened_reads_as_the_defaults_and_a_change_is_refused_in_words_and_the_file_left_alone() {
        use std::os::unix::fs::PermissionsExt;
        let file = settings_file_in(&scratch("cannot-open"));
        change_settings_in(&file, SettingChange::Layouts(mixing())).unwrap();
        let before = fs::read(&file).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();

        let read = settings_read_in(&file);
        let refused = change_settings_in(&file, SettingChange::Theme(Theme::Dark));
        let shown = settings_in(&file);
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();

        assert!(matches!(read, SettingsRead::CannotOpen(_)), "{read:?}");
        assert_eq!(shown, AppSettings::default());
        let refused = refused.unwrap_err().to_string();
        assert!(refused.contains(&file.display().to_string()), "{refused}");
        assert!(refused.contains("left as it is"), "{refused}");
        assert_eq!(fs::read(&file).unwrap(), before);
        assert!(damaged_files_beside(&file).is_empty());
    }

    #[test]
    fn a_layout_kept_in_a_file_cut_short_is_not_lost_when_another_setting_changes() {
        let file = settings_file_in(&scratch("cut-short"));
        change_settings_in(&file, SettingChange::Layouts(mixing())).unwrap();
        let whole = fs::read(&file).unwrap();
        let cut = &whole[..whole.len() / 2];
        fs::write(&file, cut).unwrap();

        change_settings_in(&file, SettingChange::Theme(Theme::Dark)).unwrap();

        assert_eq!(settings_in(&file), AppSettings { theme: Theme::Dark, ..AppSettings::default() });
        let aside = damaged_files_beside(&file);
        assert_eq!(aside.len(), 1);
        assert_eq!(fs::read(&aside[0]).unwrap(), cut, "the damaged file is kept byte for byte");
    }

    #[test]
    fn a_damaged_file_is_set_aside_at_launch_under_a_name_never_taken_and_the_notice_says_where() {
        let file = settings_file_in(&scratch("set-aside"));
        written(&file.with_file_name("settings.damaged-2026-12-28.json"), b"an earlier one");
        written(&file, b"{\"layouts\": [");

        let aside = damaged_set_aside_in(&file, "2026-12-28").unwrap().unwrap();

        assert_eq!(aside, file.with_file_name("settings.damaged-2026-12-28-2.json"));
        assert_eq!(fs::read(&aside).unwrap(), b"{\"layouts\": [");
        assert_eq!(fs::read(file.with_file_name("settings.damaged-2026-12-28.json")).unwrap(), b"an earlier one");
        assert!(!file.exists());
        assert_eq!(damaged_set_aside_in(&file, "2026-12-28"), Ok(None), "only once");
        let notice = set_aside_notice(&aside);
        assert!(notice.starts_with("SAW could not read its settings, so it started with the defaults."), "{notice}");
        assert!(notice.contains(&aside.display().to_string()), "{notice}");
    }

    #[test]
    fn the_launch_says_nothing_when_nothing_was_set_aside_and_says_why_no_setting_is_kept_when_setting_aside_failed() {
        let file = Path::new("/config/settings.json");

        assert_eq!(launch_notice(file, Ok(None)), None);
        let failed = launch_notice(file, Err("the disk is full".to_string())).unwrap();
        assert!(failed.starts_with("SAW could not read its settings, so it started with the defaults."), "{failed}");
        assert!(failed.contains("/config/settings.json, could not be set aside (the disk is full)"), "{failed}");
        assert!(failed.contains("no setting is kept until it is moved or removed"), "{failed}");
    }

    #[test]
    fn a_file_that_reads_or_is_not_there_is_never_set_aside_at_launch() {
        let file = settings_file_in(&scratch("not-set-aside"));
        assert_eq!(damaged_set_aside_in(&file, "2026-12-28"), Ok(None));
        change_settings_in(&file, SettingChange::Theme(Theme::Dark)).unwrap();

        assert_eq!(damaged_set_aside_in(&file, "2026-12-28"), Ok(None));

        assert_eq!(settings_in(&file).theme, Theme::Dark);
    }

    #[test]
    fn changes_made_at_once_from_many_threads_are_all_kept() {
        let file = settings_file_in(&scratch("at-once"));
        let changes = vec![
            SettingChange::AskBeforeDiscardingAProposal(false),
            SettingChange::LetAiAppsConnect(true),
            SettingChange::AllowedAiApps(vec!["Zed".to_string()]),
            SettingChange::UndoClaudesMixChanges(true),
            SettingChange::RememberMyPreferences(true),
            SettingChange::Theme(Theme::Dark),
            SettingChange::ColourTheme(colour_theme_named("Sunset")),
            SettingChange::Layouts(mixing()),
            SettingChange::Arrangement(Arrangement::Mix),
            SettingChange::ChatOnReopen(ChatOnReopen::Nothing),
            SettingChange::SmallJobsCheaper(SmallJobsCheaper(false)),
        ];
        let all_at_once = std::sync::Barrier::new(changes.len());

        std::thread::scope(|threads| {
            for change in changes.clone() {
                let (file, all_at_once) = (&file, &all_at_once);
                threads.spawn(move || {
                    all_at_once.wait();
                    change_settings_in(file, change).unwrap();
                });
            }
        });

        assert_eq!(settings_in(&file), changes.into_iter().fold(AppSettings::default(), changed));
    }

    #[test]
    fn a_write_that_fails_part_way_leaves_the_old_file_whole() {
        let file = settings_file_in(&scratch("fails-part-way"));
        change_settings_in(&file, SettingChange::Layouts(mixing())).unwrap();
        let before = fs::read(&file).unwrap();
        fs::create_dir(file.with_extension("json.new")).unwrap();

        let failed = change_settings_in(&file, SettingChange::Theme(Theme::Dark));

        assert!(failed.is_err());
        assert_eq!(fs::read(&file).unwrap(), before);
        assert_eq!(settings_in(&file).layouts, mixing());
    }

    #[test]
    fn the_settings_file_is_settings_json_in_the_app_config_folder() {
        assert_eq!(settings_file_in(Path::new("/config")), PathBuf::from("/config/settings.json"));
    }
}
