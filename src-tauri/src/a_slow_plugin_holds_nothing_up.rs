use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use saw_core::tool_input::TrackChangeAsked;
use saw_core::{Command, PluginRef, Project, Session, StripKey, TimeSignature};
use saw_engine::{AudioPool, AudioProcessor};
use saw_mcp::SawMcp;
use saw_plugin_host::{Deadline, Edited, Parameter, Reply, Unasked, reply_line, unasked_line};
use serde_json::json;
use tauri::async_runtime::block_on;

use crate::outside_apps::OpenProject;
use crate::plugin_helpers::{HelperStart, PLUGINS_START_WITHIN, PluginHelpers};
use crate::testing::app_state_on_an_engine;
use crate::{AppState, change_with_the_windows_settled, played_or_stopped, sought};

const RATE: u32 = 48_000;
const SLOW: &str = "stand-in:slow-to-set";
const ANSWERS_A_SET_AFTER: &str = "1.5";
const SET_CONTROLS: &str = "set-controls";
const AT_ONCE_ON_A_BUSY_MACHINE: Duration = Duration::from_millis(500);
const LOOKS_AGAIN_AFTER: Duration = Duration::from_millis(5);
const LONG_ENOUGH_FOR_A_BUSY_MACHINE: Duration = Duration::from_secs(5);
const SET_STATE: [u8; 1] = [9];
const ITS_LEVEL: u32 = 0;
const REFUSED_ONCE: &str = "ee";

fn level() -> Parameter {
    Parameter { id: ITS_LEVEL, name: "Level".to_string(), value: 1.0, least: 0.0, most: 1.0, unit: String::new(), writable: true, logarithmic: false, can_ramp: false, value_names: Vec::new() }
}

struct StandIn {
    program: PathBuf,
    asked: PathBuf,
    slow_to: PathBuf,
}

fn a_helper_slow_to_set_controls(test: &str) -> StandIn {
    let folder = saw_test_folders::scratch(&format!("slow-to-set-{test}"));
    std::fs::create_dir_all(&folder).expect("the scratch folder is made");
    let program = folder.join("stand-in-helper");
    let asked = folder.join("asked");
    let slow_to = folder.join("slow-to");
    let refused_once = folder.join("refused-once");
    let refused = reply_line(&Reply::Refused { reason: "the stand-in answers only what a set of controls needs".to_string() });
    let state_refused = reply_line(&Reply::Refused { reason: "the stand-in refuses this state once".to_string() });
    let script = format!(
        "#!/bin/sh\necho '{ready}'\nwhile read request rest; do\n  echo \"$request $rest\" >> '{asked}'\n  if grep -qx \"$request\" '{slow_to}' 2>/dev/null; then sleep {ANSWERS_A_SET_AFTER} >/dev/null 2>&1; fi\n  case \"$request\" in\n    load) echo '{}' ;;\n    report) echo '{}' ;;\n    set-state) if [ \"$rest\" = '{REFUSED_ONCE}' ] && [ ! -f '{refused_once}' ]; then touch '{refused_once}'; echo '{state_refused}'; else echo '{}'; fi ;;\n    settle) echo '{}'; echo '{}' ;;\n    open-window) echo '{}' ;;\n    controls) echo '{}' ;;\n    set-controls) echo '{}' ;;\n    *) echo '{refused}' ;;\n  esac\ndone\n",
        reply_line(&Reply::Loaded),
        reply_line(&Reply::Report { latency_frames: 0, tail_frames: 0 }),
        reply_line(&Reply::StateSet),
        unasked_line(&Unasked::Relisted),
        reply_line(&Reply::Settled),
        reply_line(&Reply::WindowOpened),
        reply_line(&Reply::Controls { controls: vec![level()] }),
        reply_line(&Reply::ControlsSet { edited: Edited { latency_frames: 0, tail_frames: 0, state: SET_STATE.to_vec() } }),
        ready = saw_plugin_host::link::ready_line(),
        asked = asked.display(),
        slow_to = slow_to.display(),
        refused_once = refused_once.display(),
    );
    std::fs::write(&program, script).expect("the stand-in is written");
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("the stand-in can run");
    StandIn { program, asked, slow_to }
}

fn slow() -> PluginRef {
    PluginRef { id: SLOW.to_string(), state: vec![1] }
}

