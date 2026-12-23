use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use saw_core::{Command, PluginRef, Project, Session, Sound, TimeSignature, StripKey, TrackId};
use saw_engine::{EngineHandle, create_engine};
use saw_lib::plugin_helpers::{HelperStart, PluginHelpers, StartsWithin};
use saw_plugin_host::{Deadline, Reply, reply_line};

use crate::common::{LONG_ENOUGH_FOR_A_BUSY_MACHINE, SAMPLE_RATE};

const A_PLUGIN: Duration = Duration::from_secs(2);
const ALL_AT_ONCE: Duration = Duration::from_secs(4);
const SLACK_ON_A_BUSY_MACHINE: Duration = Duration::from_secs(2);
const A_RESTATE_THEN_A_FRESH_START: Duration = A_PLUGIN.saturating_mul(2);
const GIVEN_UP_ON_BY_NOW: Duration = Duration::from_secs(20);
const A_SAVED_STATE: [u8; 3] = [1, 2, 3];
const THE_ID: &str = "stand-in:never-takes-a-state";
const MANY_TRACKS: usize = 8;
const MORE_TRACKS_THAN_THE_TIME_ALLOWS: usize = 20;
const READY_AFTER_HALF_A_SECOND: &str = "0.5";
const LONGER_THAN_A_PLUGIN_HAS: &str = "2.5";

struct StandIn {
    folder: PathBuf,
    program: PathBuf,
}

impl Drop for StandIn {
    fn drop(&mut self) {
        let _a_folder_already_gone_needs_no_removing = std::fs::remove_dir_all(&self.folder);
    }
}

fn a_helper_that_never_takes_a_state(test: &str) -> StandIn {
    a_helper_ready_after_that_never_takes_a_state(test, "0")
}

fn a_helper_ready_after_that_never_takes_a_state(test: &str, seconds: &str) -> StandIn {
    a_stand_in(test, seconds, "")
}

fn a_helper_whose_load_takes(test: &str, seconds: &str) -> StandIn {
    a_stand_in(test, "0", &format!("sleep {seconds} </dev/null >/dev/null 2>&1; "))
}

fn a_stand_in(test: &str, seconds: &str, before_loading: &str) -> StandIn {
    let folder = std::env::temp_dir().join(format!("saw-start-deadline-{}-{test}", std::process::id()));
    let _a_folder_left_by_an_earlier_run = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("the scratch folder is made");
    let program = folder.join("stand-in-helper");
    let refused = reply_line(&Reply::Refused { reason: "the stand-in answers only load and report".to_string() });
    let script = format!(
        "#!/bin/sh\nsleep {seconds}\necho '{ready}'\nwhile read request rest; do\n  case \"$request\" in\n    load) {before_loading}echo '{}' ;;\n    report) echo '{}' ;;\n    set-state) exec sleep 600 ;;\n    *) echo '{refused}' ;;\n  esac\ndone\n",
        reply_line(&Reply::Loaded),
        reply_line(&Reply::Report { latency_frames: 0, tail_frames: 0 }),
        ready = saw_plugin_host::link::ready_line(),
    );
    std::fs::write(&program, script).expect("the stand-in is written");
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("the stand-in can run");
    StandIn { folder, program }
}

const GIVEN_UP_ON_WITHIN: StartsWithin = StartsWithin { a_plugin: A_PLUGIN, all_at_once: ALL_AT_ONCE };
const STARTED_ON_A_BUSY_MACHINE_WITHIN: StartsWithin = StartsWithin { a_plugin: LONG_ENOUGH_FOR_A_BUSY_MACHINE, all_at_once: LONG_ENOUGH_FOR_A_BUSY_MACHINE };
const RESTARTED_ON_A_BUSY_MACHINE_AND_GIVEN_UP_ON_WITHIN: StartsWithin = StartsWithin { a_plugin: A_PLUGIN, all_at_once: LONG_ENOUGH_FOR_A_BUSY_MACHINE };

fn helpers_starting(stand_in: &StandIn) -> PluginHelpers {
    helpers_starting_within(stand_in, GIVEN_UP_ON_WITHIN)
}

