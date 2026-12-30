use std::path::{Path, PathBuf};

use saw_core::storage::{BACKUPS_FOLDER, ChatEntry, PROJECT_FILE, Speaker};
use saw_core::{Command, Project, Session, TimeSignature, TrackKind};
use saw_disk as disk;
use saw_engine::{AudioProcessor, Stereo, wav_file};

use super::{OpenedSession, chat_saved_remembering, reverted, save_in, saved_chat};
use crate::backups::RevertAsked;
use crate::importing::{imported, take_in};
use crate::testing::app_state_on_an_engine;
use crate::{AppState, change, made_new};

const RATE: u32 = 48_000;
const BAR_FRAMES: usize = 96_000;
const STEREO: usize = 2;
const LEVEL: f32 = 0.5;
const NEAR: f32 = 0.02;

struct Song {
    state: AppState,
    processor: AudioProcessor,
    scratch: PathBuf,
    folder: PathBuf,
}

fn four_bars() -> Project {
    let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: 4 }).unwrap();
    project
}

fn a_new_song(test: &str) -> Song {
    let scratch = saw_test_folders::scratch(&format!("backups-kept-{test}"));
    std::fs::create_dir_all(&scratch).unwrap();
    let (state, processor) = app_state_on_an_engine(Session::new(four_bars()), RATE);
    state.safety_copies.keep_never_saved_songs_in(scratch.join("app data"));
    Song { state, processor, folder: scratch.join("Song.saw"), scratch }
}

impl Song {
    fn set_tempo(&self, bpm: f64) {
        self.state.session.lock().unwrap().edit(vec![Command::SetTempo { bpm }]).unwrap();
    }

    fn tempo(&self) -> f64 {
        self.state.session.lock().unwrap().project().tempo_bpm()
    }

    fn save(&self) {
        save_in(&self.state, self.folder.clone()).unwrap();
    }

    fn saved_at(&self, bpm: f64) {
        self.set_tempo(bpm);
        self.save();
    }

    fn say(&self, text: &str) {
        chat_saved_remembering(&self.state, None, &said(text), &[], None).unwrap();
    }

    fn backups(&self) -> Vec<String> {
        disk::backups(&self.folder)
    }

    fn saved_tempo_of(&self, backup: &str) -> f64 {
        disk::open_backup(&self.folder, backup).unwrap().opened.project.tempo_bpm()
    }

    fn unsaved(&self) -> bool {
        crate::quit::has_unsaved_work_in(&self.state.session, &self.state.where_saved)
    }

    fn reverted_to(&self, backup: &str, answer: bool) -> (Option<OpenedSession>, Option<RevertAsked>) {
        let mut asked = None;
        let opened = reverted(
            &self.state,
            &self.folder,
            backup,
            |question| {
                asked = Some(question.clone());
                answer
            },
            |_| {},
        )
        .unwrap();
        (opened, asked)
    }

    fn loudest_over(&mut self, frames: usize) -> f32 {
        let mut out = vec![0.0; frames * STEREO];
        self.processor.process(&mut out, STEREO);
        out.iter().fold(0.0, |loudest, sample| loudest.max(sample.abs()))
    }
}

fn said(text: &str) -> Vec<ChatEntry> {
    vec![ChatEntry::said(Speaker::User, text)]
}

#[test]
fn the_first_save_of_a_new_song_makes_no_backup() {
    let song = a_new_song("first");

    song.save();

    assert!(!song.folder.join(BACKUPS_FOLDER).exists());
    assert_eq!(song.backups(), Vec::<String>::new());
}

#[test]
fn each_save_puts_the_previous_version_in_backups_and_the_eleventh_drops_the_oldest() {
    let song = a_new_song("eleven");
    song.saved_at(100.0);

    for bpm in 101..=111 {
        song.saved_at(f64::from(bpm));
    }

    let kept: Vec<f64> = song.backups().iter().map(|backup| song.saved_tempo_of(backup)).collect();
    assert_eq!(kept, (101..=110).rev().map(f64::from).collect::<Vec<_>>(), "newest first, and the save at 100 bpm has gone");
    assert_eq!(disk::open(&song.folder).unwrap().tempo_bpm(), 111.0);
}

