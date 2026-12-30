use std::path::PathBuf;

use saw_core::storage::{CHAT_FILE, ChatEntry, LocalTime, PROJECT_FILE, Speaker};
use saw_core::{Command, Project, Session, TimeSignature};
use saw_disk as disk;

use super::{OpenedSession, chat_saved_remembering, save_in, saved_chat, version_opened};
use crate::backups::{RevertAsked, Reverting};
use crate::testing::app_state_on_an_engine;
use crate::versions::{KeptVersionView, kept_in};
use crate::AppState;

const RATE: u32 = 48_000;
const DEC_17_2026_14_03_22_UTC: i64 = 1_797_516_202;

struct Song {
    state: AppState,
    folder: PathBuf,
}

fn four_bars() -> Project {
    let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: 4 }).unwrap();
    project
}

fn a_new_song(test: &str) -> Song {
    let scratch = saw_test_folders::scratch(&format!("versions-kept-{test}"));
    std::fs::create_dir_all(&scratch).unwrap();
    let (state, _processor) = app_state_on_an_engine(Session::new(four_bars()), RATE);
    state.safety_copies.keep_never_saved_songs_in(scratch.join("app data"));
    Song { state, folder: scratch.join("Song.saw") }
}

fn said(text: &str) -> Vec<ChatEntry> {
    vec![ChatEntry::said(Speaker::User, text)]
}

impl Song {
    fn set_tempo(&self, bpm: f64) {
        self.state.session.lock().unwrap().edit(vec![Command::SetTempo { bpm }]).unwrap();
    }

    fn tempo(&self) -> f64 {
        self.state.session.lock().unwrap().project().tempo_bpm()
    }

    fn saved_at(&self, bpm: f64) {
        self.set_tempo(bpm);
        save_in(&self.state, self.folder.clone()).unwrap();
    }

    fn say(&self, text: &str) {
        chat_saved_remembering(&self.state, None, &said(text), &[], None).unwrap();
    }

    fn kept(&self, name: &str) -> Result<Vec<KeptVersionView>, String> {
        kept_in(&self.state, name, LocalTime::at(DEC_17_2026_14_03_22_UTC, 0))
    }

    fn unsaved(&self) -> bool {
        crate::quit::has_unsaved_work_in(&self.state.session, &self.state.where_saved)
    }

    fn opened(&self, id: &str, answer: bool) -> (Option<OpenedSession>, Option<RevertAsked>) {
        let mut asked = None;
        let opened = version_opened(
            &self.state,
            &self.folder,
            id,
            |question| {
                asked = Some(question.clone());
                answer
            },
            |_| {},
        )
        .unwrap();
        (opened, asked)
    }
}

fn the_id(kept: &[KeptVersionView]) -> String {
    let [version] = kept else { panic!("one version") };
    serde_json::to_value(version).unwrap()["id"].as_str().unwrap().to_string()
}

#[test]
fn a_song_never_saved_keeps_no_version_and_says_to_save_first() {
    let song = a_new_song("never-saved");

    assert_eq!(song.kept("first idea"), Err("Save the song first: its versions are kept in its folder.".to_string()));
}

#[test]
fn a_version_keeps_unsaved_changes_and_the_conversation_as_they_are_now() {
    let song = a_new_song("unsaved");
    song.saved_at(100.0);
    song.say("at a hundred");
    song.set_tempo(90.0);
    song.say("slower, not saved");

    let id = the_id(&song.kept("slower").unwrap());

    let version = disk::open_version(&song.folder, &id).unwrap();
    assert_eq!(version.opened.project.tempo_bpm(), 90.0);
    assert_eq!(version.chat.entries, said("slower, not saved"));
    assert_eq!(disk::open(&song.folder).unwrap().tempo_bpm(), 100.0, "keeping a version saves nothing");
    assert!(song.unsaved());
}

#[test]
fn more_than_ten_saves_later_the_named_version_is_still_there_and_opens_as_it_was_with_its_chat() {
    let song = a_new_song("eleven");
    song.saved_at(100.0);
    song.say("before the new chorus");
    let id = the_id(&song.kept("before the new chorus").unwrap());
    song.say("now the chorus");

    for bpm in 101..=112 {
        song.saved_at(f64::from(bpm));
    }
    let saved = std::fs::read(song.folder.join(PROJECT_FILE)).unwrap();
    let chat_saved = std::fs::read(song.folder.join(CHAT_FILE)).unwrap();

    let (opened, asked) = song.opened(&id, true);

    assert!(opened.is_some());
    assert_eq!(
        asked,
        Some(RevertAsked { to: Reverting::ToVersion { name: "before the new chorus".to_string(), label: "Dec 17, 2026 at 2:03:22 PM".to_string() }, unsaved: false })
    );
    assert_eq!(song.tempo(), 100.0);
    assert!(song.unsaved(), "marked unsaved");
    assert_eq!(saved_chat(&song.state).unwrap().map(|chat| chat.entries), Some(said("before the new chorus")));
    assert_eq!(std::fs::read(song.folder.join(PROJECT_FILE)).unwrap(), saved, "nothing on disk changes until Save");
    assert_eq!(std::fs::read(song.folder.join(CHAT_FILE)).unwrap(), chat_saved);
    assert_eq!(crate::files::known_folder(&song.state).unwrap(), Some(song.folder.clone()));
}

#[test]
fn cancelling_the_open_changes_nothing() {
    let song = a_new_song("cancelled");
    song.saved_at(100.0);
    let id = the_id(&song.kept("at a hundred").unwrap());
    song.set_tempo(130.0);

    let (opened, asked) = song.opened(&id, false);

    assert!(opened.is_none());
    assert_eq!(asked.map(|asked| asked.unsaved), Some(true));
    assert_eq!(song.tempo(), 130.0);
}

#[test]
fn a_version_no_longer_kept_says_so_when_opened() {
    let song = a_new_song("gone");
    song.saved_at(100.0);

    let refused = version_opened(&song.state, &song.folder, "2026-12-17 14.03.22", |_| true, |_| {});

    assert_eq!(refused.err(), Some("Could not open the version: that version is no longer kept.".to_string()));
}