fn helpers_starting_within(stand_in: &StandIn, starts_within: StartsWithin) -> PluginHelpers {
    PluginHelpers::new(HelperStart { program: stand_in.program.clone(), sample_rate: SAMPLE_RATE, deadline: Deadline::Fixed(LONG_ENOUGH_FOR_A_BUSY_MACHINE), starts_within })
}

fn with_state() -> PluginRef {
    PluginRef { id: THE_ID.to_string(), state: A_SAVED_STATE.to_vec() }
}

fn without_state() -> PluginRef {
    PluginRef { id: THE_ID.to_string(), state: Vec::new() }
}

fn edited(project: Project, commands: Vec<Command>) -> Project {
    let mut session = Session::new(project);
    session.edit(commands).expect("the edit is taken");
    session.project().clone()
}

fn tracks(count: usize) -> (Project, Vec<TrackId>) {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let tracks = (0..count).map(|index| project.add_track_playing(&format!("Track {index}"), Sound::Synth)).collect();
    (project, tracks)
}

struct Followed {
    helpers: PluginHelpers,
    engine: EngineHandle,
    took: Duration,
}

fn followed_on_its_own_thread(mut helpers: PluginHelpers, mut engine: EngineHandle, project: Project) -> Followed {
    let (done, finished) = mpsc::channel();
    thread::spawn(move || {
        let began = Instant::now();
        helpers.follow(&project, &mut engine);
        let _the_test_may_have_given_up = done.send(Followed { took: began.elapsed(), helpers, engine });
    });
    finished.recv_timeout(GIVEN_UP_ON_BY_NOW).unwrap_or_else(|_| panic!("starting the plugins was still waiting after {GIVEN_UP_ON_BY_NOW:?}"))
}

fn restarted_on_its_own_thread(mut helpers: PluginHelpers, mut engine: EngineHandle, project: Project, strip: StripKey) -> Followed {
    let (done, finished) = mpsc::channel();
    thread::spawn(move || {
        let began = Instant::now();
        helpers.restart(&project, strip, &mut engine);
        let _the_test_may_have_given_up = done.send(Followed { took: began.elapsed(), helpers, engine });
    });
    finished.recv_timeout(GIVEN_UP_ON_BY_NOW).unwrap_or_else(|_| panic!("restarting the plugin was still waiting after {GIVEN_UP_ON_BY_NOW:?}"))
}

fn followed(helpers: PluginHelpers, project: Project) -> Followed {
    let (engine, _processor) = create_engine(SAMPLE_RATE);
    followed_on_its_own_thread(helpers, engine, project)
}

fn running_even_on_a_busy_machine(helpers: PluginHelpers, project: Project, strip: StripKey) -> Followed {
    let opened = followed(helpers, project.clone());
    if opened.helpers.missing().is_empty() && opened.helpers.missing_effects().is_empty() {
        return opened;
    }
    restarted_on_its_own_thread(opened.helpers, opened.engine, project, strip)
}

#[test]
fn an_instrument_that_never_takes_its_saved_state_is_given_up_on_within_its_time_and_counts_as_not_started() {
    let (project, tracks) = tracks(1);
    let project = edited(project, vec![Command::SetTrackInstrument { track: tracks[0], instrument: Some(with_state()) }]);

    let stand_in = a_helper_that_never_takes_a_state("instrument");
    let opened = followed(helpers_starting(&stand_in), project.clone());

    assert!(opened.took < A_PLUGIN + SLACK_ON_A_BUSY_MACHINE, "given up on after {:?}", opened.took);
    assert_eq!(opened.helpers.missing(), tracks);
    let again = followed_on_its_own_thread(opened.helpers, opened.engine, project);
    assert!(again.took < SLACK_ON_A_BUSY_MACHINE, "a plugin already given up on is not waited for again: {:?}", again.took);
}

