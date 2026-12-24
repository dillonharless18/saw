use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use saw_core::storage::{ChatEntry, PROJECT_FILE, Speaker};
use saw_core::{Command, Project, Session, TimeSignature, TrackKind};
use saw_disk as disk;
use saw_engine::{AudioId, Stereo, wav_file};

use super::{OpenedSession, chat_saved_remembering, opened_choosing, replace_with_brought_back, save_in, saved_chat};
use crate::importing::{imported, take_in};
use crate::let_go::whatever_stands;
use crate::safety_copy::{self, KeptFor, PAUSE_BEFORE_COPYING};
use crate::testing::{app_state_on_an_engine, page_json};
use crate::{AppState, made_new};

const RATE: u32 = 48_000;

fn scratch(test: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("saw-safety-copies-{}-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn four_bars() -> Project {
    let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: 4 }).unwrap();
    project
}

fn launched(app_data: &Path) -> AppState {
    let (state, _) = app_state_on_an_engine(Session::new(four_bars()), RATE);
    state.safety_copies.keep_never_saved_songs_in(app_data.to_path_buf());
    state
}

pub(super) struct Working {
    pub(super) state: AppState,
    app_data: PathBuf,
    pub(super) folder: PathBuf,
}

pub(super) fn a_saved_song(test: &str) -> Working {
    let scratch = scratch(test);
    let (app_data, folder) = (scratch.join("app data"), scratch.join("Song.saw"));
    let state = launched(&app_data);
    save_in(&state, folder.clone()).unwrap();
    Working { state, app_data, folder }
}

fn a_never_saved_song(test: &str) -> Working {
    let scratch = scratch(test);
    let (app_data, folder) = (scratch.join("app data"), scratch.join("Song.saw"));
    std::fs::create_dir_all(&app_data).unwrap();
    Working { state: launched(&app_data), app_data, folder }
}

fn said(text: &str) -> Vec<ChatEntry> {
    vec![ChatEntry::said(Speaker::User, text)]
}

impl Working {
    pub(super) fn edit(&self, bpm: f64) {
        self.state.session.lock().unwrap().edit(vec![Command::SetTempo { bpm }]).unwrap();
    }

    fn say(&self, text: &str) {
        chat_saved_remembering(&self.state, None, &said(text), &[], None).unwrap();
    }

    pub(super) fn pause(&self) {
        let start = Instant::now();
        safety_copy::look(&self.state, start).unwrap();
        safety_copy::look(&self.state, start + PAUSE_BEFORE_COPYING).unwrap();
    }

    pub(super) fn copy_at(&self, place: &Path) -> Option<saw_core::storage::SafetyCopy> {
        disk::safety_copy_written(place).map(|_| disk::open_safety_copy(place).unwrap())
    }

    pub(super) fn tempo(&self) -> f64 {
        self.state.session.lock().unwrap().project().tempo_bpm()
    }

    pub(super) fn unsaved(&self) -> bool {
        crate::quit::has_unsaved_work_in(&self.state.session, &self.state.where_saved)
    }

    fn open(&self, folder: &Path, use_it: bool) -> (OpenedSession, Option<KeptFor>) {
        let asked = Cell::new(None);
        let opened = opened_choosing(&self.state, folder, |e| e.to_string(), |kept_for| {
            asked.set(Some(kept_for.clone()));
            use_it
        }, whatever_stands, |_| {})
        .unwrap();
        (opened, asked.take())
    }
}

fn after_a_crash(working: &Working) -> AppState {
    launched(&working.app_data)
}

fn made_older_than_the_save(folder: &Path) {
    let copy = folder.join(saw_core::storage::SAFETY_COPY_FOLDER).join(saw_core::storage::SAFETY_COPY_FILE);
    let earlier = disk::project_written(folder).unwrap() - Duration::from_secs(60);
    std::fs::File::options().write(true).open(copy).unwrap().set_modified(earlier).unwrap();
}

#[test]
fn after_an_edit_and_a_pause_the_safety_copy_holds_the_edit_and_the_saved_project_is_unchanged() {
    let song = a_saved_song("edit-and-pause");
    let saved = std::fs::read(song.folder.join(PROJECT_FILE)).unwrap();
    song.edit(97.0);
    song.say("faster");

    song.pause();

    let copy = song.copy_at(&song.folder).expect("a safety copy");
    assert_eq!(copy.opened.project.tempo_bpm(), 97.0);
    assert_eq!(copy.chat.entries, said("faster"));
    assert_eq!(std::fs::read(song.folder.join(PROJECT_FILE)).unwrap(), saved);
    assert!(song.unsaved(), "the song is still unsaved: the copy is not a save");
}