struct Open {
    state: Arc<AppState>,
    _processor: AudioProcessor,
    asked: PathBuf,
    slow_to: PathBuf,
    slow: String,
}

impl Open {
    fn slow_to(self, request: &str) -> Open {
        std::fs::write(&self.slow_to, format!("{request}\n")).expect("the stand-in is told what to be slow to answer");
        Open { slow: request.to_string(), ..self }
    }

    fn times_asked(&self, request: &str) -> usize {
        std::fs::read_to_string(&self.asked).unwrap_or_default().lines().filter(|line| line.split(' ').next() == Some(request)).count()
    }

    fn while_the_stand_in_is_asked<T>(&self, the_ask: impl FnOnce() -> T) -> T {
        let before = self.times_asked(&self.slow);
        let asking = the_ask();
        let began = Instant::now();
        while self.times_asked(&self.slow) == before {
            assert!(began.elapsed() < LONG_ENOUGH_FOR_A_BUSY_MACHINE, "the stand-in was never asked to {}", self.slow);
            thread::sleep(LOOKS_AGAIN_AFTER);
        }
        asking
    }
}

fn opened(test: &str, plugins: impl Fn(&Project) -> Vec<Command>) -> Open {
    opened_with(test, |project| {
        for command in plugins(project) {
            project.apply(command).expect("the plugin goes on");
        }
    })
}

fn opened_with(test: &str, prepared: impl FnOnce(&mut Project)) -> Open {
    let mut project = Project::empty_with_track_named("Keys", TimeSignature::new(4, 4));
    prepared(&mut project);
    let (state, processor) = app_state_on_an_engine(Session::new(Project::new(120.0, TimeSignature::new(4, 4))), RATE);
    let stand_in = a_helper_slow_to_set_controls(test);
    let start = HelperStart { program: stand_in.program, sample_rate: RATE, deadline: Deadline::Fixed(LONG_ENOUGH_FOR_A_BUSY_MACHINE), starts_within: PLUGINS_START_WITHIN };
    *state.plugins.lock().unwrap() = PluginHelpers::new(start);
    crate::replace_session(&state, Session::new(project), None, AudioPool::new(RATE)).expect("the project opens");
    crate::plugin_controls::controls_followed(&state, &[]).expect("the stand-in's controls are read");
    Open { state: Arc::new(state), _processor: processor, asked: stand_in.asked, slow_to: stand_in.slow_to, slow: String::new() }
}

fn on_the_instrument(project: &Project) -> Vec<Command> {
    vec![Command::SetTrackInstrument { track: project.tracks()[0].id, instrument: Some(slow()) }]
}

fn on_the_master(_: &Project) -> Vec<Command> {
    vec![Command::AddEffect { strip: StripKey::Master, effect: slow() }]
}

fn took(what: impl FnOnce() -> Result<(), String>) -> Duration {
    let began = Instant::now();
    what().expect("it goes through");
    began.elapsed()
}

fn play_or_stop_took(state: &AppState) -> Duration {
    let began = Instant::now();
    let _an_audio_thread_that_never_runs_in_a_test_is_said_to_have_stalled = played_or_stopped(state);
    began.elapsed()
}

fn every_other_command_while(open: &Open, the_set: impl FnOnce(Arc<AppState>) -> Result<String, String> + Send + 'static) -> (Vec<Duration>, Result<String, String>) {
    let state = Arc::clone(&open.state);
    let setting = open.while_the_stand_in_is_asked(|| thread::spawn(move || the_set(state)));
    let state = &open.state;
    let tempo = |session: &mut Session| session.edit(vec![Command::SetTempo { bpm: 100.0 }]).map(|_| Vec::new());
    let others = vec![
        took(|| change_with_the_windows_settled(state, tempo).map(|_| ())),
        play_or_stop_took(state),
        took(|| sought(state, 0)),
        play_or_stop_took(state),
    ];
    assert!(!setting.is_finished(), "the stand-in was still being asked while the others went through");
    (others, setting.join().expect("the set ran"))
}

fn claude_sets(place: u32, track: &str) -> impl FnOnce(Arc<AppState>) -> Result<String, String> + Send + 'static {
    let change = TrackChangeAsked::SetPluginControls { track: track.to_string(), place, controls: "Level 0.5".to_string() };
    move |state| crate::tools::track_change_asked(&state, change).map(|made| crate::testing::page_json(made).to_string())
}