#[test]
fn an_effect_that_never_takes_its_saved_state_is_given_up_on_within_its_time_and_counts_as_not_started() {
    let (project, tracks) = tracks(1);
    let project = edited(project, vec![Command::AddEffect { strip: StripKey::Track(tracks[0]), effect: with_state() }]);

    let stand_in = a_helper_that_never_takes_a_state("effect");
    let opened = followed(helpers_starting(&stand_in), project);

    assert!(opened.took < A_PLUGIN + SLACK_ON_A_BUSY_MACHINE, "given up on after {:?}", opened.took);
    assert_eq!(opened.helpers.missing_effects(), vec![(StripKey::Track(tracks[0]), 0)]);
}

#[test]
fn many_plugins_that_never_take_their_states_are_given_up_on_within_the_time_for_all_of_them_at_once() {
    let (project, tracks) = tracks(MANY_TRACKS);
    let plugins = tracks.iter().flat_map(|&track| [Command::SetTrackInstrument { track, instrument: Some(with_state()) }, Command::AddEffect { strip: StripKey::Track(track), effect: with_state() }]);
    let project = edited(project, plugins.collect());

    let stand_in = a_helper_that_never_takes_a_state("many");
    let opened = followed(helpers_starting(&stand_in), project);

    assert!(opened.took < ALL_AT_ONCE + SLACK_ON_A_BUSY_MACHINE, "given up on after {:?}", opened.took);
    assert_eq!(opened.helpers.missing(), tracks);
    assert_eq!(opened.helpers.missing_effects(), tracks.iter().map(|&track| (StripKey::Track(track), 0)).collect::<Vec<_>>());
}

#[test]
fn a_running_instrument_that_never_takes_a_new_state_is_given_up_on_in_time_and_counts_as_not_started() {
    let (project, tracks) = tracks(1);
    let running = edited(project, vec![Command::SetTrackInstrument { track: tracks[0], instrument: Some(without_state()) }]);
    let stand_in = a_helper_that_never_takes_a_state("restate");
    let started = running_even_on_a_busy_machine(helpers_starting_within(&stand_in, RESTARTED_ON_A_BUSY_MACHINE_AND_GIVEN_UP_ON_WITHIN), running.clone(), StripKey::Track(tracks[0]));
    assert_eq!(started.helpers.missing(), Vec::<TrackId>::new(), "the stand-in starts with no state to take");

    let restated = edited(running, vec![Command::SetTrackInstrument { track: tracks[0], instrument: Some(with_state()) }]);
    let followed = followed_on_its_own_thread(started.helpers, started.engine, restated);

    assert!(followed.took < A_RESTATE_THEN_A_FRESH_START + SLACK_ON_A_BUSY_MACHINE, "given up on after {:?}", followed.took);
    assert_eq!(followed.helpers.missing(), tracks);
}

#[test]
fn a_running_effect_that_never_takes_a_new_state_is_given_up_on_in_time_and_counts_as_not_started() {
    let (project, tracks) = tracks(1);
    let running = edited(project, vec![Command::AddEffect { strip: StripKey::Track(tracks[0]), effect: without_state() }]);
    let stand_in = a_helper_that_never_takes_a_state("effect-restate");
    let started = running_even_on_a_busy_machine(helpers_starting_within(&stand_in, RESTARTED_ON_A_BUSY_MACHINE_AND_GIVEN_UP_ON_WITHIN), running.clone(), StripKey::Track(tracks[0]));
    assert_eq!(started.helpers.missing_effects(), Vec::<(StripKey, usize)>::new(), "the stand-in starts with no state to take");

    let restated = edited(running, vec![Command::SetEffect { strip: StripKey::Track(tracks[0]), place: 0, effect: with_state() }]);
    let followed = followed_on_its_own_thread(started.helpers, started.engine, restated);

    assert!(followed.took < A_RESTATE_THEN_A_FRESH_START + SLACK_ON_A_BUSY_MACHINE, "given up on after {:?}", followed.took);
    assert_eq!(followed.helpers.missing_effects(), vec![(StripKey::Track(tracks[0]), 0)]);
}