#[test]
fn reverting_opens_the_backup_unsaved_with_its_conversation_and_leaves_the_saved_song_unchanged() {
    let song = a_new_song("reverted");
    song.saved_at(100.0);
    song.say("at a hundred");
    song.saved_at(120.0);
    song.say("faster now");
    let saved = std::fs::read(song.folder.join(PROJECT_FILE)).unwrap();
    let [backup] = &song.backups()[..] else { panic!("one backup") };

    let (opened, asked) = song.reverted_to(backup, true);

    assert!(opened.is_some());
    assert_eq!(asked.map(|asked| asked.unsaved), Some(false));
    assert_eq!(song.tempo(), 100.0);
    assert!(song.unsaved(), "marked unsaved");
    assert_eq!(saved_chat(&song.state).unwrap().map(|chat| chat.entries), Some(said("at a hundred")));
    assert_eq!(crate::files::known_folder(&song.state).unwrap(), Some(song.folder.clone()), "Save writes the song where it is");
    assert_eq!(std::fs::read(song.folder.join(PROJECT_FILE)).unwrap(), saved, "the saved song is untouched");
    assert_eq!(disk::open_chat(&song.folder, &Default::default()).unwrap().entries, said("faster now"));
}

#[test]
fn dont_save_after_a_revert_leaves_the_saved_song_as_it_was() {
    let song = a_new_song("dont-save");
    song.saved_at(100.0);
    song.saved_at(120.0);
    let saved = std::fs::read(song.folder.join(PROJECT_FILE)).unwrap();
    let backups = song.backups();
    song.reverted_to(&backups[0], true);

    made_new(&song.state, four_bars(), crate::testing::whatever_stands).unwrap();

    assert_eq!(std::fs::read(song.folder.join(PROJECT_FILE)).unwrap(), saved);
    assert_eq!(disk::open(&song.folder).unwrap().tempo_bpm(), 120.0);
    assert_eq!(song.backups(), backups);
}

#[test]
fn saving_after_a_revert_keeps_the_version_reverted_from_as_a_backup() {
    let song = a_new_song("saved-after");
    song.saved_at(100.0);
    song.saved_at(120.0);
    song.reverted_to(&song.backups()[0], true);

    song.save();

    assert_eq!(disk::open(&song.folder).unwrap().tempo_bpm(), 100.0);
    let kept: Vec<f64> = song.backups().iter().map(|backup| song.saved_tempo_of(backup)).collect();
    assert_eq!(kept, [120.0, 100.0]);
}

#[test]
fn cancelling_a_revert_changes_nothing_and_says_unsaved_changes_would_be_lost() {
    let song = a_new_song("cancelled");
    song.saved_at(100.0);
    song.saved_at(120.0);
    song.set_tempo(130.0);

    let (opened, asked) = song.reverted_to(&song.backups()[0], false);

    assert!(opened.is_none());
    assert_eq!(asked.map(|asked| (asked.title().contains(" at "), asked.unsaved)), Some((true, true)));
    assert_eq!(song.tempo(), 130.0);
}

fn reverted_changing_while_first_asked(song: &Song, backup: &str, answers: [bool; 2]) -> (Option<OpenedSession>, Vec<bool>) {
    let mut asked = Vec::new();
    let opened = reverted(
        &song.state,
        &song.folder,
        backup,
        |question| {
            asked.push(question.unsaved);
            if asked.len() == 1 {
                song.set_tempo(130.0);
            }
            answers[asked.len() - 1]
        },
        |_| {},
    )
    .unwrap();
    (opened, asked)
}

#[test]
fn a_change_made_while_reverts_alert_is_up_asks_again_saying_it_will_be_lost() {
    let song = a_new_song("asked-again");
    song.saved_at(100.0);
    song.saved_at(120.0);

    let (opened, asked) = reverted_changing_while_first_asked(&song, &song.backups()[0], [true, true]);

    assert_eq!(asked, [false, true]);
    assert!(opened.is_some());
    assert_eq!(song.tempo(), 100.0);
}

