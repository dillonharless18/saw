use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use saw_core::TrackId;
use saw_plugin_host::{Deadline, Found, Pressed};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::plugin_helpers::{HelperStart, PLUGINS_START_WITHIN, PluginHelpers, PluginNotice, edits_into};
use crate::plugin_scan::{Find, PluginsView, name_of, rescan};
use crate::{AppState, ProjectView, lock, play_session, track_of};

const PLUGIN_STOPPED: &str = "plugin-stopped";
const PLUGIN_EDITED: &str = "plugin-edited";
const PLUGINS_CHANGED: &str = "plugins-changed";
const PLUGIN_KEY: &str = "plugin-key";
const WATCHED_EVERY: Duration = Duration::from_millis(250);
const KEYS_WATCHED_EVERY: Duration = Duration::from_millis(10);
pub(crate) const HELPER_PROGRAM: &str = "saw-plugin-helper";
const LONG_ENOUGH_FOR_A_PLUGIN_RENDERING_OFFLINE: Duration = Duration::from_secs(2);

fn plugin_helper_beside(app_program: &Path) -> PathBuf {
    app_program.with_file_name(HELPER_PROGRAM)
}

fn the_plugin_helper() -> PathBuf {
    std::env::current_exe().map(|exe| plugin_helper_beside(&exe)).unwrap_or_else(|_| PathBuf::from(HELPER_PROGRAM))
}

pub(crate) fn live_helper_start(sample_rate: u32) -> HelperStart {
    HelperStart { program: the_plugin_helper(), sample_rate, deadline: Deadline::HalfTheRun, starts_within: PLUGINS_START_WITHIN }
}

