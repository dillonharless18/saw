use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use saw_core::TrackId;
use saw_plugin_host::Deadline;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::plugin_helpers::{HelperStart, PluginHelpers, PluginNotice, edits_into};
use crate::{AppState, ProjectView, lock, play_session, track_of};

const PLUGIN_STOPPED: &str = "plugin-stopped";
const PLUGIN_EDITED: &str = "plugin-edited";
const WATCHED_EVERY: Duration = Duration::from_millis(250);
const HELPER_PROGRAM: &str = "saw-plugin-helper";
const LONG_ENOUGH_FOR_A_PLUGIN_RENDERING_OFFLINE: Duration = Duration::from_secs(2);

fn plugin_helper_beside(app_program: &Path) -> PathBuf {
    app_program.with_file_name(HELPER_PROGRAM)
}

fn the_plugin_helper() -> PathBuf {
    std::env::current_exe().map(|exe| plugin_helper_beside(&exe)).unwrap_or_else(|_| PathBuf::from(HELPER_PROGRAM))
}

pub(crate) fn live_helper_start(sample_rate: u32) -> HelperStart {
    HelperStart { program: the_plugin_helper(), sample_rate, deadline: Deadline::HalfTheRun }
}

pub(crate) fn offline_helper_start(sample_rate: u32) -> HelperStart {
    HelperStart { program: the_plugin_helper(), sample_rate, deadline: Deadline::Fixed(LONG_ENOUGH_FOR_A_PLUGIN_RENDERING_OFFLINE) }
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

fn notices_now(state: &AppState) -> Result<Vec<PluginNotice>, String> {
    let session = lock(&state.session, "session")?;
    let notices = lock(&state.plugins, "plugins")?.newly_stopped(session.project());
    Ok(notices)
}

type Taking = fn(&mut PluginHelpers) -> Vec<(TrackId, saw_core::PluginRef)>;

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

pub(crate) fn settled_in(state: &AppState) -> Result<(), String> {
    window_edits_taken(state, PluginHelpers::settle).map(|_the_save_returns_the_project| ())
}

pub(crate) fn settled(app: &AppHandle) -> Result<(), String> {
    tell_the_page(app, window_edits_taken(&app.state::<AppState>(), PluginHelpers::settle)?);
    Ok(())
}

pub(crate) fn spawn_plugin_watcher(app: AppHandle) {
    thread::spawn(move || {
        loop {
            thread::sleep(WATCHED_EVERY);
            let state = app.state::<AppState>();
            let (Ok(notices), Ok(edited)) = (notices_now(&state), window_edits_taken(&state, PluginHelpers::window_edits)) else { return };
            for notice in notices {
                if let Err(error) = app.emit(PLUGIN_STOPPED, PluginStoppedView::from(notice)) {
                    eprintln!("a plugin's notice was not shown: {error}");
                }
            }
            tell_the_page(&app, edited);
        }
    });
}

#[tauri::command]
pub(crate) fn open_plugin_window(state: tauri::State<'_, AppState>, track: u32) -> Result<(), String> {
    let track = TrackId(track);
    let title = track_of(lock(&state.session, "session")?.project(), track).map(|t| t.name.clone()).ok_or_else(|| format!("there is no track {}", track.0))?;
    lock(&state.plugins, "plugins")?.open_window(track, &title).map_err(|error| format!("The plugin's window could not open: {error}"))
}

#[tauri::command]
pub(crate) fn settle_plugins(state: tauri::State<'_, AppState>) -> Result<ProjectView, String> {
    let edited = window_edits_taken(&state, PluginHelpers::settle)?;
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
    let _a_failed_restart_is_told_of_by_the_watcher = plugins.play(session.project(), TrackId(track), &mut engine);
    Ok(())
}

#[cfg(test)]
mod tests {
    use saw_core::{Command, PluginRef, Project, Session, Sound, TimeSignature};

    use super::*;
    use crate::plugin_helpers::PluginHelpers;
    use crate::testing::{app_state_on_an_engine, page_json};

    const RATE: u32 = 48_000;

    fn with_no_helper_to_start(state: &AppState) {
        let start = HelperStart { program: PathBuf::from("/no/such/saw-plugin-helper"), sample_rate: RATE, deadline: Deadline::HalfTheRun };
        *state.plugins.lock().unwrap() = PluginHelpers::new(start);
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
        assert!(notices[0].words.contains("“Piano” could not start"), "{}", notices[0].words);
        assert_eq!(notices_now(&state).expect("the locks"), Vec::new());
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
