use std::path::PathBuf;
use std::time::{Duration, Instant};

use saw_core::{Command, PluginRef, Project, Session, TrackId, storage};
use saw_engine::{EngineHandle, create_engine};
use saw_lib::plugin_helpers::{A_HELPER_SETTLES_WITHIN, A_WINDOW_OPENS_WITHIN, HelperStart, PluginHelpers, edits_into, with_the_windows_settled};
use saw_plugin_host::link::Helper;
use saw_plugin_host::fake::STUCK_WINDOW_TAKES;
use saw_plugin_host::{Deadline, Pressed, Reply, Request, WINDOWS_OUT_OF_SIGHT};

use crate::common::{SAMPLE_RATE, project_playing, the_helper};

const FAKE_KNOB: &str = "fake:knob";
const FAKE_TYPIST: &str = "fake:typist";
const AU_DELAY: &str = "au:aufx:dely:appl";
const DLS_MUSIC_DEVICE: &str = "au:aumu:dls :appl";
const FULL: [u8; 4] = 1.0f32.to_le_bytes();
const HALF: [u8; 4] = 0.5f32.to_le_bytes();
const QUARTER: [u8; 4] = 0.25f32.to_le_bytes();
const TITLE: &str = "Track";
const COPY: &str = "Track copy";
const LONG_ENOUGH_FOR_A_BUSY_MACHINE: Duration = Duration::from_secs(5);

fn duplicate(track: TrackId) -> Command {
    Command::DuplicateTrack { track, name: COPY.to_string() }
}

fn helper_start() -> HelperStart {
    HelperStart { program: the_helper().to_path_buf(), sample_rate: SAMPLE_RATE, deadline: Deadline::Fixed(LONG_ENOUGH_FOR_A_BUSY_MACHINE) }
}

struct Open {
    session: Session,
    track: TrackId,
    helpers: PluginHelpers,
    engine: EngineHandle,
}

fn a_saved_session_playing(state: &[u8]) -> (Session, TrackId) {
    a_saved_session_playing_through(FAKE_KNOB, state)
}

fn a_saved_session_playing_through(id: &str, state: &[u8]) -> (Session, TrackId) {
    let (project, track) = project_playing(Vec::new());
    let mut session = Session::new(project);
    let plugin = PluginRef { id: id.to_string(), state: state.to_vec() };
    session.edit(vec![Command::SetTrackInstrument { track, instrument: Some(plugin) }]).expect("the plugin is set");
    let point = session.save_point();
    session.mark_saved(point);
    (session, track)
}

fn followed(session: Session, track: TrackId) -> Open {
    let (mut engine, _processor) = create_engine(SAMPLE_RATE);
    let mut helpers = PluginHelpers::new(helper_start());
    helpers.follow(session.project(), &mut engine);
    Open { session, track, helpers, engine }
}

fn the_knob_playing(state: &[u8]) -> Open {
    let (session, track) = a_saved_session_playing(state);
    followed(session, track)
}

impl Open {
    fn plugin_state(&self) -> Vec<u8> {
        self.session.project().tracks().iter().find(|t| t.id == self.track).and_then(|t| t.instrument.clone()).expect("a plugin").state
    }

    fn helper_state(&mut self) -> Vec<u8> {
        self.helpers.state_of(self.track).expect("the helper answers")
    }

    fn window_turned(&mut self) {
        self.helpers.open_window(self.track, TITLE).expect("the window opens");
    }

    fn settled(&mut self) -> bool {
        let edits = self.helpers.settle();
        let taken = edits_into(&mut self.session, edits);
        self.helpers.follow(self.session.project(), &mut self.engine);
        taken
    }

    fn duplicated_unsettled(&mut self) -> TrackId {
        self.session.edit(vec![duplicate(self.track)]).expect("the track is duplicated");
        self.helpers.follow(self.session.project(), &mut self.engine);
        self.copy()
    }