fn an_app_sets(place: u32, track: &str) -> impl FnOnce(Arc<AppState>) -> Result<String, String> + Send + 'static {
    let fields = json!({ "operation": "set_plugin_controls", "track": track, "amount": place, "controls": "Level 0.5" });
    move |state| {
        let saw = SawMcp::over(OpenProject::of(&state));
        block_on(saw.answered("change_track", &fields, "Cursor".to_string()))
    }
}

fn instrument_state(open: &Open) -> Vec<u8> {
    open.state.session.lock().unwrap().project().tracks()[0].instrument.as_ref().expect("the instrument is there").state.clone()
}

fn master_state(open: &Open) -> Vec<u8> {
    open.state.session.lock().unwrap().project().strip(StripKey::Master).expect("the master").effects[0].state.clone()
}

fn went_through_at_once(others: &[Duration]) {
    assert!(others.iter().all(|took| *took < AT_ONCE_ON_A_BUSY_MACHINE), "an edit, Play, a seek and Stop took {others:?}");
}

#[test]
fn while_a_slow_instrument_is_asked_to_set_claudes_controls_an_edit_play_and_a_seek_go_through_at_once() {
    let open = opened("claude-instrument", on_the_instrument).slow_to(SET_CONTROLS);

    let (others, set) = every_other_command_while(&open, claude_sets(0, "Keys"));

    went_through_at_once(&others);
    assert!(set.is_ok(), "{set:?}");
    assert_eq!(instrument_state(&open), SET_STATE.to_vec(), "the set is recorded");
    assert_eq!(open.state.session.lock().unwrap().project().tempo_bpm(), 100.0, "the edit made meanwhile stays");
}

#[test]
fn while_a_slow_master_effect_is_asked_to_set_an_apps_controls_an_edit_play_and_a_seek_go_through_at_once() {
    let open = opened("app-master", on_the_master).slow_to(SET_CONTROLS);

    let (others, set) = every_other_command_while(&open, an_app_sets(1, ""));

    went_through_at_once(&others);
    assert!(set.as_ref().is_ok_and(|told| told.contains("Controls of")), "{set:?}");
    assert_eq!(master_state(&open), SET_STATE.to_vec(), "the set is recorded");
}

#[test]
fn an_effect_removed_while_its_slow_helper_was_asked_keeps_nothing_of_the_set() {
    let open = opened("removed-meanwhile", on_the_master).slow_to(SET_CONTROLS);
    let state = Arc::clone(&open.state);
    let setting = open.while_the_stand_in_is_asked(|| thread::spawn(move || claude_sets(1, "")(state)));

    let removed = |session: &mut Session| session.edit(vec![Command::RemoveEffect { strip: StripKey::Master, place: 0 }]).map(|_| Vec::new());
    change_with_the_windows_settled(&open.state, removed).expect("the effect is removed");
    let refused = setting.join().expect("the set ran").expect_err("the effect is gone");

    assert!(refused.contains("while its controls were being set"), "{refused}");
    assert!(open.state.session.lock().unwrap().project().strip(StripKey::Master).expect("the master").effects.is_empty());
}

fn two_slow_effects_on_the_master(_: &Project) -> Vec<Command> {
    vec![Command::AddEffect { strip: StripKey::Master, effect: slow() }, Command::AddEffect { strip: StripKey::Master, effect: slow() }]
}

#[test]
fn a_set_the_core_refuses_once_the_slow_helper_answers_puts_the_plugin_back_as_it_was() {
    let open = opened("put-back", two_slow_effects_on_the_master).slow_to(SET_CONTROLS);
    let state = Arc::clone(&open.state);
    let setting = open.while_the_stand_in_is_asked(|| thread::spawn(move || claude_sets(1, "")(state)));

    let swapped = |session: &mut Session| session.edit(vec![Command::MoveEffect { strip: StripKey::Master, place: 0, to_strip: StripKey::Master, to_place: 1 }]).map(|_| Vec::new());
    change_with_the_windows_settled(&open.state, swapped).expect("the effects swap places");
    let refused = setting.join().expect("the set ran").expect_err("another effect now holds its place");

    assert!(refused.contains("while its controls were being set"), "{refused}");
    assert_eq!(master_state(&open), vec![1], "the project keeps the state it had");
    let asked = std::fs::read_to_string(&open.asked).expect("the stand-in kept what it was asked");
    let after_the_set: Vec<&str> = asked.lines().skip_while(|line| !line.starts_with("set-controls")).skip(1).collect();
    assert!(after_the_set.iter().any(|line| line.starts_with("set-state 01")), "the plugin was given its state back: {asked}");
}

