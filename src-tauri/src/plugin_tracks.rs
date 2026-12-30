use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

use saw_core::{PluginsNotRunning, Project, StripKey, StripRunning, TrackId, plugins_to_restart};
use saw_plugin_host::{Deadline, Found, Pressed};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::helper_bundle::{the_plugin_helper_at_launch, the_plugin_helper_now};
use crate::helper_starts::Starts;
use crate::effect_helpers::effects_of;
use crate::view::StripDto;
use crate::lent_helpers::{self, window_opened};
use crate::plugin_helpers::{HelperStart, PLUGINS_START_WITHIN, PluginHelpers, PluginNotice, edits_into, every_window_settled};
use crate::what_helpers_share::HelperAt;
use crate::curved_knob_grabs::the_curve_wins_notes;
use crate::plugin_controls::controls_followed;
use crate::plugin_scan::{PluginsView, name_of, rescan};
use crate::{AppState, ProjectView, handed_over, lock, session_taken_now, play_session, track_of};

const PLUGIN_STOPPED: &str = "plugin-stopped";
const MASTER: &str = "Master";
const PLUGIN_EDITED: &str = "plugin-edited";
const PLUGINS_CHANGED: &str = "plugins-changed";
const PLUGIN_KEY: &str = "plugin-key";
const PLUGIN_KNOB_FOLLOWS: &str = "plugin-knob-follows";
const WATCHED_EVERY: Duration = Duration::from_millis(250);
const KEYS_WATCHED_EVERY: Duration = Duration::from_millis(10);
const LONG_ENOUGH_FOR_A_PLUGIN_RENDERING_OFFLINE: Duration = Duration::from_secs(2);

pub(crate) fn live_helper_start(sample_rate: u32) -> HelperStart {
    HelperStart { program: the_plugin_helper_at_launch(), sample_rate, deadline: Deadline::SharedInEachCallback, starts_within: PLUGINS_START_WITHIN }
}