#[test]
fn no_safety_copy_is_written_before_the_pause_is_over() {
    let song = a_saved_song("before-the-pause");
    song.edit(97.0);
    let start = Instant::now();
    safety_copy::look(&song.state, start).unwrap();
    safety_copy::look(&song.state, start + PAUSE_BEFORE_COPYING - Duration::from_millis(100)).unwrap();
    assert!(song.copy_at(&song.folder).is_none());
}

#[test]
fn a_song_with_nothing_unsaved_gets_no_safety_copy() {
    let song = a_saved_song("nothing-unsaved");
    song.pause();
    assert!(song.copy_at(&song.folder).is_none());
    assert!(!song.app_data.join(saw_core::storage::SAFETY_COPY_FOLDER).exists());
}

#[test]
fn save_removes_the_safety_copy() {
    let song = a_saved_song("save-removes");
    song.edit(97.0);
    song.pause();

    save_in(&song.state, song.folder.clone()).unwrap();

    assert!(song.copy_at(&song.folder).is_none());
    song.pause();
    assert!(song.copy_at(&song.folder).is_none(), "nothing unsaved is copied after the save");
}

#[test]
fn the_first_save_of_a_never_saved_song_removes_its_safety_copy_from_the_app_data_folder() {
    let song = a_never_saved_song("first-save-removes");
    song.edit(97.0);
    song.pause();
    assert!(song.copy_at(&song.app_data).is_some());

    save_in(&song.state, song.folder.clone()).unwrap();

    assert!(song.copy_at(&song.app_data).is_none());
    assert!(song.copy_at(&song.folder).is_none());
}

#[test]
fn dont_save_then_new_removes_the_safety_copy() {
    let song = a_saved_song("dont-save-new");
    song.edit(97.0);
    song.pause();

    made_new(&song.state, four_bars(), whatever_stands).unwrap();

    assert!(song.copy_at(&song.folder).is_none());
}

#[test]
fn dont_save_then_open_another_removes_the_safety_copy() {
    let song = a_saved_song("dont-save-open");
    let other = song.folder.with_file_name("Other.saw");
    disk::save(&other, &four_bars()).unwrap();
    song.edit(97.0);
    song.pause();

    song.open(&other, true);

    assert!(song.copy_at(&song.folder).is_none());
}

#[test]
fn a_clean_quit_removes_the_safety_copy_and_nothing_is_copied_after_it() {
    let song = a_saved_song("clean-quit");
    song.edit(97.0);
    song.pause();

    safety_copy::end(&song.state);
    song.edit(98.0);
    song.pause();

    assert!(song.copy_at(&song.folder).is_none());
}

#[test]
fn opening_a_song_whose_safety_copy_is_newer_asks_and_use_it_opens_the_copy_unsaved_with_its_conversation() {
    let song = a_saved_song("use-it");
    song.edit(97.0);
    song.say("faster");
    song.pause();
    let relaunched = Working { state: after_a_crash(&song), app_data: song.app_data.clone(), folder: song.folder.clone() };

    let (_, asked) = relaunched.open(&song.folder, true);

    assert_eq!(asked, Some(KeptFor::Song("Song".to_string())));
    assert_eq!(relaunched.tempo(), 97.0);
    assert!(relaunched.unsaved());
    assert_eq!(saved_chat(&relaunched.state).unwrap().unwrap().entries, said("faster"));
    assert!(relaunched.copy_at(&song.folder).is_some(), "the copy stays until the song is saved or let go");
}

#[test]
fn dont_use_opens_the_saved_song_and_removes_the_safety_copy() {
    let song = a_saved_song("dont-use");
    song.edit(97.0);
    song.pause();
    let relaunched = Working { state: after_a_crash(&song), app_data: song.app_data.clone(), folder: song.folder.clone() };

    let (_, asked) = relaunched.open(&song.folder, false);

    assert!(asked.is_some());
    assert_eq!(relaunched.tempo(), 120.0);
    assert!(!relaunched.unsaved());
    assert!(relaunched.copy_at(&song.folder).is_none());
}

#[test]
fn ordinary_use_never_asks() {
    let song = a_saved_song("ordinary-use");
    song.edit(97.0);
    song.pause();
    save_in(&song.state, song.folder.clone()).unwrap();
    let relaunched = Working { state: after_a_crash(&song), app_data: song.app_data.clone(), folder: song.folder.clone() };

    let (_, asked) = relaunched.open(&song.folder, true);

    assert_eq!(asked, None);
    assert_eq!(relaunched.tempo(), 97.0);
}

