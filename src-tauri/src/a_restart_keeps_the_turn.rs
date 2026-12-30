use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use saw_core::{Command, PluginRef, Project, Session, TimeSignature, TrackId};
use saw_engine::{AudioPool, AudioProcessor};
use saw_plugin_host::{Deadline, Edited, Reply, Request, Unasked, reply_line, unasked_line};

use crate::plugin_helpers::{HelperStart, PLUGINS_START_WITHIN, PluginHelpers, edits_into};
use crate::testing::app_state_on_an_engine;
use crate::{AppState, play_session, session_taken_now};

const RATE: u32 = 48_000;
const TURNS: &str = "stand-in:turns-as-told";
const LONG_ENOUGH_FOR_A_BUSY_MACHINE: Duration = Duration::from_secs(5);
const ANOTHER_LATENCY: u32 = 64;
const AS_SAVED: u8 = 0;
const TURNED_ONCE: u8 = 1;
const TURNED_TWICE: u8 = 2;

struct Open {
    state: AppState,
    _processor: AudioProcessor,
    track: TrackId,
    next_turn: PathBuf,
}

fn a_helper_that_turns_as_told(folder: &Path) -> (PathBuf, PathBuf) {
    std::fs::create_dir_all(folder).expect("the scratch folder is made");
    let program = folder.join("stand-in-helper");
    let next_turn = folder.join("next-turn");
    let script = format!(
        "#!/bin/sh\necho '{ready}'\nwhile read request rest; do\n  case \"$request\" in\n    load) echo '{}' ;;\n    report) echo '{}' ;;\n    set-state) echo '{}' ;;\n    settle) cat '{turn}'; : > '{turn}'; echo '{}' ;;\n    *) echo '{}' ;;\n  esac\ndone\n",
        reply_line(&Reply::Loaded),
        reply_line(&Reply::Report { latency_frames: 0, tail_frames: 0 }),
        reply_line(&Reply::StateSet),
        reply_line(&Reply::Settled),
        reply_line(&Reply::Refused { reason: "the stand-in answers only load, report, set-state and settle".to_string() }),
        ready = saw_plugin_host::link::ready_line(),
        turn = next_turn.display(),
    );
    std::fs::write(&program, script).expect("the stand-in is written");
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("the stand-in can run");
    (program, next_turn)
}

fn turning(state: u8) -> PluginRef {
    PluginRef { id: TURNS.to_string(), state: vec![state] }
}

fn opened(test: &str) -> Open {
    let (program, next_turn) = a_helper_that_turns_as_told(&saw_test_folders::scratch(&format!("restart-keeps-the-turn-{test}")));
    let mut project = Project::empty_with_track_named("Keys", TimeSignature::new(4, 4));
    let track = project.tracks()[0].id;
    project.apply(Command::SetTrackInstrument { track, instrument: Some(turning(AS_SAVED)) }).expect("the stand-in goes on");
    let (state, processor) = app_state_on_an_engine(Session::new(Project::new(120.0, TimeSignature::new(4, 4))), RATE);
    let start = HelperStart { program, sample_rate: RATE, deadline: Deadline::Fixed(LONG_ENOUGH_FOR_A_BUSY_MACHINE), starts_within: PLUGINS_START_WITHIN };
    *state.plugins.lock().expect("the plugins") = PluginHelpers::new(start);
    crate::replace_session(&state, Session::new(project), None, AudioPool::new(RATE)).expect("the project opens");
    Open { state, _processor: processor, track, next_turn }
}

impl Open {
    fn turned_unheard(&self, to: u8) {
        let edited = Edited { latency_frames: ANOTHER_LATENCY, tail_frames: 0, state: vec![to] };
        std::fs::write(&self.next_turn, format!("{}\n", unasked_line(&Unasked::Edited(edited)))).expect("the stand-in is told its next turn");
        let mut plugins = self.state.plugins.lock().expect("the plugins");
        for mut lent in plugins.lent_to_settle() {
            lent.answered_within(&Request::Settle, LONG_ENOUGH_FOR_A_BUSY_MACHINE, |reply| matches!(reply, Reply::Settled).then_some(())).expect("the stand-in writes its turn ahead of its reply");
            let _given_back_with_its_turn_unread = plugins.controls_were_set(lent, Err(io::Error::other("only asked to settle")));
        }
    }

    fn instrument_in_the_session(&self) -> Option<PluginRef> {
        session_taken_now(&self.state.session).expect("the session").project().tracks().iter().find(|track| track.id == self.track).and_then(|track| track.instrument.clone())
    }
}

fn but_its_edition(view: &crate::ProjectView) -> serde_json::Value {
    let mut value = serde_json::to_value(view).expect("a view");
    let _each_view_counts_its_own_edition = value.as_object_mut().expect("a view is an object").remove("edition");
    value
}

#[test]
fn a_turn_still_unheard_when_its_plugin_restarts_is_in_the_session_once_the_hand_over_lets_it_go() {
    let open = opened("instrument");
    open.turned_unheard(TURNED_ONCE);
    let heard = open.state.plugins.lock().expect("the plugins").window_edits();
    assert_eq!(heard, vec![Command::SetTrackInstrument { track: open.track, instrument: Some(turning(TURNED_ONCE)) }], "the watcher hears the first turn, whose latency asks for a restart");
    open.turned_unheard(TURNED_TWICE);

    let mut session = session_taken_now(&open.state.session).expect("the session");
    assert!(edits_into(&mut session, heard));
    drop(play_session(&open.state, session).expect("the session plays, restarting the stand-in"));

    assert_eq!(open.instrument_in_the_session(), Some(turning(TURNED_TWICE)));
    assert_eq!(open.state.plugins.lock().expect("the plugins").missing(), Vec::new(), "the new stand-in runs");
    let shown = crate::plugin_tracks::window_edits_looked_at(&open.state).expect("the watcher looks").expect("the page is shown the turn the hand-over took");
    let now = crate::ProjectView::of(&session_taken_now(&open.state.session).expect("the session"));
    assert_eq!(but_its_edition(&shown), but_its_edition(&now), "the view shown is of the session with the turn");
    assert!(crate::plugin_tracks::window_edits_looked_at(&open.state).expect("the watcher looks again").is_none(), "shown once");
}