fn a_page_edit(state: &AppState) -> Result<(), String> {
    let tempo = |session: &mut Session| session.edit(vec![Command::SetTempo { bpm: 90.0 }]).map(|_| Vec::new());
    change_with_the_windows_settled(state, tempo).map(|_| ())
}

#[test]
fn while_a_slow_effect_is_read_for_the_lanes_an_edit_play_and_a_seek_go_through_at_once() {
    let open = opened("read", on_the_master);
    a_page_edit(&open.state).expect("a settle tells SAW the stand-in's controls changed");
    let open = open.slow_to("controls");

    let (others, read) = every_other_command_while(&open, |state| crate::plugin_controls::controls_followed(&state, &[]).map(|news| news.to_string()));

    went_through_at_once(&others);
    assert!(read.is_ok(), "{read:?}");
}

#[test]
fn a_set_asked_while_the_plugins_controls_are_read_waits_for_the_read_and_is_made() {
    let open = opened("set-while-read", on_the_master);
    a_page_edit(&open.state).expect("a settle tells SAW the stand-in's controls changed");
    let open = open.slow_to("controls");
    let state = Arc::clone(&open.state);
    let reading = open.while_the_stand_in_is_asked(|| thread::spawn(move || crate::plugin_controls::controls_followed(&state, &[]).map(|news| news.to_string())));

    let set = claude_sets(1, "")(Arc::clone(&open.state));

    assert!(set.is_ok(), "{set:?}");
    assert!(reading.join().expect("the read ran").is_ok());
}

#[test]
fn a_save_asked_while_a_slow_plugin_is_read_waits_for_it_and_settles_its_window_too() {
    let open = opened("save-while-read", on_the_master);
    a_page_edit(&open.state).expect("a settle tells SAW the stand-in's controls changed");
    let open = open.slow_to("controls");
    let state = Arc::clone(&open.state);
    let reading = open.while_the_stand_in_is_asked(|| thread::spawn(move || crate::plugin_controls::controls_followed(&state, &[]).map(|news| news.to_string())));
    let settled_before = open.times_asked("settle");

    crate::plugin_tracks::settled_in(&open.state).expect("the windows settle for the save");

    assert_eq!(open.times_asked("settle"), settled_before + 1, "the plugin out being read was settled once it was back");
    assert!(reading.join().expect("the read ran").is_ok());
}

#[test]
fn while_a_slow_instruments_window_opens_an_edit_play_and_a_seek_go_through_at_once() {
    let open = opened("window", on_the_instrument).slow_to("open-window");
    let track = open.state.session.lock().unwrap().project().tracks()[0].id;

    let (others, opened) = every_other_command_while(&open, move |state| {
        crate::lent_helpers::window_opened(&*state.plugins, crate::what_helpers_share::HelperAt::Instrument(track), "Keys")?.map(|()| String::new()).map_err(|error| error.to_string())
    });

    went_through_at_once(&others);
    assert!(opened.is_ok(), "{opened:?}");
}

const WELL_BEFORE_SETTLING_GIVES_UP: Duration = Duration::from_millis(250);

#[test]
fn while_a_slow_plugin_window_is_settled_before_an_edit_play_and_a_seek_go_through_at_once() {
    let open = opened("settle", on_the_instrument).slow_to("settle");
    let state = Arc::clone(&open.state);
    let settling = open.while_the_stand_in_is_asked(|| thread::spawn(move || a_page_edit(&state)));

    let others = [play_or_stop_took(&open.state), took(|| sought(&open.state, 0)), play_or_stop_took(&open.state)];

    assert!(!settling.is_finished(), "the stand-in was still settling while the others went through");
    assert!(others.iter().all(|took| *took < WELL_BEFORE_SETTLING_GIVES_UP), "Play, a seek and Stop took {others:?}");
    settling.join().expect("the edit ran").expect("the edit is taken once settling gives up");
}

const SET_STATE_ASKED: &str = "set-state";

#[derive(Clone, Copy)]
enum Place {
    Instrument,
    TrackEffect,
    BusEffect,
    MasterEffect,
}

fn slow_at(state: Vec<u8>) -> PluginRef {
    PluginRef { state, ..slow() }
}