#[test]
fn cancelling_the_alert_asked_again_keeps_the_change_made_while_it_was_first_up() {
    let song = a_new_song("asked-again-cancelled");
    song.saved_at(100.0);
    song.saved_at(120.0);

    let (opened, asked) = reverted_changing_while_first_asked(&song, &song.backups()[0], [true, false]);

    assert_eq!(asked, [false, true]);
    assert!(opened.is_none());
    assert_eq!(song.tempo(), 130.0);
    assert!(song.unsaved());
}

#[test]
fn unsaved_work_changed_again_while_reverts_alert_is_up_asks_again() {
    let song = a_new_song("unsaved-changed");
    song.saved_at(100.0);
    song.saved_at(120.0);
    song.set_tempo(125.0);

    let (opened, asked) = reverted_changing_while_first_asked(&song, &song.backups()[0], [true, false]);

    assert_eq!(asked, [true, true]);
    assert!(opened.is_none());
    assert_eq!(song.tempo(), 130.0);
}

#[test]
fn a_backup_no_longer_there_is_not_reverted_to_and_says_why() {
    let song = a_new_song("gone");
    song.saved_at(100.0);

    let refused = reverted(&song.state, &song.folder, "2026-12-17 14.03.22", |_| panic!("not asked"), |_| {});

    assert_eq!(refused.err().as_deref(), Some("Could not revert: it could not be read: that backup is no longer there"));
}

fn a_wav_in(folder: &Path, name: &str) -> PathBuf {
    std::fs::create_dir_all(folder).unwrap();
    let wav = folder.join(name);
    std::fs::write(&wav, wav_file(&vec![Stereo { left: LEVEL, right: LEVEL }; 2 * 44_100], 44_100)).unwrap();
    wav
}

#[test]
fn a_backup_that_uses_an_audio_clip_since_deleted_from_the_song_still_plays_it_after_a_revert() {
    let mut song = a_new_song("audio");
    song.save();
    let picked = take_in(&song.state, &song.folder, &a_wav_in(&song.scratch.join("Desktop"), "Vox.wav")).unwrap();
    let pick = crate::testing::page_json(&picked)["pick"].as_u64().unwrap() as u32;
    imported(&song.state, pick, None, 2).unwrap();
    song.save();
    change(&song.state, |session| Ok(session.undo()?.unwrap_or_default())).unwrap();
    song.save();
    let no_audio = |song: &Song| song.state.session.lock().unwrap().project().tracks().iter().all(|track| track.kind != TrackKind::Audio);
    assert!(no_audio(&song), "the clip is gone from the song");

    song.reverted_to(&song.backups()[0], true);

    assert!(!no_audio(&song), "the backup has the clip");
    song.state.engine.lock().unwrap().toggle();
    song.loudest_over(BAR_FRAMES);
    let bar_2 = song.loudest_over(BAR_FRAMES);
    assert!((bar_2 - LEVEL).abs() < NEAR, "heard on bar 2: {bar_2}");
}

#[test]
fn a_save_that_fails_keeps_no_backup_and_pushes_none_out() {
    let song = a_new_song("save-fails");
    song.saved_at(100.0);
    song.saved_at(110.0);
    let before = song.backups();
    let in_the_way = std::iter::once(format!("{PROJECT_FILE}.saving")).chain((1..8).map(|n| format!("{PROJECT_FILE}.saving-{n}")));
    in_the_way.for_each(|name| std::fs::create_dir_all(song.folder.join(name)).unwrap());
    song.set_tempo(120.0);

    assert!(save_in(&song.state, song.folder.clone()).is_err());

    assert_eq!(song.backups(), before);
    assert_eq!(std::fs::read_dir(song.folder.join(BACKUPS_FOLDER)).unwrap().count(), 1, "nothing half-made is left");
}