    fn duplicated_as_the_window_shows(&mut self) -> TrackId {
        let track = self.track;
        with_the_windows_settled(&mut self.session, &mut self.helpers, |session| session.edit(vec![duplicate(track)])).expect("the track is duplicated");
        self.helpers.follow(self.session.project(), &mut self.engine);
        self.copy()
    }

    fn copy(&self) -> TrackId {
        self.session.project().tracks().iter().find(|t| t.name == COPY).expect("the copy").id
    }

    fn plugin_state_of(&self, track: TrackId) -> Vec<u8> {
        self.session.project().tracks().iter().find(|t| t.id == track).and_then(|t| t.instrument.clone()).expect("a plugin").state
    }

    fn undone(&mut self) {
        self.session.undo().expect("a step to undo");
        self.helpers.follow(self.session.project(), &mut self.engine);
    }
}

#[test]
fn a_change_in_a_plugins_window_reaches_the_project_by_itself() {
    let mut open = the_knob_playing(&FULL);
    open.window_turned();
    let until = Instant::now() + LONG_ENOUGH_FOR_A_BUSY_MACHINE;
    let mut edits = Vec::new();
    while edits.is_empty() && Instant::now() < until {
        edits = open.helpers.window_edits();
    }
    assert_eq!(edits, vec![Command::SetTrackInstrument { track: open.track, instrument: Some(PluginRef { id: FAKE_KNOB.to_string(), state: HALF.to_vec() }) }]);
}

#[test]
fn settling_after_a_change_in_the_window_marks_the_project_unsaved_with_the_new_state() {
    let mut open = the_knob_playing(&FULL);
    assert!(!open.session.has_unsaved_changes());
    open.window_turned();

    assert!(open.settled());

    assert!(open.session.has_unsaved_changes());
    assert_eq!(open.plugin_state(), HALF);
    assert_eq!(open.helper_state(), HALF, "the plugin was not restarted to take its own state");
}

#[test]
fn settling_with_no_change_in_the_window_leaves_the_project_saved() {
    let mut open = the_knob_playing(&FULL);
    assert!(!open.settled());
    assert!(!open.session.has_unsaved_changes());
}

#[test]
fn a_change_in_the_window_is_undone_in_one_step_and_the_running_plugin_is_given_its_state_back() {
    let mut open = the_knob_playing(&FULL);
    open.window_turned();
    open.settled();

    open.undone();

    assert_eq!(open.plugin_state(), FULL);
    assert_eq!(open.helper_state(), FULL);
    assert!(!open.session.has_unsaved_changes());
    assert!(!open.settled(), "giving the state back makes no new step");
    open.window_turned();
    open.settled();
    assert_eq!(open.plugin_state(), HALF, "the same running plugin, turned again from its state given back");
}

#[test]
fn a_track_duplicated_after_a_change_in_its_plugins_window_plays_the_copy_with_that_change() {
    let mut open = the_knob_playing(&FULL);
    open.window_turned();

    let copy = open.duplicated_as_the_window_shows();

    assert_eq!(open.plugin_state_of(copy), HALF);
    assert_eq!(open.helpers.state_of(copy).expect("the copy's helper answers"), HALF);
    assert_eq!(open.plugin_state(), HALF, "the original keeps the change too");
    open.undone();
    assert!(open.session.project().tracks().iter().all(|t| t.name != COPY), "one undo takes the copy away");
    assert_eq!(open.plugin_state(), HALF, "and leaves the change in the window");
}

#[test]
fn a_duplicate_with_the_windows_unsettled_copies_only_the_state_the_core_has_heard() {
    let mut open = the_knob_playing(&FULL);
    open.window_turned();

    let copy = open.duplicated_unsettled();

    assert_eq!(open.plugin_state_of(copy), FULL, "why duplicating settles the windows first");
}

fn a_folder(test: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("saw-plugin-windows-{}-{test}", std::process::id()));
    let _a_folder_not_there_needs_no_removing = std::fs::remove_dir_all(&folder);
    folder
}