fn strip_of(place: Place, project: &Project) -> StripKey {
    match place {
        Place::Instrument | Place::TrackEffect => StripKey::Track(project.tracks()[0].id),
        Place::BusEffect => StripKey::Bus(project.buses()[0].id),
        Place::MasterEffect => StripKey::Master,
    }
}

fn put_on(place: Place) -> impl FnOnce(&mut Project) {
    move |project| {
        if matches!(place, Place::BusEffect) {
            project.apply(Command::AddBus { name: "Room".to_string() }).expect("the bus is added");
        }
        let command = match place {
            Place::Instrument => Command::SetTrackInstrument { track: project.tracks()[0].id, instrument: Some(slow()) },
            _ => Command::AddEffect { strip: strip_of(place, project), effect: slow() },
        };
        project.apply(command).expect("the plugin goes on");
    }
}

fn given(place: Place, project: &Project, state: Vec<u8>) -> Command {
    match place {
        Place::Instrument => Command::SetTrackInstrument { track: project.tracks()[0].id, instrument: Some(slow_at(state)) },
        _ => Command::SetEffect { strip: strip_of(place, project), place: 0, effect: slow_at(state) },
    }
}

fn state_at(place: Place, open: &Open) -> Vec<u8> {
    let session = open.state.session.lock().unwrap();
    let project = session.project();
    match place {
        Place::Instrument => project.tracks()[0].instrument.as_ref().expect("the instrument is there").state.clone(),
        _ => project.strip(strip_of(place, project)).expect("the strip is there").effects[0].state.clone(),
    }
}

fn edited(state: &AppState, command: impl FnOnce(&Project) -> Command) -> Result<(), String> {
    let edit = |session: &mut Session| {
        let command = command(session.project());
        session.edit(vec![command]).map(|_| Vec::new())
    };
    change_with_the_windows_settled(state, edit).map(drop)
}

fn undone(state: &AppState) -> Result<String, String> {
    crate::change(state, |session| Ok(session.undo()?.unwrap_or_default())).map(|_| String::new())
}

fn redone(state: &AppState) -> Result<String, String> {
    crate::change(state, |session| Ok(session.redo()?.unwrap_or_default())).map(|_| String::new())
}

fn opened_with_a_state_to_undo(test: &str, place: Place) -> Open {
    let open = opened_with(test, put_on(place));
    edited(&open.state, |project| given(place, project, vec![2])).expect("the plugin is given another state");
    open.slow_to(SET_STATE_ASKED)
}

fn states_asked(open: &Open) -> Vec<String> {
    std::fs::read_to_string(&open.asked).unwrap_or_default().lines().filter(|line| line.starts_with(SET_STATE_ASKED)).map(str::to_string).collect()
}

fn the_last_state_asked(open: &Open) -> Option<String> {
    states_asked(open).pop()
}

fn while_an_undo_gives_back_its_state_at(place: Place, test: &str) {
    let open = opened_with_a_state_to_undo(test, place);

    let (others, undo) = every_other_command_while(&open, |state| undone(&state));

    went_through_at_once(&others);
    assert!(undo.is_ok(), "{undo:?}");
    assert_eq!(state_at(place, &open), vec![1], "the undo is taken");
    assert_eq!(the_last_state_asked(&open).as_deref(), Some("set-state 01"), "the plugin was given the state the undo wants");
}

#[test]
fn while_an_undo_gives_a_slow_instrument_back_its_state_an_edit_play_and_a_seek_go_through_at_once() {
    while_an_undo_gives_back_its_state_at(Place::Instrument, "restate-instrument");
}

#[test]
fn while_an_undo_gives_a_slow_track_effect_back_its_state_an_edit_play_and_a_seek_go_through_at_once() {
    while_an_undo_gives_back_its_state_at(Place::TrackEffect, "restate-track-effect");
}

#[test]
fn while_an_undo_gives_a_slow_bus_effect_back_its_state_an_edit_play_and_a_seek_go_through_at_once() {
    while_an_undo_gives_back_its_state_at(Place::BusEffect, "restate-bus-effect");
}

#[test]
fn while_an_undo_gives_a_slow_master_effect_back_its_state_an_edit_play_and_a_seek_go_through_at_once() {
    while_an_undo_gives_back_its_state_at(Place::MasterEffect, "restate-master-effect");
}