pub(crate) fn offline_helper_start(sample_rate: u32) -> HelperStart {
    HelperStart { program: the_plugin_helper_now(), sample_rate, deadline: Deadline::Fixed(LONG_ENOUGH_FOR_A_PLUGIN_RENDERING_OFFLINE), starts_within: PLUGINS_START_WITHIN }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct PluginStoppedView {
    #[serde(flatten)]
    on: StripDto,
    notice: String,
    project: u64,
}

impl PluginStoppedView {
    fn of(notice: PluginNotice, project: u64) -> Self {
        PluginStoppedView { on: StripDto::of(notice.strip), notice: notice.words, project }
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

fn found_now(state: &AppState) -> Result<Vec<Found>, String> {
    Ok(lock(&state.scan, "plugin scan")?.found().to_vec())
}

fn not_running_now(state: &AppState) -> Result<PluginsNotRunning, String> {
    Ok(lock(&state.plugins, "plugins")?.not_running())
}

fn not_running_followed(state: &AppState) -> Result<PluginsNotRunning, String> {
    let not_running = not_running_now(state)?;
    let mut session = session_taken_now(&state.session)?;
    if *session.plugins_not_running() != not_running {
        session.know_plugins_not_running(not_running.clone());
    }
    Ok(not_running)
}

fn not_running_in_the_project_now(state: &AppState) -> Result<(PluginsNotRunning, u64), String> {
    let mut plugins = lock(&state.plugins, "plugins")?;
    Ok((plugins.not_running(), state.opened.load(Ordering::SeqCst)))
}

pub(crate) fn plugins_view(state: &AppState) -> Result<PluginsView, String> {
    let (not_running, project) = not_running_in_the_project_now(state)?;
    Ok(PluginsView::of(&*lock(&state.scan, "plugin scan")?, &not_running, project))
}

fn notices_in_the_project_now(state: &AppState) -> Result<(Vec<PluginNotice>, u64), String> {
    let found = found_now(state)?;
    let session = session_taken_now(&state.session)?;
    let mut plugins = lock(&state.plugins, "plugins")?;
    Ok((plugins.newly_stopped(session.project(), &found), state.opened.load(Ordering::SeqCst)))
}

fn start_found(state: &AppState) -> Result<(), String> {
    let found = found_now(state)?;
    started_then_handed_over(state, |plugins, project| plugins.planned_found(project, &found))
}

fn started_then_handed_over(state: &AppState, planned: impl FnOnce(&mut PluginHelpers, &Project) -> Starts) -> Result<(), String> {
    let starts = {
        let session = session_taken_now(&state.session)?;
        planned(&mut *lock(&state.plugins, "plugins")?, session.project())
    };
    if starts.is_empty() {
        return Ok(());
    }
    handed_over(state, starts.started()).map(drop)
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

fn window_edits_taken(state: &AppState, taking: impl FnOnce(&mut PluginHelpers) -> Vec<saw_core::Command>) -> Result<Option<ProjectView>, String> {
    let mut session = session_taken_now(&state.session)?;
    let (edits, handed_over_unshown) = {
        let mut plugins = lock(&state.plugins, "plugins")?;
        (taking(&mut plugins), plugins.turns_handed_over_unshown())
    };
    if !edits_into(&mut session, edits) {
        return Ok(handed_over_unshown.then(|| ProjectView::of(&session)));
    }
    let session = play_session(state, session)?;
    Ok(Some(ProjectView::of(&session)))
}

pub(crate) fn tell_the_page(app: &AppHandle, edited: Option<ProjectView>) {
    let Some(project) = edited else { return };
    if let Err(error) = app.emit(PLUGIN_EDITED, &project) {
        eprintln!("a change made in a plugin's window was not shown: {error}");
    }
}

pub(crate) fn window_edits_looked_at(state: &AppState) -> Result<Option<ProjectView>, String> {
    window_edits_taken(state, PluginHelpers::window_edits)
}

pub(crate) fn windows_settled(state: &AppState) -> Result<Option<ProjectView>, String> {
    let settled = every_window_settled(&state.plugins)?;
    window_edits_taken(state, |_| settled)
}

pub(crate) fn settled_in(state: &AppState) -> Result<(), String> {
    windows_settled(state).map(|_the_save_returns_the_project| ())
}

fn states_given_back_where_curves_let_go(state: &AppState) -> Result<(), String> {
    lent_helpers::states_given_back_where_curves_let_go(&*state.plugins)
}

fn curve_wins_notes_now(state: &AppState) -> Result<Vec<String>, String> {
    let session = session_taken_now(&state.session)?;
    let grabbed = lock(&state.plugins, "plugins")?.effect_knobs_grabbed();
    Ok(the_curve_wins_notes(&session, &grabbed))
}

fn view_now(state: &AppState) -> Result<ProjectView, String> {
    Ok(ProjectView::of(&*session_taken_now(&state.session)?))
}

fn watched_once(app: &AppHandle, shown: &mut PluginsNotRunning) -> Result<(), String> {
    let state = app.state::<AppState>();
    let (Ok((notices, project)), Ok(edited), Ok(not_running)) = (notices_in_the_project_now(&state), window_edits_looked_at(&state), not_running_followed(&state)) else {
        return Err("a lock was poisoned".to_string());
    };
    states_given_back_where_curves_let_go(&state)?;
    let what_the_lanes_list_is_news = controls_followed(&state, &found_now(&state)?)?;
    for notice in notices.into_iter().map(|notice| PluginStoppedView::of(notice, project)) {
        if let Err(error) = app.emit(PLUGIN_STOPPED, notice) {
            eprintln!("a plugin's notice was not shown: {error}");
        }
    }
    for note in curve_wins_notes_now(&state)? {
        if let Err(error) = app.emit(PLUGIN_KNOB_FOLLOWS, note) {
            eprintln!("the note that a knob follows its curve was not shown: {error}");
        }
    }
    let running_changed = not_running != *shown;
    let lanes_changed = what_the_lanes_list_is_news || running_changed;
    tell_the_page(app, if lanes_changed { Some(view_now(&state)?) } else { edited });
    if running_changed {
        *shown = not_running;
        tell_of_plugins(app, &state);
    }
    Ok(())
}

pub(crate) fn spawn_plugin_watcher(app: AppHandle) {
    thread::spawn(move || {
        let mut shown = PluginsNotRunning::default();
        loop {
            thread::sleep(WATCHED_EVERY);
            if watched_once(&app, &mut shown).is_err() {
                return;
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
    let title = track_of(session_taken_now(&state.session)?.project(), track).map(|t| t.name.clone()).ok_or_else(|| format!("there is no track {}", track.0))?;
    window_opened(&*state.plugins, HelperAt::Instrument(track), &title)?.map_err(|error| format!("The plugin's window could not open: {error}"))
}

pub fn effect_window_title(track: &str, effect: &str) -> String {
    format!("{track}: {effect}")
}

#[tauri::command]
pub(crate) fn open_effect_window(state: tauri::State<'_, AppState>, of: StripDto, place: usize) -> Result<(), String> {
    let strip = StripKey::from(of);
    let found = found_now(&state)?;
    let title = {
        let session = session_taken_now(&state.session)?;
        let (name, owner_words) = strip_named(session.project(), of)?;
        let plugin = effects_of(session.project(), strip).get(place).ok_or_else(|| format!("{owner_words} has no effect in place {}", place + 1))?;
        effect_window_title(&name, name_of(&found, &plugin.id))
    };
    window_opened(&*state.plugins, HelperAt::Effect(strip, place), &title)?.map_err(|error| format!("The effect's window could not open: {error}"))
}

fn strip_named(project: &Project, of: StripDto) -> Result<(String, String), String> {
    match of {
        StripDto::Master => Ok((MASTER.to_string(), MASTER.to_string())),
        _ => project.strip_name(of.into()).map(|name| (name.to_string(), format!("“{name}”"))).ok_or_else(|| format!("there is no {}", StripKey::from(of))),
    }
}

pub(crate) fn settled_view(state: &AppState) -> Result<ProjectView, String> {
    let edited = windows_settled(state)?;
    match edited {
        Some(project) => Ok(project),
        None => Ok(ProjectView::of(&*session_taken_now(&state.session)?)),
    }
}

#[tauri::command(async)]
pub(crate) fn restart_plugin(state: tauri::State<'_, AppState>, of: StripDto) -> Result<(), String> {
    restarted(&state, of.into())
}

fn restarted(state: &AppState, strip: StripKey) -> Result<(), String> {
    started_then_handed_over(state, |plugins, project| plugins.planned_restart(project, strip))
}

#[tauri::command(async)]
pub(crate) fn restart_plugin_named(state: tauri::State<'_, AppState>, track: String) -> Result<String, String> {
    restarted_named(&state, &track)
}

fn restarted_named(state: &AppState, track: &str) -> Result<String, String> {
    let strip = {
        let session = session_taken_now(&state.session)?;
        let mut plugins = lock(&state.plugins, "plugins")?;
        plugins_to_restart(session.project(), track, |strip| plugins.running_on(session.project(), strip))?
    };
    restarted(state, strip)?;
    let not_running = not_running_followed(state)?;
    let session = session_taken_now(&state.session)?;
    let still_down = lock(&state.plugins, "plugins")?.running_on(session.project(), strip) != StripRunning::Running;
    Ok(not_running.restarted_in_words(session.project(), strip, still_down))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;

    use saw_core::{Command, NotRunning, PluginAt, PluginRef, Project, Session, Sound, TimeSignature};

    use super::*;
    use crate::plugin_helpers::PluginHelpers;
    use crate::testing::{app_state_on_an_engine, dls_found as dls, page_json, with_no_plugin_helper};

    const RATE: u32 = 48_000;
    const NOT_STARTED: &[NotRunning] = &[NotRunning::Late, NotRunning::Missing];

    fn notices_now(state: &AppState) -> Result<Vec<PluginNotice>, String> {
        notices_in_the_project_now(state).map(|(notices, _project)| notices)
    }

    fn instruments_now(state: &AppState, listed_as: &[NotRunning]) -> Vec<TrackId> {
        let not_running = not_running_now(state).expect("the locks");
        not_running
            .states()
            .filter_map(|(at, state)| match at {
                PluginAt::Instrument(track) if listed_as.contains(&state) => Some(track),
                PluginAt::Instrument(_) | PluginAt::Effect(..) => None,
            })
            .collect()
    }

    fn with_no_helper_to_start(state: &AppState) {
        *state.plugins.lock().unwrap() = PluginHelpers::new(with_no_plugin_helper(RATE));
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
        assert_eq!(notices[0].strip, StripKey::Track(track));
        assert!(notices[0].words.contains("“Piano” is missing or could not start"), "{}", notices[0].words);
        assert_eq!(notices_now(&state).expect("the locks"), Vec::new());
        assert_eq!(page_json(plugins_view(&state).expect("the locks"))["notRunning"], serde_json::json!([{ "of": { "strip": "track", "track": track.0 }, "state": "missing" }]));
    }

    fn piano_with_a_plugin_that_cannot_start() -> (AppState, saw_engine::AudioProcessor) {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let piano = project.add_track_playing("Piano", Sound::Synth);
        project.add_track_playing("Bass", Sound::Synth);
        let (state, processor) = app_state_on_an_engine(Session::new(project), RATE);
        with_no_helper_to_start(&state);
        let plugin = PluginRef { id: "fake:tone".to_string(), state: Vec::new() };
        crate::change(&state, |session| session.edit(vec![Command::SetTrackInstrument { track: piano, instrument: Some(plugin) }])).expect("the plugin is set");
        (state, processor)
    }

    #[test]
    fn claude_is_told_once_the_watcher_looks_that_a_tracks_plugin_is_missing() {
        let (state, _processor) = piano_with_a_plugin_that_cannot_start();
        assert!(!session_taken_now(&state.session).expect("the lock").chat_context(&[], None).contains("Plugins not running"));

        not_running_followed(&state).expect("the locks");

        let context = session_taken_now(&state.session).expect("the lock").chat_context(&[], None);
        assert!(context.contains("\"Piano\": its plugin is missing or could not start, so the track is silent\n"), "{context}");
    }

    #[test]
    fn claude_restarts_a_tracks_plugin_by_its_name_and_is_told_it_still_did_not_start() {
        let (state, _processor) = piano_with_a_plugin_that_cannot_start();

        let told = restarted_named(&state, "Piano").expect("the restart is tried");

        assert_eq!(told, "Restarted the plugins on \"Piano\", but not all of them are running: its plugin is missing or could not start, so the track is silent.");
        assert!(session_taken_now(&state.session).expect("the lock").chat_context(&[], None).contains("\"Piano\": its plugin is missing"));
    }

    #[test]
    fn claude_is_refused_a_restart_of_a_track_not_there_or_with_no_plugin() {
        let (state, _processor) = piano_with_a_plugin_that_cannot_start();
        assert_eq!(restarted_named(&state, "Keys"), Err("There is no track or bus named \"Keys\". The tracks are: \"Piano\", \"Bass\".".to_string()));
        assert_eq!(restarted_named(&state, "Bass"), Err("\"Bass\" plays no plugin and has no effects, so there is nothing to restart.".to_string()));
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
    fn the_page_is_told_which_tracks_plugin_stopped_and_the_notice_to_show() {
        let notice = PluginNotice { strip: StripKey::Track(TrackId(4)), words: "The plugin stopped.".to_string() };
        assert_eq!(page_json(PluginStoppedView::of(notice, 2)), serde_json::json!({ "strip": "track", "track": 4, "notice": "The plugin stopped.", "project": 2 }));
    }

    #[test]
    fn the_page_is_told_an_effect_stopped_on_the_master_or_on_a_bus() {
        let on_the_master = PluginNotice { strip: StripKey::Master, words: "The effect stopped.".to_string() };
        assert_eq!(page_json(PluginStoppedView::of(on_the_master, 0)), serde_json::json!({ "strip": "master", "notice": "The effect stopped.", "project": 0 }));
        let on_a_bus = PluginNotice { strip: StripKey::Bus(saw_core::BusId(1)), words: "The effect stopped.".to_string() };
        assert_eq!(page_json(PluginStoppedView::of(on_a_bus, 0)), serde_json::json!({ "strip": "bus", "bus": 1, "notice": "The effect stopped.", "project": 0 }));
    }

    #[test]
    fn who_stopped_is_worked_out_with_the_project_it_was_worked_out_in() {
        let (state, _processor) = app_state_on_an_engine(Session::new(Project::demo()), RATE);
        assert_eq!(notices_in_the_project_now(&state).expect("the locks").1, 0);

        crate::replace_session(&state, Session::new(Project::demo()), None, saw_engine::AudioPool::new(RATE)).expect("the swap");

        assert_eq!(notices_in_the_project_now(&state).expect("the locks").1, 1, "the project swapped in");
    }

    #[test]
    fn an_effect_added_to_the_master_is_started_and_the_page_is_told_once_when_it_cannot_start_and_that_the_master_misses_it() {
        let (state, _processor) = app_state_on_an_engine(Session::new(Project::new(120.0, TimeSignature::new(4, 4))), RATE);
        with_no_helper_to_start(&state);

        let effect = PluginRef { id: "fake:quieter".to_string(), state: Vec::new() };
        crate::change(&state, |session| session.edit(vec![Command::AddEffect { strip: StripKey::Master, effect }])).expect("the effect is added");

        let notices = notices_now(&state).expect("the locks");
        assert_eq!(notices.len(), 1);
        assert_eq!(notices[0].strip, StripKey::Master);
        assert!(notices[0].words.contains("on Master is missing or could not start"), "{}", notices[0].words);
        assert_eq!(notices_now(&state).expect("the locks"), Vec::new());
        assert_eq!(page_json(plugins_view(&state).expect("the locks"))["notRunning"], serde_json::json!([{ "of": { "strip": "master" }, "effect": 0, "slot": first_slot_on(&state, StripKey::Master), "state": "missing" }]));
    }

    #[test]
    fn an_effect_added_to_a_bus_is_started_and_the_page_is_told_once_when_it_cannot_start_and_that_the_bus_misses_it() {
        let mut session = Session::new(Project::new(120.0, TimeSignature::new(4, 4)));
        session.edit(vec![Command::AddBus { name: "Drums".to_string() }]).expect("the bus is made");
        let bus = session.project().buses()[0].id;
        let (state, _processor) = app_state_on_an_engine(session, RATE);
        with_no_helper_to_start(&state);

        let effect = PluginRef { id: "fake:quieter".to_string(), state: Vec::new() };
        crate::change(&state, |session| session.edit(vec![Command::AddEffect { strip: StripKey::Bus(bus), effect }])).expect("the effect is added");

        let notices = notices_now(&state).expect("the locks");
        assert_eq!(notices.len(), 1);
        assert_eq!(notices[0].strip, StripKey::Bus(bus));
        assert!(notices[0].words.contains("on “Drums” is missing or could not start"), "{}", notices[0].words);
        assert_eq!(notices_now(&state).expect("the locks"), Vec::new());
        assert_eq!(page_json(plugins_view(&state).expect("the locks"))["notRunning"], serde_json::json!([{ "of": { "strip": "bus", "bus": bus.0 }, "effect": 0, "slot": first_slot_on(&state, StripKey::Bus(bus)), "state": "missing" }]));
    }

    fn first_slot_on(state: &AppState, strip: StripKey) -> u32 {
        crate::session_taken_now(&state.session).expect("the session").project().strip(strip).expect("the strip").effect_slots[0].id.0
    }

    fn on_the_master(effects: &[&str]) -> Session {
        let mut session = Session::new(Project::new(120.0, TimeSignature::new(4, 4)));
        let added = effects.iter().map(|id| Command::AddEffect { strip: StripKey::Master, effect: PluginRef { id: (*id).to_string(), state: Vec::new() } }).collect();
        session.edit(added).expect("the effects are added");
        session
    }

    fn opened_instead(state: &AppState, session: Session) {
        crate::replace_session(state, session, None, saw_engine::AudioPool::new(RATE)).expect("the project opens");
    }

    fn master_left_with_two_missing() -> (AppState, saw_engine::AudioProcessor) {
        let (state, processor) = app_state_on_an_engine(Session::new(Project::new(120.0, TimeSignature::new(4, 4))), RATE);
        with_no_helper_to_start(&state);
        let session = on_the_master(&["fake:quieter", "fake:wider"]);
        opened_instead(&state, session);
        assert_eq!(page_json(plugins_view(&state).expect("the locks"))["notRunning"].as_array().map(Vec::len), Some(2));
        (state, processor)
    }

    #[test]
    fn the_plugins_view_names_the_project_it_is_of_by_how_many_were_opened_before_it() {
        let (state, _processor) = app_state_on_an_engine(Session::new(Project::new(120.0, TimeSignature::new(4, 4))), RATE);
        assert_eq!(page_json(plugins_view(&state).expect("the locks"))["project"], 0);

        opened_instead(&state, Session::new(Project::new(120.0, TimeSignature::new(4, 4))));

        assert_eq!(page_json(plugins_view(&state).expect("the locks"))["project"], 1);
    }

    #[test]
    fn once_another_project_is_opened_the_plugins_view_lists_nothing_of_the_one_left() {
        let (state, _processor) = master_left_with_two_missing();

        opened_instead(&state, Session::new(Project::new(120.0, TimeSignature::new(4, 4))));

        let view = page_json(plugins_view(&state).expect("the locks"));
        assert_eq!((view["project"].clone(), view["notRunning"].clone()), (serde_json::json!(2), serde_json::json!([])));
    }

    #[test]
    fn once_another_project_is_opened_the_plugins_view_lists_what_is_missing_in_it_under_its_own_slots_and_nothing_of_the_one_left() {
        let (state, _processor) = master_left_with_two_missing();

        opened_instead(&state, on_the_master(&["fake:louder"]));

        let view = page_json(plugins_view(&state).expect("the locks"));
        let missing = serde_json::json!([{ "of": { "strip": "master" }, "effect": 0, "slot": first_slot_on(&state, StripKey::Master), "state": "missing" }]);
        assert_eq!((view["project"].clone(), view["notRunning"].clone()), (serde_json::json!(2), missing));
    }

    struct StandIn {
        folder: PathBuf,
        hangs: PathBuf,
        asked_to_load: PathBuf,
    }

    impl StandIn {
        fn afresh(&self) -> &StandIn {
            let _no_hang_was_asked_for_yet = std::fs::remove_file(&self.hangs);
            let _no_load_was_asked_for_yet = std::fs::remove_file(&self.asked_to_load);
            self
        }
    }

    const A_PLUGIN_STARTS_ON_A_BUSY_MACHINE_WITHIN: Duration = Duration::from_secs(5);
    const ASKED_TO_LOAD_WITHIN: Duration = Duration::from_secs(10);
    const THE_SHORTEST_START_DEADLINE: Duration = Duration::from_millis(200);
    const THE_LONGEST_START_DEADLINE: Duration = Duration::from_millis(12_800);

    #[derive(Debug)]
    enum TheStart<Seen> {
        OutlastedTheChecks(Seen),
        EndedBeforeTheStandInWasAskedToLoad,
        EndedWhileTheChecksWereMade,
    }

    impl<Seen> TheStart<Seen> {
        fn once_given_up_on(self, check: impl FnOnce(Seen)) -> TheStart<()> {
            match self {
                TheStart::OutlastedTheChecks(seen) => {
                    check(seen);
                    TheStart::OutlastedTheChecks(())
                }
                TheStart::EndedBeforeTheStandInWasAskedToLoad => TheStart::EndedBeforeTheStandInWasAskedToLoad,
                TheStart::EndedWhileTheChecksWereMade => TheStart::EndedWhileTheChecksWereMade,
            }
        }
    }

    fn start_deadlines() -> impl Iterator<Item = Duration> {
        std::iter::successors(Some(THE_SHORTEST_START_DEADLINE), |within| Some(*within * 2)).take_while(|within| *within <= THE_LONGEST_START_DEADLINE)
    }

    fn at_the_shortest_start_deadline_that_outlasts_the_checks(name: &str, test: impl Fn(&StandIn, Duration) -> TheStart<()>) {
        let stand_in = a_helper_that_never_loads(name);
        let mut last = None;
        for within in start_deadlines() {
            match test(stand_in.afresh(), within) {
                TheStart::OutlastedTheChecks(()) => return,
                ended => last = Some((within, ended)),
            }
        }
        panic!("the plugin start never outlasted the checks made meanwhile, so nothing was checked: at the longest deadline tried it {last:?}");
    }

    fn a_helper_that_never_loads(test: &str) -> StandIn {
        let folder = saw_test_folders::scratch(&format!("starts-unlocked-{test}"));
        std::fs::create_dir_all(&folder).expect("the scratch folder is made");
        let stand_in = StandIn { hangs: folder.join("hangs"), asked_to_load: folder.join("asked-to-load"), folder };
        let program = stand_in.folder.join("stand-in-helper");
        let script = format!(
            "#!/bin/sh\n[ -e '{}' ] || exit 1\necho '{ready}'\nread request rest\ntouch '{}'\nexec sleep 600\n",
            stand_in.hangs.display(),
            stand_in.asked_to_load.display(),
            ready = saw_plugin_host::link::ready_line(),
        );
        std::fs::write(&program, script).expect("the stand-in is written");
        std::fs::set_permissions(&program, std::os::unix::fs::PermissionsExt::from_mode(0o755)).expect("the stand-in can run");
        stand_in
    }

    fn helpers_starting_within(state: &AppState, program: PathBuf, within: Duration) {
        let starts_within = crate::plugin_helpers::StartsWithin { a_plugin: within, all_at_once: within };
        *state.plugins.lock().unwrap() = PluginHelpers::new(HelperStart { program, sample_rate: RATE, deadline: Deadline::SharedInEachCallback, starts_within });
    }

    fn helpers_starting(state: &AppState, stand_in: &StandIn, within: Duration) {
        helpers_starting_within(state, stand_in.folder.join("stand-in-helper"), within);
    }

    fn hanging(stand_in: &StandIn) {
        std::fs::write(&stand_in.hangs, "").expect("the stand-in is told to hang");
    }

    fn asked_to_load_before_the_start_ended(stand_in: &StandIn, starting: &thread::ScopedJoinHandle<'_, Result<(), String>>) -> bool {
        let by = std::time::Instant::now() + ASKED_TO_LOAD_WITHIN;
        while !stand_in.asked_to_load.exists() {
            if starting.is_finished() {
                return stand_in.asked_to_load.exists();
            }
            assert!(std::time::Instant::now() < by, "the stand-in was asked to load the plugin");
            thread::sleep(Duration::from_millis(10));
        }
        true
    }

    fn dls_plugin() -> PluginRef {
        PluginRef { id: dls().id, state: Vec::new() }
    }

    fn a_project_with_a_track() -> (Project, TrackId) {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let track = project.add_track_playing("Piano", Sound::Synth);
        (project, track)
    }

    fn a_project_playing_the_plugin() -> (Project, TrackId) {
        let (project, track) = a_project_with_a_track();
        let mut session = Session::new(project);
        session.edit(vec![Command::SetTrackInstrument { track, instrument: Some(dls_plugin()) }]).expect("the plugin is set");
        (session.project().clone(), track)
    }

    fn while_the_plugin_starts<Seen>(state: &AppState, stand_in: &StandIn, starts: impl FnOnce(&AppState) -> Result<(), String> + Send, meanwhile: impl FnOnce(&AppState) -> Seen) -> TheStart<Seen> {
        thread::scope(|scope| {
            let starting = scope.spawn(|| starts(state));
            let start = if !asked_to_load_before_the_start_ended(stand_in, &starting) {
                TheStart::EndedBeforeTheStandInWasAskedToLoad
            } else {
                let seen = meanwhile(state);
                if starting.is_finished() { TheStart::EndedWhileTheChecksWereMade } else { TheStart::OutlastedTheChecks(seen) }
            };
            starting.join().expect("the start does not panic").expect("the locks");
            start
        })
    }

    fn the_locks_are_free_while_the_plugin_starts(state: &AppState, stand_in: &StandIn, starts: impl FnOnce(&AppState) -> Result<(), String> + Send) -> TheStart<()> {
        while_the_plugin_starts(state, stand_in, starts, |state| {
            assert!(state.engine.try_lock().is_ok(), "the engine is free while the plugin starts");
            assert!(state.session.try_lock().is_ok(), "the session is free while the plugin starts");
            assert!(state.plugins.try_lock().is_ok(), "the plugin helpers are free while the plugin starts");
        })
    }

    fn the_track_is_missing_once_given_up_on(state: &AppState, track: TrackId) {
        assert_eq!(instruments_now(state, NOT_STARTED), vec![track], "the plugin that never loaded was given up on and the engine told");
    }

    #[test]
    fn the_start_deadlines_tried_double_from_a_fifth_of_a_second_to_more_than_a_plugin_has_on_a_busy_machine() {
        let tried: Vec<Duration> = start_deadlines().collect();

        assert_eq!(tried.first(), Some(&THE_SHORTEST_START_DEADLINE));
        assert_eq!(tried.last(), Some(&THE_LONGEST_START_DEADLINE));
        assert!(tried.windows(2).all(|pair| pair[1] == pair[0] * 2), "{tried:?}");
        assert!(THE_LONGEST_START_DEADLINE > A_PLUGIN_STARTS_ON_A_BUSY_MACHINE_WITHIN);
    }

    #[test]
    fn the_locks_are_free_while_an_edit_starts_a_plugin() {
        at_the_shortest_start_deadline_that_outlasts_the_checks("edit", |stand_in, within| {
            let (project, track) = a_project_with_a_track();
            let (state, _processor) = app_state_on_an_engine(Session::new(project), RATE);
            hanging(stand_in);
            helpers_starting(&state, stand_in, within);

            the_locks_are_free_while_the_plugin_starts(&state, stand_in, |state| {
                crate::change(state, |session| session.edit(vec![Command::SetTrackInstrument { track, instrument: Some(dls_plugin()) }])).map(|_| ())
            })
            .once_given_up_on(|()| the_track_is_missing_once_given_up_on(&state, track))
        });
    }

    #[test]
    fn the_locks_are_free_while_an_opened_project_starts_its_plugins() {
        at_the_shortest_start_deadline_that_outlasts_the_checks("open", |stand_in, within| {
            let (state, _processor) = app_state_on_an_engine(Session::new(Project::new(120.0, TimeSignature::new(4, 4))), RATE);
            let (opened, track) = a_project_playing_the_plugin();
            hanging(stand_in);
            helpers_starting(&state, stand_in, within);

            the_locks_are_free_while_the_plugin_starts(&state, stand_in, |state| {
                crate::replace_session(state, Session::new(opened), None, saw_engine::AudioPool::new(RATE)).map(|_| ())
            })
            .once_given_up_on(|()| the_track_is_missing_once_given_up_on(&state, track))
        });
    }

    #[test]
    fn the_locks_are_free_while_a_plugin_restarts() {
        at_the_shortest_start_deadline_that_outlasts_the_checks("restart", |stand_in, within| {
            let (project, track) = a_project_playing_the_plugin();
            let (state, _processor) = app_state_on_an_engine(Session::new(project), RATE);
            hanging(stand_in);
            helpers_starting(&state, stand_in, within);

            the_locks_are_free_while_the_plugin_starts(&state, stand_in, |state| restarted(state, StripKey::Track(track)))
                .once_given_up_on(|()| the_track_is_missing_once_given_up_on(&state, track))
        });
    }

    #[test]
    fn the_locks_are_free_while_a_scan_starts_the_plugins_it_found() {
        at_the_shortest_start_deadline_that_outlasts_the_checks("scan", |stand_in, within| {
            let (project, track) = a_project_playing_the_plugin();
            let (state, _processor) = app_state_on_an_engine(Session::new(project), RATE);
            helpers_starting(&state, stand_in, within);
            restarted(&state, StripKey::Track(track)).expect("the locks");
            assert_eq!(instruments_now(&state, NOT_STARTED), vec![track], "the stand-in refuses to start until told to hang");
            *state.scan.lock().unwrap() = crate::testing::scan_that_found(vec![dls()]);
            hanging(stand_in);

            the_locks_are_free_while_the_plugin_starts(&state, stand_in, start_found).once_given_up_on(|()| the_track_is_missing_once_given_up_on(&state, track))
        });
    }

    #[test]
    fn a_plugin_taken_off_its_track_while_it_starts_is_not_handed_over() {
        at_the_shortest_start_deadline_that_outlasts_the_checks("taken-off", |stand_in, within| {
            let (project, track) = a_project_with_a_track();
            let (state, _processor) = app_state_on_an_engine(Session::new(project), RATE);
            hanging(stand_in);
            helpers_starting(&state, stand_in, within);

            while_the_plugin_starts(
                &state,
                stand_in,
                |state| crate::change(state, |session| session.edit(vec![Command::SetTrackInstrument { track, instrument: Some(dls_plugin()) }])).map(|_| ()),
                |state| {
                    crate::change(state, |session| session.edit(vec![Command::SetTrackInstrument { track, instrument: None }])).expect("the plugin is taken off");
                },
            )
            .once_given_up_on(|()| {
                assert_eq!(instruments_now(&state, NOT_STARTED), Vec::<TrackId>::new(), "the start given up on was for a plugin no longer wanted");
            })
        });
    }

    #[test]
    fn an_edit_made_while_a_plugin_starts_answers_without_starting_it_again() {
        at_the_shortest_start_deadline_that_outlasts_the_checks("edit-meanwhile", |stand_in, within| {
            let (project, track) = a_project_with_a_track();
            let (state, _processor) = app_state_on_an_engine(Session::new(project), RATE);
            hanging(stand_in);
            helpers_starting(&state, stand_in, within);

            while_the_plugin_starts(
                &state,
                stand_in,
                |state| crate::change(state, |session| session.edit(vec![Command::SetTrackInstrument { track, instrument: Some(dls_plugin()) }])).map(|_| ()),
                |state| crate::change(state, |session| session.edit(vec![Command::SetTempo { bpm: 90.0 }])).expect("the edit answers").project.tempo_bpm,
            )
            .once_given_up_on(|tempo| {
                assert_eq!(tempo, 90.0);
                the_track_is_missing_once_given_up_on(&state, track);
            })
        });
    }

    #[test]
    fn claude_is_refused_a_restart_while_the_plugin_still_starts_as_the_page_shows_no_restart_then() {
        at_the_shortest_start_deadline_that_outlasts_the_checks("claude-restart-while-starting", |stand_in, within| {
            let (project, track) = a_project_playing_the_plugin();
            let (state, _processor) = app_state_on_an_engine(Session::new(project), RATE);
            hanging(stand_in);
            helpers_starting(&state, stand_in, within);

            while_the_plugin_starts(
                &state,
                stand_in,
                |state| restarted(state, StripKey::Track(track)),
                |state| restarted_named(state, "Piano"),
            )
            .once_given_up_on(|answered| {
                assert_eq!(answered, Err("The plugins on \"Piano\" are still starting, so nothing was restarted: wait for them.".to_string()));
            })
        });
    }

    struct StopsWhenTold {
        folder: PathBuf,
        stops: PathBuf,
    }

    impl Drop for StopsWhenTold {
        fn drop(&mut self) {
            let _a_folder_already_gone_needs_no_removing = std::fs::remove_dir_all(&self.folder);
        }
    }

    fn a_helper_that_stops_when_told(test: &str) -> StopsWhenTold {
        let folder = saw_test_folders::scratch(&format!("stops-when-told-{test}"));
        std::fs::create_dir_all(&folder).expect("the scratch folder is made");
        let stops = folder.join("stops");
        let program = folder.join("stand-in-helper");
        let refused = saw_plugin_host::reply_line(&saw_plugin_host::Reply::Refused { reason: "the stand-in answers only load and report".to_string() });
        let script = format!(
            "#!/bin/sh\n( while [ ! -e '{stops}' ]; do [ -d '{folder}' ] || exit 0; sleep 0.05; done; rm -f '{stops}'; kill $$ ) &\necho '{ready}'\nwhile read request rest; do\n  case \"$request\" in\n    load) echo '{}' ;;\n    report) echo '{}' ;;\n    *) echo '{refused}' ;;\n  esac\ndone\n",
            saw_plugin_host::reply_line(&saw_plugin_host::Reply::Loaded),
            saw_plugin_host::reply_line(&saw_plugin_host::Reply::Report { latency_frames: 0, tail_frames: 0 }),
            stops = stops.display(),
            folder = folder.display(),
            ready = saw_plugin_host::link::ready_line(),
        );
        std::fs::write(&program, script).expect("the stand-in is written");
        std::fs::set_permissions(&program, std::os::unix::fs::PermissionsExt::from_mode(0o755)).expect("the stand-in can run");
        StopsWhenTold { folder, stops }
    }

    fn stopped_within(state: &AppState, track: TrackId, within: Duration) -> bool {
        let by = std::time::Instant::now() + within;
        while instruments_now(state, &[NotRunning::Stopped]) != vec![track] {
            if std::time::Instant::now() >= by {
                return false;
            }
            thread::sleep(Duration::from_millis(10));
        }
        true
    }

    #[test]
    fn claude_is_refused_a_restart_of_a_running_plugin_and_restarts_one_that_stopped_and_is_told_it_runs() {
        let (project, track) = a_project_playing_the_plugin();
        let (state, _processor) = app_state_on_an_engine(Session::new(project), RATE);
        let stand_in = a_helper_that_stops_when_told("claude-restarts-stopped");
        helpers_starting_within(&state, stand_in.folder.join("stand-in-helper"), A_PLUGIN_STARTS_ON_A_BUSY_MACHINE_WITHIN);
        restarted(&state, StripKey::Track(track)).expect("the plugin starts");
        assert_eq!(not_running_now(&state).expect("the locks"), PluginsNotRunning::default(), "the stand-in runs");

        assert_eq!(restarted_named(&state, "Piano"), Err("The plugins on \"Piano\" are all running, so nothing was restarted.".to_string()));

        std::fs::write(&stand_in.stops, "").expect("the stand-in is told to stop");
        assert!(stopped_within(&state, track, ASKED_TO_LOAD_WITHIN), "the stand-in stopped");
        not_running_followed(&state).expect("the locks");
        let context = session_taken_now(&state.session).expect("the lock").chat_context(&[], None);
        assert!(context.contains("\"Piano\": its plugin stopped, so the track is silent\n"), "{context}");

        assert_eq!(restarted_named(&state, "Piano"), Ok("Restarted the plugins on \"Piano\": they are running now.".to_string()));
        assert!(!session_taken_now(&state.session).expect("the lock").chat_context(&[], None).contains("Plugins not running"));
    }
}
