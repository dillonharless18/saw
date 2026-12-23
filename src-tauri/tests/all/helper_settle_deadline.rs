use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use saw_core::{Command, PluginRef, Project, Session, Sound, TimeSignature, TrackId};
use saw_engine::create_engine;
use saw_lib::plugin_helpers::{A_HELPER_SETTLES_WITHIN, HelperStart, PLUGINS_START_WITHIN, PluginHelpers, the_windows_settled_into};
use saw_plugin_host::{Deadline, Edited, Unasked, Reply, unasked_line, reply_line};

use crate::common::{LONG_ENOUGH_FOR_A_BUSY_MACHINE, SAMPLE_RATE};

const THE_ID: &str = "stand-in:slow-to-settle";
const SETTLES_AFTER: &str = "0.2";
const SLACK_ON_A_BUSY_MACHINE: Duration = Duration::from_secs(2);
const MORE_TRACKS_THAN_THE_TIME_ALLOWS: usize = 12;
const HELPERS: usize = 2 * MORE_TRACKS_THAN_THE_TIME_ALLOWS;
const SETTLED_STATE: [u8; 1] = [7];

struct StandIn {
    folder: PathBuf,
    program: PathBuf,
}

impl Drop for StandIn {
    fn drop(&mut self) {
        let _a_folder_already_gone_needs_no_removing = std::fs::remove_dir_all(&self.folder);
    }
}

fn a_helper_slow_to_settle(test: &str) -> StandIn {
    let folder = std::env::temp_dir().join(format!("saw-settle-deadline-{}-{test}", std::process::id()));
    let _a_folder_left_by_an_earlier_run = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("the scratch folder is made");
    let program = folder.join("stand-in-helper");
    let refused = reply_line(&Reply::Refused { reason: "the stand-in answers only load, report and settle".to_string() });
    let script = format!(
        "#!/bin/sh\necho '{ready}'\nwhile read request rest; do\n  case \"$request\" in\n    load) echo '{}' ;;\n    report) echo '{}' ;;\n    settle) sleep {SETTLES_AFTER} >/dev/null 2>&1; echo '{}'; echo '{}' ;;\n    *) echo '{refused}' ;;\n  esac\ndone\n",
        reply_line(&Reply::Loaded),
        reply_line(&Reply::Report { latency_frames: 0, tail_frames: 0 }),
        unasked_line(&Unasked::Edited(Edited { latency_frames: 0, tail_frames: 0, state: SETTLED_STATE.to_vec() })),
        reply_line(&Reply::Settled),
        ready = saw_plugin_host::link::ready_line(),
    );
    std::fs::write(&program, script).expect("the stand-in is written");
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("the stand-in can run");
    StandIn { folder, program }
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
fn many_helpers_slow_to_settle_are_asked_at_once_so_every_one_settles_in_the_time_of_one() {
    let settles_after = Duration::from_secs_f32(SETTLES_AFTER.parse().expect("seconds"));
    assert!(settles_after < A_HELPER_SETTLES_WITHIN, "each helper answers within its own time");
    assert!(settles_after * HELPERS as u32 > A_HELPER_SETTLES_WITHIN + SLACK_ON_A_BUSY_MACHINE, "settling every helper in turn takes longer than the test allows");
    let stand_in = a_helper_slow_to_settle("many");
    let mut session = session_with_an_instrument_and_an_effect_on(MORE_TRACKS_THAN_THE_TIME_ALLOWS);
    let start = HelperStart { program: stand_in.program.clone(), sample_rate: SAMPLE_RATE, deadline: Deadline::Fixed(LONG_ENOUGH_FOR_A_BUSY_MACHINE), starts_within: PLUGINS_START_WITHIN };
    let (mut engine, _processor) = create_engine(SAMPLE_RATE);
    let mut helpers = PluginHelpers::new(start);
    helpers.follow(session.project(), &mut engine);
    assert_eq!((helpers.missing(), helpers.missing_effects()), (Vec::new(), Vec::new()), "every stand-in started");

    let began = Instant::now();
    the_windows_settled_into(&mut session, &mut helpers);
    let took = began.elapsed();

    assert_eq!(the_states_of(&session), vec![SETTLED_STATE.to_vec(); HELPERS], "every helper settled, the last as well as the first");
    assert!(took < A_HELPER_SETTLES_WITHIN + SLACK_ON_A_BUSY_MACHINE, "settling took {took:?}");
}