#[test]
fn a_safety_copy_older_than_the_saved_song_is_removed_without_asking() {
    let song = a_saved_song("older-copy");
    song.edit(97.0);
    song.pause();
    made_older_than_the_save(&song.folder);
    let relaunched = Working { state: after_a_crash(&song), app_data: song.app_data.clone(), folder: song.folder.clone() };

    let (_, asked) = relaunched.open(&song.folder, true);

    assert_eq!(asked, None);
    assert_eq!(relaunched.tempo(), 120.0);
    assert!(relaunched.copy_at(&song.folder).is_none());
}

#[test]
fn a_never_saved_songs_safety_copy_is_offered_at_launch_with_its_conversation() {
    let song = a_never_saved_song("never-saved-at-launch");
    song.edit(97.0);
    song.say("a new idea");
    song.pause();
    let relaunched = after_a_crash(&song);

    let mut asked = None;
    let copy = safety_copy::never_saved_chosen_at_launch(&relaunched, |kept_for| {
        asked = Some(kept_for.clone());
        true
    })
    .expect("the copy is chosen");
    safety_copy::leaving(&relaunched, || replace_with_brought_back(&relaunched, copy.opened, copy.chat, None, whatever_stands, |_| {})).unwrap();

    assert_eq!(asked, Some(KeptFor::NeverSaved));
    assert_eq!(relaunched.session.lock().unwrap().project().tempo_bpm(), 97.0);
    assert!(relaunched.where_saved.lock().unwrap().folder().is_none());
    assert!(crate::quit::has_unsaved_work_in(&relaunched.session, &relaunched.where_saved));
    assert_eq!(saved_chat(&relaunched).unwrap().unwrap().entries, said("a new idea"));
    assert!(disk::safety_copy_written(&song.app_data).is_some(), "the copy stays until the song is saved or let go");
}

#[test]
fn a_never_saved_songs_safety_copy_not_used_at_launch_is_removed() {
    let song = a_never_saved_song("never-saved-not-used");
    song.edit(97.0);
    song.pause();
    let relaunched = after_a_crash(&song);

    assert!(safety_copy::never_saved_chosen_at_launch(&relaunched, |_| false).is_none());

    assert!(disk::safety_copy_written(&song.app_data).is_none());
}

#[test]
fn imported_audio_comes_back_with_the_safety_copy_of_a_song_saved_for_it() {
    let song = a_never_saved_song("imported-audio");
    save_in(&song.state, song.folder.clone()).unwrap();
    let wav = song.folder.with_file_name("Desktop take.wav");
    std::fs::write(&wav, wav_file(&vec![Stereo { left: 0.5, right: 0.5 }; RATE as usize], RATE)).unwrap();
    let picked = take_in(&song.state, &song.folder, &wav).unwrap();
    imported(&song.state, page_json(&picked)["pick"].as_u64().unwrap() as u32, None, 1).unwrap();
    song.pause();
    let relaunched = Working { state: after_a_crash(&song), app_data: song.app_data.clone(), folder: song.folder.clone() };

    relaunched.open(&song.folder, true);

    let session = relaunched.state.session.lock().unwrap();
    let audio_track = session.project().tracks().iter().find(|track| track.kind == TrackKind::Audio).expect("the audio track came back");
    let file = saw_core::storage::audio_files_named(session.project()).first().map(|file| file.to_string()).expect("its clip names its file");
    assert!(relaunched.state.audio.lock().unwrap().buffer(&AudioId::new(&file)).is_some(), "the audio of {} is heard", audio_track.name);
}

#[test]
fn an_open_that_fails_leaves_the_song_open_with_its_conversation_still_copied() {
    let song = a_saved_song("open-fails");
    song.edit(97.0);
    song.say("keep this");
    song.pause();

    let failed: Result<(), String> = safety_copy::leaving(&song.state, || Err("the other song could not be read".to_string()));
    song.pause();

    assert!(failed.is_err());
    let copy = song.copy_at(&song.folder).expect("the song still open is copied again");
    assert_eq!(copy.chat.entries, said("keep this"));
    assert_eq!(copy.opened.project.tempo_bpm(), 97.0);
}

#[test]
fn a_song_opened_and_changed_only_in_its_music_keeps_its_conversation_in_the_copy() {
    let song = a_saved_song("conversation-from-the-file");
    song.say("the whole story so far");
    let relaunched = Working { state: after_a_crash(&song), app_data: song.app_data.clone(), folder: song.folder.clone() };
    relaunched.open(&song.folder, true);

    relaunched.edit(97.0);
    relaunched.pause();

    let copy = relaunched.copy_at(&song.folder).expect("a safety copy");
    assert_eq!(copy.chat.entries, said("the whole story so far"));
}
