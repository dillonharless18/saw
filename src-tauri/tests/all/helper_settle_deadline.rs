use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use saw_core::{Command, PluginRef, Project, Session, Sound, TimeSignature, TrackId};
use saw_engine::create_engine;
use saw_lib::plugin_helpers::{A_HELPER_SETTLES_WITHIN, HelperStart, PLUGINS_START_WITHIN, PluginHelpers, the_windows_settled_into};
use saw_plugin_host::{Deadline, Edited, Unasked, Reply, unasked_line, reply_line};

use crate::common::{LONG_ENOUGH_FOR_A_BUSY_MACHINE, SAMPLE_RATE};

const THE_ID: &str = "stand-in:settles-once-all-are-asked";
const SLACK_ON_A_BUSY_MACHINE: Duration = Duration::from_secs(2);
const GIVES_UP_AFTER_SECONDS: u64 = 10;
const TRACKS: usize = 12;
const HELPERS: usize = 2 * TRACKS;
const SETTLED_STATE: [u8; 1] = [7];

struct StandIn {
    program: PathBuf,
}

fn a_helper_that_settles_once_every_one_is_asked(test: &str) -> StandIn {
    let folder = saw_test_folders::scratch(&format!("settle-deadline-{test}"));
    std::fs::create_dir_all(&folder).expect("the scratch folder is made");
    let program = folder.join("stand-in-helper");
    let asked = folder.join("asked");
    std::fs::write(&asked, "").expect("no stand-in is asked yet");
    let refused = reply_line(&Reply::Refused { reason: "the stand-in answers only load, report and settle".to_string() });
    let script = format!(
        "#!/bin/bash\necho '{ready}'\nwhile read request rest; do\n  case \"$request\" in\n    load) echo '{}' ;;\n    report) echo '{}' ;;\n    settle) SECONDS=0; echo asked >> '{asked}'; n=0; while [ $n -lt {HELPERS} ] && [ $SECONDS -lt {GIVES_UP_AFTER_SECONDS} ]; do n=0; while read line; do n=$((n + 1)); done < '{asked}'; done; echo '{}'; echo '{}' ;;\n    *) echo '{refused}' ;;\n  esac\ndone\n",
        reply_line(&Reply::Loaded),
        reply_line(&Reply::Report { latency_frames: 0, tail_frames: 0 }),
        unasked_line(&Unasked::Edited(Edited { latency_frames: 0, tail_frames: 0, state: SETTLED_STATE.to_vec() })),
        reply_line(&Reply::Settled),
        ready = saw_plugin_host::link::ready_line(),
        asked = asked.display(),
    );
    std::fs::write(&program, script).expect("the stand-in is written");
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("the stand-in can run");
    StandIn { program }
}

fn session_with_an_instrument_and_an_effect_on(count: usize) -> Session {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let tracks: Vec<TrackId> = (0..count).map(|index| project.add_track_playing(&format!("Track {index}"), Sound::Synth)).collect();
    let plugin = PluginRef { id: THE_ID.to_string(), state: Vec::new() };
    let mut session = Session::new(project);
    let plugins = tracks.iter().flat_map(|&track| [Command::SetTrackInstrument { track, instrument: Some(plugin.clone()) }, Command::AddEffect { strip: saw_core::StripKey::Track(track), effect: plugin.clone() }]);
    session.edit(plugins.collect()).expect("the plugins are set");
    session
}

fn the_states_of(session: &Session) -> Vec<Vec<u8>> {
    let tracks = session.project().tracks();
    let instruments = tracks.iter().filter_map(|track| track.instrument.as_ref());
    instruments.chain(tracks.iter().flat_map(|track| &track.strip.effects)).map(|plugin| plugin.state.clone()).collect()
}

#[test]
fn many_helpers_that_settle_only_once_every_one_is_asked_are_asked_at_once_so_every_one_settles_in_the_time_of_one() {
    let stand_in = a_helper_that_settles_once_every_one_is_asked("many");
    let mut session = session_with_an_instrument_and_an_effect_on(TRACKS);
    let start = HelperStart { program: stand_in.program.clone(), sample_rate: SAMPLE_RATE, deadline: Deadline::Fixed(LONG_ENOUGH_FOR_A_BUSY_MACHINE), starts_within: PLUGINS_START_WITHIN };
    let (mut engine, _processor) = create_engine(SAMPLE_RATE);
    let mut helpers = PluginHelpers::new(start);
    let starting = Instant::now();
    let _nothing_ran_before = helpers.follow(session.project(), &mut engine);
    let started_in = starting.elapsed();
    assert_eq!((helpers.missing(), helpers.missing_effects()), (Vec::new(), Vec::new()), "every stand-in started (the starts took {started_in:?})");

    let began = Instant::now();
    the_windows_settled_into(&mut session, &mut helpers);
    let took = began.elapsed();

    let unsettled = not_settled(&the_states_of(&session));
    assert!(unsettled.is_empty(), "helpers {unsettled:?} of {HELPERS} did not settle within {A_HELPER_SETTLES_WITHIN:?} of being asked; settling took {took:?}, the starts {started_in:?}");
    assert!(took < A_HELPER_SETTLES_WITHIN + SLACK_ON_A_BUSY_MACHINE, "every helper settled, but settling took {took:?}, past {:?}", A_HELPER_SETTLES_WITHIN + SLACK_ON_A_BUSY_MACHINE);
}

fn not_settled(states: &[Vec<u8>]) -> Vec<usize> {
    let missing = HELPERS.saturating_sub(states.len());
    states.iter().enumerate().filter(|(_, state)| state.as_slice() != SETTLED_STATE).map(|(helper, _)| helper).chain(states.len()..states.len() + missing).collect()
}