#[test]
fn a_state_changed_in_the_window_is_saved_with_the_project_and_restored_on_reopening() {
    let mut open = the_knob_playing(&FULL);
    open.window_turned();
    open.settled();
    let folder = a_folder("saved");

    storage::save(&folder, open.session.project()).expect("the project is saved");
    drop(open);
    let reopened: Project = storage::open(&folder).expect("the project opens");
    let track = reopened.tracks()[0].id;
    let mut open = followed(Session::new(reopened), track);

    assert_eq!(open.plugin_state(), HALF);
    assert_eq!(open.helper_state(), HALF);
    open.window_turned();
    open.settled();
    assert_eq!(open.plugin_state(), QUARTER, "turned from the state it was reopened with");
    let _a_test_folder_left_behind_does_no_harm = std::fs::remove_dir_all(&folder);
}

fn audio_unit_out_of_sight(id: &str) -> Helper {
    unsafe { std::env::set_var(WINDOWS_OUT_OF_SIGHT, "1") };
    let (mut helper, _asker) = Helper::start(the_helper(), SAMPLE_RATE).expect("the helper starts");
    assert_eq!(helper.answer(&Request::Load { id: id.to_string() }).expect("an answer"), Reply::Loaded);
    helper
}

fn window_opened(helper: &mut Helper) -> Reply {
    helper.answer(&Request::OpenWindow { title: TITLE.to_string() }).expect("an answer")
}

#[test]
fn an_audio_units_own_window_opens_in_its_helper_and_opens_again() {
    let mut helper = audio_unit_out_of_sight(AU_DELAY);
    assert_eq!(window_opened(&mut helper), Reply::WindowOpened);
    assert_eq!(window_opened(&mut helper), Reply::WindowOpened);
    assert!(!helper.has_stopped());
}

#[test]
fn an_audio_unit_with_no_window_of_its_own_opens_in_apples_generic_one() {
    let mut helper = audio_unit_out_of_sight(DLS_MUSIC_DEVICE);
    assert_eq!(window_opened(&mut helper), Reply::WindowOpened);
    assert!(!helper.has_stopped());
}

#[test]
fn a_plugin_whose_window_hangs_holds_up_neither_its_opening_nor_a_save_for_long() {
    let (session, track) = a_saved_session_playing_through("fake:stuck", &FULL);
    let mut open = followed(session, track);

    let asked = Instant::now();
    let opened = open.helpers.open_window(open.track, TITLE);
    assert!(opened.is_err_and(|error| error.kind() == std::io::ErrorKind::TimedOut));
    assert!(asked.elapsed() < STUCK_WINDOW_TAKES, "given up on after {:?}", A_WINDOW_OPENS_WITHIN);

    let settling = Instant::now();
    assert!(!open.settled());
    assert!(settling.elapsed() < A_HELPER_SETTLES_WITHIN, "a helper still busy is skipped at once");

    std::thread::sleep(STUCK_WINDOW_TAKES);
    assert_eq!(open.helper_state(), FULL, "the helper is in step again once it has caught up");
}

fn pressed(key: &str, code: &str, meta: bool) -> Pressed {
    Pressed { key: key.to_string(), code: code.to_string(), meta, shift: false, alt: false, ctrl: false, repeat: false, typing: false }
}

#[test]
fn space_and_a_command_chord_in_a_plugins_window_come_back_to_saw_and_a_plain_letter_does_not() {
    let (session, track) = a_saved_session_playing_through(FAKE_TYPIST, &[]);
    let mut open = followed(session, track);
    open.window_turned();
    let until = Instant::now() + LONG_ENOUGH_FOR_A_BUSY_MACHINE;
    let mut keys = Vec::new();
    while keys.len() < 2 && Instant::now() < until {
        keys.extend(open.helpers.window_keys());
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(keys, vec![pressed(" ", "Space", false), pressed("s", "Unidentified", true)]);
}
