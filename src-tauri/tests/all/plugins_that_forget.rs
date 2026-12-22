use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use saw_core::{Command, PluginRef, Project, Session, StripKey, StripRunning, TrackId};
use saw_disk as disk;
use saw_engine::{EngineHandle, create_engine};
use saw_lib::plugin_helpers::{HelperStart, PLUGINS_START_WITHIN, PluginHelpers, edits_into};
use saw_plugin_host::fake::FORGOTTEN;
use saw_plugin_host::{Deadline, HOLDING_CHECKED_AFTER};

use crate::common::{SAMPLE_RATE, project_playing, the_fake_helper};

const FORGETFUL: &str = "fake:forgetful";
const FORGETFUL_TOLD: &str = "fake:forgetful-told";
const NEVER_HOLDS: &str = "fake:never-holds";
const SUNG: &[u8] = b"a sung part, with every word of its lyrics and every note";
const LONG_ENOUGH_FOR_A_BUSY_MACHINE: Duration = Duration::from_secs(5);
const A_POLL: Duration = Duration::from_millis(20);
const LONGER_THAN_A_STEPS_QUIET: Duration = Duration::from_secs(1);

fn sung(id: &str) -> PluginRef {
    PluginRef { id: id.to_string(), state: SUNG.to_vec() }
}

struct Open {
    session: Session,
    track: TrackId,
    helpers: PluginHelpers,
    engine: EngineHandle,
}

fn a_saved_song(edit: impl FnOnce(TrackId) -> Command) -> Open {
    let (project, track) = project_playing(Vec::new());
    let mut session = Session::new(project);
    session.edit(vec![edit(track)]).expect("the plugin is set");
    let point = session.save_point();
    session.mark_saved(point);
    let (mut engine, _processor) = create_engine(SAMPLE_RATE);
    let start = HelperStart { program: the_fake_helper().to_path_buf(), sample_rate: SAMPLE_RATE, deadline: Deadline::Fixed(LONG_ENOUGH_FOR_A_BUSY_MACHINE), starts_within: PLUGINS_START_WITHIN };
    let mut helpers = PluginHelpers::new(start);
    helpers.follow(session.project(), &mut engine);
    Open { session, track, helpers, engine }
}

fn a_saved_song_playing_through(id: &str) -> Open {
    a_saved_song(|track| Command::SetTrackInstrument { track, instrument: Some(sung(id)) })
}

impl Open {
    fn instrument(&self) -> Vec<u8> {
        self.session.project().tracks().iter().find(|t| t.id == self.track).and_then(|t| t.instrument.clone()).expect("a plugin").state
    }

    fn effects(&self) -> Vec<PluginRef> {
        self.session.project().tracks().iter().find(|t| t.id == self.track).expect("the track").strip.effects.clone()
    }

    fn until_the_plugin_forgot(&mut self) {
        let until = Instant::now() + LONG_ENOUGH_FOR_A_BUSY_MACHINE;
        while self.helpers.state_of(self.track).expect("the helper answers") != FORGOTTEN {
            assert!(Instant::now() < until, "the fake never forgot");
            thread::sleep(A_POLL);
        }
    }

    fn settled(&mut self) -> bool {
        let edits = self.helpers.settle();
        edits_into(&mut self.session, edits)
    }

    fn edits_polled_for(&mut self, how_long: Duration) -> Vec<Command> {
        let until = Instant::now() + how_long;
        let mut edits = Vec::new();
        while Instant::now() < until {
            edits.extend(self.helpers.window_edits());
            thread::sleep(A_POLL);
        }
        edits
    }

    fn notices_until_one(&mut self) -> Vec<String> {
        let until = Instant::now() + 2 * HOLDING_CHECKED_AFTER + LONG_ENOUGH_FOR_A_BUSY_MACHINE;
        loop {
            let notices: Vec<String> = self.helpers.newly_stopped(self.session.project(), &[]).into_iter().map(|notice| notice.words).collect();
            if !notices.is_empty() || Instant::now() >= until {
                return notices;
            }
            thread::sleep(A_POLL);
        }
    }
}

fn a_folder(test: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("saw-plugins-that-forget-{}-{test}", std::process::id()));
    let _a_folder_not_there_needs_no_removing = std::fs::remove_dir_all(&folder);
    folder
}

#[test]
fn a_plugin_that_forgets_its_contents_unopened_leaves_the_song_as_saved_when_save_save_as_quit_or_leaving_settles() {
    let mut open = a_saved_song_playing_through(FORGETFUL);
    open.until_the_plugin_forgot();

    assert!(!open.settled());

    assert_eq!(open.instrument(), SUNG);
    assert!(!open.session.has_unsaved_changes());
}

#[test]
fn a_plugin_that_forgets_its_contents_and_says_so_brings_no_edit_for_the_safety_copy_to_carry() {
    let mut open = a_saved_song_playing_through(FORGETFUL_TOLD);

    assert_eq!(open.edits_polled_for(LONGER_THAN_A_STEPS_QUIET), Vec::new());

    assert_eq!(open.instrument(), SUNG);
}

#[test]
fn a_song_saved_after_its_plugin_forgot_opens_again_with_the_contents_it_was_given() {
    let mut open = a_saved_song_playing_through(FORGETFUL);
    open.until_the_plugin_forgot();
    open.settled();
    let folder = a_folder("reopened");

    disk::save(&folder, open.session.project()).expect("the song is saved");
    let reopened: Project = disk::open(&folder).expect("the song opens");

    assert_eq!(reopened.tracks()[0].instrument.as_ref().map(|plugin| plugin.state.clone()), Some(SUNG.to_vec()));
    let _a_test_folder_left_behind_does_no_harm = std::fs::remove_dir_all(&folder);
}

#[test]
fn an_effect_that_forgets_its_contents_unopened_leaves_the_song_as_saved() {
    let mut open = a_saved_song(|track| Command::AddEffect { strip: StripKey::Track(track), effect: sung(FORGETFUL) });
    thread::sleep(LONGER_THAN_A_STEPS_QUIET);

    assert!(!open.settled());

    assert_eq!(open.effects(), vec![sung(FORGETFUL)]);
    assert!(!open.session.has_unsaved_changes());
}

#[test]
fn a_plugin_that_never_holds_its_contents_is_told_of_once_naming_its_track_and_a_restart_tries_again() {
    let mut open = a_saved_song_playing_through(NEVER_HOLDS);

    let notices = open.notices_until_one();

    assert_eq!(notices, vec!["The plugin “fake:never-holds” on “Track” opened without its saved settings. SAW has kept them in the song: restart the plugin to try again.".to_string()]);
    assert!(open.helpers.newly_stopped(open.session.project(), &[]).is_empty(), "told of once");
    assert!(!open.settled());
    assert_eq!(open.instrument(), SUNG);
    assert_eq!(open.helpers.running_on(open.session.project(), StripKey::Track(open.track)), StripRunning::Down, "so Claude's restart_plugin takes it too");
    open.helpers.restart(open.session.project(), StripKey::Track(open.track), &mut open.engine);
    assert_eq!(open.notices_until_one().len(), 1, "the restarted plugin was given its contents again");
}