#[test]
fn once_the_time_for_all_at_once_is_spent_the_plugins_left_are_not_started_at_all() {
    let (project, tracks) = tracks(MORE_TRACKS_THAN_THE_TIME_ALLOWS);
    let project = edited(project, tracks.iter().map(|&track| Command::SetTrackInstrument { track, instrument: Some(with_state()) }).collect());
    let stand_in = a_helper_ready_after_that_never_takes_a_state("spent", READY_AFTER_HALF_A_SECOND);

    let opened = followed(helpers_starting(&stand_in), project);

    assert!(opened.took < ALL_AT_ONCE + SLACK_ON_A_BUSY_MACHINE, "given up on after {:?}", opened.took);
    assert_eq!(opened.helpers.missing(), tracks);
}

#[test]
fn an_instrument_whose_load_outlasts_its_time_is_given_up_on_and_counts_as_not_started() {
    let (project, tracks) = tracks(1);
    let project = edited(project, vec![Command::SetTrackInstrument { track: tracks[0], instrument: Some(without_state()) }]);
    let stand_in = a_helper_whose_load_takes("slow-load", LONGER_THAN_A_PLUGIN_HAS);

    let opened = followed(helpers_starting(&stand_in), project);

    assert!(opened.took < A_PLUGIN + SLACK_ON_A_BUSY_MACHINE, "given up on after {:?}", opened.took);
    assert_eq!(opened.helpers.missing(), tracks);
    assert_eq!(opened.helpers.slow_to_start(), tracks, "it is told apart from a plugin that is not there");
}

#[test]
fn a_restart_gives_a_plugin_slow_to_load_the_time_all_plugins_have_at_once_so_it_starts() {
    let (project, tracks) = tracks(1);
    let project = edited(project, vec![Command::SetTrackInstrument { track: tracks[0], instrument: Some(without_state()) }]);
    let stand_in = a_helper_whose_load_takes("slow-load-restart", LONGER_THAN_A_PLUGIN_HAS);
    let opened = followed(helpers_starting(&stand_in), project.clone());
    assert_eq!(opened.helpers.missing(), tracks);

    let restarted = restarted_on_its_own_thread(opened.helpers, opened.engine, project, StripKey::Track(tracks[0]));

    assert!(restarted.took < ALL_AT_ONCE + SLACK_ON_A_BUSY_MACHINE, "waited for {:?}", restarted.took);
    assert_eq!(restarted.helpers.missing(), Vec::<TrackId>::new());
    assert_eq!(restarted.helpers.slow_to_start(), Vec::<TrackId>::new());
}

#[test]
fn a_track_whose_plugin_is_being_started_is_listed_as_starting_until_it_is_handed_over() {
    let (project, tracks) = tracks(1);
    let project = edited(project, vec![Command::SetTrackInstrument { track: tracks[0], instrument: Some(without_state()) }]);
    let stand_in = a_helper_that_never_takes_a_state("starting");
    let mut helpers = helpers_starting_within(&stand_in, STARTED_ON_A_BUSY_MACHINE_WITHIN);
    let (mut engine, _processor) = create_engine(SAMPLE_RATE);

    let starts = helpers.planned(&project, &mut engine);
    assert_eq!(helpers.starting(), tracks);
    helpers.handed_over(&project, starts.started(), &mut engine);

    assert_eq!(helpers.starting(), Vec::<TrackId>::new());
    assert_eq!(helpers.missing(), Vec::<TrackId>::new());
}

#[test]
fn a_plugin_whose_helper_cannot_start_at_all_is_missing_but_not_slow_to_start() {
    let (project, tracks) = tracks(1);
    let project = edited(project, vec![Command::SetTrackInstrument { track: tracks[0], instrument: Some(without_state()) }]);
    let nowhere = StandIn { folder: std::env::temp_dir().join(format!("saw-start-deadline-{}-nowhere", std::process::id())), program: PathBuf::from("/no/such/saw-plugin-helper") };

    let opened = followed(helpers_starting(&nowhere), project);

    assert_eq!(opened.helpers.missing(), tracks);
    assert_eq!(opened.helpers.slow_to_start(), Vec::<TrackId>::new());
}

fn with_an_effect(effects: usize) -> (Project, StripKey) {
    let (project, tracks) = tracks(1);
    let strip = StripKey::Track(tracks[0]);
    (edited(project, (0..effects).map(|_| Command::AddEffect { strip, effect: without_state() }).collect()), strip)
}