pub(crate) fn offline_helper_start(sample_rate: u32) -> HelperStart {
    HelperStart { program: the_plugin_helper(), sample_rate, deadline: Deadline::Fixed(LONG_ENOUGH_FOR_A_PLUGIN_RENDERING_OFFLINE), starts_within: PLUGINS_START_WITHIN }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct PluginStoppedView {
    track: u32,
    notice: String,
}

impl From<PluginNotice> for PluginStoppedView {
    fn from(notice: PluginNotice) -> Self {
        PluginStoppedView { track: notice.track.0, notice: notice.words }
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct PluginKeyView {
    key: String,
    code: String,
    meta_key: bool,
    shift_key: bool,
    alt_key: bool,
    ctrl_key: bool,
    repeat: bool,
    typing: bool,
}

impl From<Pressed> for PluginKeyView {
    fn from(pressed: Pressed) -> Self {
        PluginKeyView {
            key: pressed.key,
            code: pressed.code,
            meta_key: pressed.meta,
            shift_key: pressed.shift,
            alt_key: pressed.alt,
            ctrl_key: pressed.ctrl,
            repeat: pressed.repeat,
            typing: pressed.typing,
        }
    }
}

pub(crate) fn plugins_installed() -> Find {
    #[cfg(target_os = "macos")]
    let find: Find = Arc::new(saw_plugin_host::audio_unit::installed);
    #[cfg(not(target_os = "macos"))]
    let find: Find = Arc::new(Vec::new);
    find
}

fn found_now(state: &AppState) -> Result<Vec<Found>, String> {
    Ok(lock(&state.scan, "plugin scan")?.found().to_vec())
}

type Missing = (Vec<TrackId>, Vec<(TrackId, usize)>);

fn missing_now(state: &AppState) -> Result<Missing, String> {
    let plugins = lock(&state.plugins, "plugins")?;
    Ok((plugins.missing(), plugins.missing_effects()))
}

fn plugins_view(state: &AppState) -> Result<PluginsView, String> {
    let (missing, missing_effects) = missing_now(state)?;
    Ok(PluginsView::of(&*lock(&state.scan, "plugin scan")?, &missing, &missing_effects))
}

fn notices_now(state: &AppState) -> Result<Vec<PluginNotice>, String> {
    let found = found_now(state)?;
    let session = lock(&state.session, "session")?;
    let notices = lock(&state.plugins, "plugins")?.newly_stopped(session.project(), &found);
    Ok(notices)
}

fn start_found(state: &AppState) -> Result<(), String> {
    let found = found_now(state)?;
    let session = lock(&state.session, "session")?;
    let mut plugins = lock(&state.plugins, "plugins")?;
    plugins.start_found(session.project(), &found, &mut *lock(&state.engine, "engine")?);
    Ok(())
}

fn tell_of_plugins(app: &AppHandle, state: &AppState) {
    let told = plugins_view(state).and_then(|view| app.emit(PLUGINS_CHANGED, view).map_err(|error| error.to_string()));
    if let Err(error) = told {
        eprintln!("the plugins found were not shown: {error}");
    }
}

pub(crate) fn rescan_in(state: &AppState, ended: impl FnOnce() + Send + 'static) -> Result<PluginsView, String> {
    rescan(&state.scan, &state.find, ended).map_err(|error| format!("SAW could not look for plugins: {error}"))?;
    plugins_view(state)
}

fn scan_ended(app: &AppHandle) {
    let state = app.state::<AppState>();
    if let Err(error) = start_found(&state) {
        eprintln!("the plugins a scan found were not started: {error}");
    }
    tell_of_plugins(app, &state);
}

pub(crate) fn start_scan(app: &AppHandle) {
    let ended = app.clone();
    if let Err(error) = rescan_in(&app.state::<AppState>(), move || scan_ended(&ended)) {
        eprintln!("{error}");
    }
}

#[tauri::command]
pub(crate) fn plugins(state: tauri::State<'_, AppState>) -> Result<PluginsView, String> {
    plugins_view(&state)
}

#[tauri::command]
pub(crate) fn rescan_plugins(app: AppHandle, state: tauri::State<'_, AppState>) -> Result<PluginsView, String> {
    rescan_in(&state, move || scan_ended(&app))
}

type Taking = fn(&mut PluginHelpers) -> Vec<saw_core::Command>;

fn window_edits_taken(state: &AppState, taking: Taking) -> Result<Option<ProjectView>, String> {
    let mut session = lock(&state.session, "session")?;
    let edits = taking(&mut *lock(&state.plugins, "plugins")?);
    if !edits_into(&mut session, edits) {
        return Ok(None);
    }
    play_session(state, &session)?;
    Ok(Some(ProjectView::of(&session)))
}

fn tell_the_page(app: &AppHandle, edited: Option<ProjectView>) {
    let Some(project) = edited else { return };
    if let Err(error) = app.emit(PLUGIN_EDITED, &project) {
        eprintln!("a change made in a plugin's window was not shown: {error}");
    }
}

fn windows_settled(state: &AppState) -> Result<Option<ProjectView>, String> {
    window_edits_taken(state, PluginHelpers::settle)
}

pub(crate) fn settled_in(state: &AppState) -> Result<(), String> {
    windows_settled(state).map(|_the_save_returns_the_project| ())
}

pub(crate) fn settled(app: &AppHandle) -> Result<(), String> {
    tell_the_page(app, windows_settled(&app.state::<AppState>())?);
    Ok(())
}

pub(crate) fn spawn_plugin_watcher(app: AppHandle) {
    thread::spawn(move || {
        let mut shown_missing: Missing = (Vec::new(), Vec::new());
        loop {
            thread::sleep(WATCHED_EVERY);
            let state = app.state::<AppState>();
            let (Ok(notices), Ok(edited), Ok(missing)) = (notices_now(&state), window_edits_taken(&state, PluginHelpers::window_edits), missing_now(&state)) else { return };
            for notice in notices {
                if let Err(error) = app.emit(PLUGIN_STOPPED, PluginStoppedView::from(notice)) {
                    eprintln!("a plugin's notice was not shown: {error}");
                }
            }
            tell_the_page(&app, edited);
            if missing != shown_missing {
                shown_missing = missing;
                tell_of_plugins(&app, &state);
            }
        }
    });
}

fn keys_now(state: &AppState) -> Result<Vec<Pressed>, String> {
    Ok(lock(&state.plugins, "plugins")?.window_keys())
}

pub(crate) fn spawn_plugin_key_watcher(app: AppHandle) {
    thread::spawn(move || {
        loop {
            thread::sleep(KEYS_WATCHED_EVERY);
            let Ok(keys) = keys_now(&app.state::<AppState>()) else { return };
            for pressed in keys {
                if let Err(error) = app.emit(PLUGIN_KEY, PluginKeyView::from(pressed)) {
                    eprintln!("a key pressed in a plugin's window did not reach the page: {error}");
                }
            }
        }
    });
}

#[tauri::command]
pub(crate) fn open_plugin_window(state: tauri::State<'_, AppState>, track: u32) -> Result<(), String> {
    let track = TrackId(track);
    let title = track_of(lock(&state.session, "session")?.project(), track).map(|t| t.name.clone()).ok_or_else(|| format!("there is no track {}", track.0))?;
    lock(&state.plugins, "plugins")?.open_window(track, &title).map_err(|error| format!("The plugin's window could not open: {error}"))
}

pub fn effect_window_title(track: &str, effect: &str) -> String {
    format!("{track}: {effect}")
}

#[tauri::command]
pub(crate) fn open_effect_window(state: tauri::State<'_, AppState>, track: u32, place: usize) -> Result<(), String> {
    let track = TrackId(track);
    let found = found_now(&state)?;
    let title = {
        let session = lock(&state.session, "session")?;
        let on = track_of(session.project(), track).ok_or_else(|| format!("there is no track {}", track.0))?;
        let plugin = on.effects.get(place).ok_or_else(|| format!("“{}” has no effect in place {}", on.name, place + 1))?;
        effect_window_title(&on.name, name_of(&found, &plugin.id))
    };
    lock(&state.plugins, "plugins")?.open_effect_window(track, place, &title).map_err(|error| format!("The effect's window could not open: {error}"))
}

pub(crate) fn settled_view(state: &AppState) -> Result<ProjectView, String> {
    let edited = windows_settled(state)?;
    match edited {
        Some(project) => Ok(project),
        None => Ok(ProjectView::of(&*lock(&state.session, "session")?)),
    }
}

#[tauri::command]
pub(crate) fn restart_plugin(state: tauri::State<'_, AppState>, track: u32) -> Result<(), String> {
    let session = lock(&state.session, "session")?;
    let mut plugins = lock(&state.plugins, "plugins")?;
    let mut engine = lock(&state.engine, "engine")?;
    plugins.restart(session.project(), TrackId(track), &mut *engine);
    Ok(())
}

#[cfg(test)]
mod tests {
    use saw_core::{Command, PluginRef, Project, Session, Sound, TimeSignature};

    use super::*;
    use crate::plugin_helpers::PluginHelpers;
    use crate::testing::{app_state_on_an_engine, dls_found as dls, page_json};

    const RATE: u32 = 48_000;

    fn with_no_helper_to_start(state: &AppState) {
        let start = HelperStart { program: PathBuf::from("/no/such/saw-plugin-helper"), sample_rate: RATE, deadline: Deadline::HalfTheRun, starts_within: PLUGINS_START_WITHIN };
        *state.plugins.lock().unwrap() = PluginHelpers::new(start);
    }

    #[test]
    fn a_key_from_a_plugin_reaches_the_page_named_as_a_browser_names_a_key() {
        let pressed = Pressed { key: "s".to_string(), code: "Unidentified".to_string(), meta: true, shift: true, alt: false, ctrl: false, repeat: false, typing: true };
        assert_eq!(
            page_json(PluginKeyView::from(pressed)),
            serde_json::json!({ "key": "s", "code": "Unidentified", "metaKey": true, "shiftKey": true, "altKey": false, "ctrlKey": false, "repeat": false, "typing": true })
        );
    }

    #[test]
    fn an_edit_that_gives_a_track_a_plugin_starts_it_and_the_watcher_is_told_once_when_it_cannot_start() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let track = project.add_track_playing("Piano", Sound::Synth);
        let (state, _processor) = app_state_on_an_engine(Session::new(project), RATE);
        with_no_helper_to_start(&state);

        let plugin = PluginRef { id: "fake:tone".to_string(), state: Vec::new() };
        crate::change(&state, |session| session.edit(vec![Command::SetTrackInstrument { track, instrument: Some(plugin) }])).expect("the plugin is set");

        let notices = notices_now(&state).expect("the locks");
        assert_eq!(notices.len(), 1);
        assert_eq!(notices[0].track, track);
        assert!(notices[0].words.contains("“Piano” is missing or could not start"), "{}", notices[0].words);
        assert_eq!(notices_now(&state).expect("the locks"), Vec::new());
        assert_eq!(page_json(plugins_view(&state).expect("the locks"))["missing"], serde_json::json!([track.0]));
    }

    #[test]
    fn a_rescan_answers_at_once_and_the_project_can_be_read_and_changed_while_the_scan_runs() {
        let (mut state, _processor) = app_state_on_an_engine(Session::new(Project::new(120.0, TimeSignature::new(4, 4))), RATE);
        let (let_go, held) = std::sync::mpsc::channel::<()>();
        let held = std::sync::Mutex::new(held);
        state.find = Arc::new(move || {
            held.lock().expect("one scan").recv_timeout(Duration::from_secs(5)).expect("the test lets the scan go");
            vec![dls()]
        });
        let (told_ended, ended) = std::sync::mpsc::channel();

        let answered = rescan_in(&state, move || told_ended.send(()).expect("the test listens")).expect("the scan starts");

        assert_eq!(page_json(&answered)["scanning"], true);
        crate::change(&state, |session| session.edit(vec![Command::SetTempo { bpm: 90.0 }])).expect("an edit goes through while the scan runs");
        assert_eq!(page_json(plugins_view(&state).expect("the locks"))["found"], serde_json::json!([]));

        let_go.send(()).expect("the scan waits");
        ended.recv_timeout(Duration::from_secs(5)).expect("the scan ends");
        let view = page_json(plugins_view(&state).expect("the locks"));
        assert_eq!(view["scanning"], false);
        assert_eq!(view["found"][0]["name"], "DLSMusicDevice");
    }

    #[test]
    fn the_plugin_helper_is_found_beside_the_app() {
        assert_eq!(plugin_helper_beside(Path::new("/Applications/SAW.app/Contents/MacOS/saw")), Path::new("/Applications/SAW.app/Contents/MacOS/saw-plugin-helper"));
    }

    #[test]
    fn the_page_is_told_which_tracks_plugin_stopped_and_the_notice_to_show() {
        let notice = PluginNotice { track: TrackId(4), words: "The plugin stopped.".to_string() };
        assert_eq!(page_json(PluginStoppedView::from(notice)), serde_json::json!({ "track": 4, "notice": "The plugin stopped." }));
    }
}