fn undoing_in_the_background(open: &Open) -> thread::JoinHandle<Result<String, String>> {
    let state = Arc::clone(&open.state);
    open.while_the_stand_in_is_asked(|| thread::spawn(move || undone(&state)))
}

#[test]
fn a_redo_made_while_the_undos_state_is_still_being_given_wins_with_no_restart() {
    let open = opened_with_a_state_to_undo("restate-last-wins", Place::Instrument);
    let loads = open.times_asked("load");
    let undoing = undoing_in_the_background(&open);

    let redo = took(|| redone(&open.state).map(drop));
    undoing.join().expect("the undo ran").expect("the undo is taken");

    assert!(redo < AT_ONCE_ON_A_BUSY_MACHINE, "the redo took {redo:?}");
    assert_eq!(state_at(Place::Instrument, &open), vec![2]);
    assert_eq!(the_last_state_asked(&open).as_deref(), Some("set-state 02"), "the plugin ends with the state the redo wants");
    assert_eq!(open.times_asked("load"), loads, "the plugin was not restarted");
}

#[test]
fn a_plugin_taken_off_while_its_state_is_still_being_given_is_dropped_and_asked_nothing_more() {
    let open = opened_with_a_state_to_undo("restate-taken-off", Place::Instrument);
    let loads = open.times_asked("load");
    let undoing = undoing_in_the_background(&open);
    let asked = states_asked(&open).len();

    let taken_off = took(|| edited(&open.state, |project| Command::SetTrackInstrument { track: project.tracks()[0].id, instrument: None }));
    undoing.join().expect("the undo ran").expect("the undo is taken");

    assert!(taken_off < AT_ONCE_ON_A_BUSY_MACHINE, "taking the plugin off took {taken_off:?}");
    assert_eq!(states_asked(&open).len(), asked, "no other state was asked of it");
    assert_eq!(open.times_asked("load"), loads, "nothing was started in its place");
    assert!(!open.state.plugins.lock().unwrap().any_lent(), "nothing is left out on loan");
}

#[test]
fn a_project_opened_while_a_state_is_still_being_given_starts_its_own_plugin_and_never_receives_that_state() {
    let open = opened_with_a_state_to_undo("restate-another-project", Place::Instrument);
    let undoing = undoing_in_the_background(&open);
    let loads = open.times_asked("load");
    let asked = states_asked(&open).len();
    let mut another = Project::empty_with_track_named("Keys", TimeSignature::new(4, 4));
    another.apply(Command::SetTrackInstrument { track: another.tracks()[0].id, instrument: Some(slow_at(Vec::new())) }).expect("the plugin goes on");

    let opening = took(|| crate::replace_session(&open.state, Session::new(another), None, AudioPool::new(RATE)).map(drop));
    undoing.join().expect("the undo ran").expect("the undo answers");

    assert!(opening < AT_ONCE_ON_A_BUSY_MACHINE, "the open took {opening:?}");
    assert_eq!(open.times_asked("load"), loads + 1, "the new project's plugin was started afresh");
    assert_eq!(states_asked(&open).len(), asked, "no state was asked of the new project's plugin");
    assert_eq!(state_at(Place::Instrument, &open), Vec::<u8>::new(), "the new project keeps its own state");
}

#[test]
fn a_save_asked_while_a_state_is_still_being_given_waits_for_it_and_settles_its_window_too() {
    let open = opened_with_a_state_to_undo("restate-save", Place::Instrument);
    let undoing = undoing_in_the_background(&open);
    let settled_before = open.times_asked("settle");

    crate::plugin_tracks::settled_in(&open.state).expect("the windows settle for the save");

    assert_eq!(open.times_asked("settle"), settled_before + 1, "the plugin out being given its state was settled once it was back");
    undoing.join().expect("the undo ran").expect("the undo is taken");
}

#[test]
fn a_state_the_plugin_refuses_starts_it_again_with_that_state() {
    let open = opened_with("restate-refused", put_on(Place::Instrument));
    let loads = open.times_asked("load");

    edited(&open.state, |project| given(Place::Instrument, project, vec![0xee])).expect("the plugin is given a state it refuses once");

    assert_eq!(open.times_asked("load"), loads + 1, "the plugin was started again");
    assert_eq!(the_last_state_asked(&open).as_deref(), Some("set-state ee"), "it started with the project's state");
    assert!(open.state.plugins.lock().unwrap().missing().is_empty(), "it is running");
}