#[test]
fn an_effect_whose_load_outlasts_its_time_is_given_up_on_and_told_apart_from_one_not_there() {
    let (project, strip) = with_an_effect(1);
    let stand_in = a_helper_whose_load_takes("slow-effect", LONGER_THAN_A_PLUGIN_HAS);

    let opened = followed(helpers_starting(&stand_in), project);

    assert!(opened.took < A_PLUGIN + SLACK_ON_A_BUSY_MACHINE, "given up on after {:?}", opened.took);
    assert_eq!(opened.helpers.missing_effects(), vec![(strip, 0)]);
    assert_eq!(opened.helpers.slow_effects(), vec![(strip, 0)]);
}

#[test]
fn a_restart_gives_an_effect_slow_to_load_the_time_all_plugins_have_at_once_so_it_starts() {
    let (project, strip) = with_an_effect(1);
    let stand_in = a_helper_whose_load_takes("slow-effect-restart", LONGER_THAN_A_PLUGIN_HAS);
    let opened = followed(helpers_starting(&stand_in), project.clone());
    assert_eq!(opened.helpers.slow_effects(), vec![(strip, 0)]);

    let restarted = restarted_on_its_own_thread(opened.helpers, opened.engine, project, strip);

    assert!(restarted.took < ALL_AT_ONCE + SLACK_ON_A_BUSY_MACHINE, "waited for {:?}", restarted.took);
    assert_eq!(restarted.helpers.missing_effects(), Vec::<(StripKey, usize)>::new());
    assert_eq!(restarted.helpers.slow_effects(), Vec::<(StripKey, usize)>::new());
}

#[test]
fn an_effect_whose_helper_cannot_start_at_all_is_missing_but_not_slow_to_start() {
    let (project, strip) = with_an_effect(1);
    let nowhere = StandIn { folder: std::env::temp_dir().join(format!("saw-start-deadline-{}-effect-nowhere", std::process::id())), program: PathBuf::from("/no/such/saw-plugin-helper") };

    let opened = followed(helpers_starting(&nowhere), project);

    assert_eq!(opened.helpers.missing_effects(), vec![(strip, 0)]);
    assert_eq!(opened.helpers.slow_effects(), Vec::<(StripKey, usize)>::new());
}

#[test]
fn the_effects_of_a_chain_being_started_are_listed_as_starting_until_it_is_handed_over() {
    let (project, strip) = with_an_effect(2);
    let stand_in = a_helper_that_never_takes_a_state("effects-starting");
    let mut helpers = helpers_starting_within(&stand_in, STARTED_ON_A_BUSY_MACHINE_WITHIN);
    let (mut engine, _processor) = create_engine(SAMPLE_RATE);

    let starts = helpers.planned(&project, &mut engine);
    assert_eq!(helpers.starting_effects(), vec![(strip, 0), (strip, 1)]);
    helpers.handed_over(&project, starts.started(), &mut engine);

    assert_eq!(helpers.starting_effects(), Vec::<(StripKey, usize)>::new());
    assert_eq!(helpers.missing_effects(), Vec::<(StripKey, usize)>::new());
}

#[test]
fn an_effect_added_to_a_running_chain_is_the_only_one_listed_as_starting() {
    let (project, strip) = with_an_effect(1);
    let stand_in = a_helper_that_never_takes_a_state("effect-added");
    let running = followed(helpers_starting_within(&stand_in, STARTED_ON_A_BUSY_MACHINE_WITHIN), project.clone());
    let (mut helpers, mut engine) = (running.helpers, running.engine);

    let added = edited(project, vec![Command::AddEffect { strip, effect: without_state() }]);
    let starts = helpers.planned(&added, &mut engine);

    assert_eq!(helpers.starting_effects(), vec![(strip, 1)], "the effect already playing is not said to be starting");
    helpers.handed_over(&added, starts.started(), &mut engine);
    assert_eq!(helpers.starting_effects(), Vec::<(StripKey, usize)>::new());
}
