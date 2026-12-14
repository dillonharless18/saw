use std::path::{Path, PathBuf};

use saw_core::storage;
use saw_core::tool_input::ClipChangeAsked;
use saw_core::{Command, Project, Session, TimeSignature, TrackId, TrackKind};
use saw_engine::{AudioId, AudioProcessor, Stereo, wav_file};

use super::{replace_with_opened, save_in};
use crate::importing::{AudioPicked, imported, picked_for, take_in};
use crate::testing::{app_state_on_an_engine, page_json};
use crate::{AppState, change};

const DEVICE_RATE: u32 = 48_000;
const FILE_RATE: u32 = 44_100;
const STEREO: usize = 2;
const BAR_FRAMES: usize = 96_000;
const LEVEL: f32 = 0.5;
const HEARD: f32 = 1e-3;
const NEAR: f32 = 0.02;

struct Importing {
    state: AppState,
    processor: AudioProcessor,
    folder: PathBuf,
    outside: PathBuf,
}

fn scratch(test: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("saw-import-shell-{}-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn a_saved_song(test: &str) -> Importing {
    let scratch = scratch(test);
    let (folder, outside) = (scratch.join("Song.saw"), scratch.join("Desktop"));
    std::fs::create_dir_all(&outside).unwrap();
    let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: 4 }).unwrap();
    let (state, processor) = app_state_on_an_engine(Session::new(project), DEVICE_RATE);
    save_in(&state, folder.clone()).unwrap();
    Importing { state, processor, folder, outside }
}

impl Importing {
    fn a_wav_on_the_desktop(&self, name: &str, seconds: u32) -> PathBuf {
        let wav = self.outside.join(name);
        std::fs::write(&wav, wav_file(&vec![Stereo { left: LEVEL, right: LEVEL }; (seconds * FILE_RATE) as usize], FILE_RATE)).unwrap();
        wav
    }

    fn taken_in(&self, chosen: &Path) -> AudioPicked {
        take_in(&self.state, &self.folder, chosen).unwrap()
    }

    fn pick_of(picked: &AudioPicked) -> u32 {
        page_json(picked)["pick"].as_u64().unwrap() as u32
    }

    fn audio_tracks(&self) -> Vec<TrackId> {
        let session = self.state.session.lock().unwrap();
        session.project().tracks().iter().filter(|t| t.kind == TrackKind::Audio).map(|t| t.id).collect()
    }

    fn loudest_over(&mut self, frames: usize) -> f32 {
        let mut out = vec![0.0; frames * STEREO];
        self.processor.process(&mut out, STEREO);
        out.iter().fold(0.0, |loudest, sample| loudest.max(sample.abs()))
    }

    fn played_over_bars_1_and_2(&mut self) -> (f32, f32) {
        self.state.engine.lock().unwrap().toggle();
        (self.loudest_over(BAR_FRAMES), self.loudest_over(BAR_FRAMES))
    }
}

#[test]
fn a_picked_wav_is_copied_into_the_projects_audio_folder_and_held_decoded_and_only_its_name_is_told() {
    let importing = a_saved_song("copied");
    let chosen = importing.a_wav_on_the_desktop("Vox take.wav", 2);

    let picked = importing.taken_in(&chosen);

    let told = page_json(&picked);
    assert_eq!(told, serde_json::json!({ "pick": told["pick"], "name": "Vox take" }));
    let copy = storage::audio_file_to_read(&importing.folder, "audio/Vox take.wav").unwrap().path;
    assert_eq!(std::fs::read(copy).unwrap(), std::fs::read(&chosen).unwrap());
    let held = importing.state.audio.lock().unwrap().buffer(&AudioId::new("audio/Vox take.wav")).map(|b| b.frames().len());
    assert_eq!(held, Some(2 * DEVICE_RATE as usize));
    let kept = picked_for(&importing.state, Importing::pick_of(&picked)).unwrap();
    assert_eq!((kept.file.as_str(), kept.frames, kept.rate), ("audio/Vox take.wav", u64::from(2 * FILE_RATE), FILE_RATE));
}

#[test]
fn a_second_file_of_the_same_name_is_copied_beside_the_first_under_a_number() {
    let importing = a_saved_song("numbered");
    let chosen = importing.a_wav_on_the_desktop("Vox.wav", 1);

    let first = importing.taken_in(&chosen);
    let second = importing.taken_in(&chosen);

    assert_eq!(picked_for(&importing.state, Importing::pick_of(&second)).unwrap().file, "audio/Vox 2.wav");
    assert!(picked_for(&importing.state, Importing::pick_of(&first)).is_err(), "only the latest pick waits");
    assert!(storage::audio_file_in(&importing.folder, "audio/Vox.wav").exists());
}

#[test]
fn a_file_that_is_no_wav_is_refused_and_nothing_is_left_in_the_project() {
    let importing = a_saved_song("not-a-wav");
    let chosen = importing.outside.join("notes.wav");
    std::fs::write(&chosen, "not audio").unwrap();

    let refused = take_in(&importing.state, &importing.folder, &chosen);

    assert!(refused.as_ref().is_err_and(|why| why.starts_with("Could not import “notes.wav”: it is not a WAV file SAW can read")), "{refused:?}");
    assert!(!storage::audio_file_in(&importing.folder, "audio").exists() || std::fs::read_dir(storage::audio_file_in(&importing.folder, "audio")).unwrap().next().is_none());
}

#[test]
fn imported_audio_plays_from_its_bar_on_a_new_audio_track() {
    let mut importing = a_saved_song("plays");
    let picked = importing.taken_in(&importing.a_wav_on_the_desktop("Vox.wav", 2));

    imported(&importing.state, Importing::pick_of(&picked), None, 2).unwrap();

    assert_eq!(importing.audio_tracks().len(), 1);
    let (bar_1, bar_2) = importing.played_over_bars_1_and_2();
    assert!(bar_1 < HEARD, "silent before its bar: {bar_1}");
    assert!((bar_2 - LEVEL).abs() < NEAR, "heard on bar 2: {bar_2}");
}

#[test]
fn undoing_an_import_takes_the_clip_away_and_leaves_the_copied_file() {
    let importing = a_saved_song("undo");
    let picked = importing.taken_in(&importing.a_wav_on_the_desktop("Vox.wav", 1));
    imported(&importing.state, Importing::pick_of(&picked), None, 1).unwrap();

    change(&importing.state, |session| Ok(session.undo()?.unwrap_or_default())).unwrap();

    assert!(importing.audio_tracks().is_empty());
    assert!(storage::audio_file_in(&importing.folder, "audio/Vox.wav").exists());
}

#[test]
fn an_import_saved_and_opened_again_plays_from_the_projects_own_folder() {
    let importing = a_saved_song("reopened");
    let chosen = importing.a_wav_on_the_desktop("Vox.wav", 2);
    let picked = importing.taken_in(&chosen);
    imported(&importing.state, Importing::pick_of(&picked), None, 2).unwrap();
    save_in(&importing.state, importing.folder.clone()).unwrap();
    std::fs::remove_file(&chosen).unwrap();

    let (state, processor) = app_state_on_an_engine(Session::new(Project::empty_with_track_named("Synth", TimeSignature::new(4, 4))), DEVICE_RATE);
    replace_with_opened(&state, storage::open(&importing.folder).unwrap(), &importing.folder).unwrap();
    let mut reopened = Importing { state, processor, ..importing };

    let (_, bar_2) = reopened.played_over_bars_1_and_2();
    assert!((bar_2 - LEVEL).abs() < NEAR, "{bar_2}");
}

#[test]
fn a_pick_taken_before_another_project_is_opened_is_never_placed_in_it() {
    let importing = a_saved_song("stale");
    let picked = importing.taken_in(&importing.a_wav_on_the_desktop("Vox.wav", 1));

    replace_with_opened(&importing.state, storage::open(&importing.folder).unwrap(), &importing.folder).unwrap();

    assert!(imported(&importing.state, Importing::pick_of(&picked), None, 1).is_err());
    assert!(importing.audio_tracks().is_empty());
}

#[test]
fn claudes_import_places_the_audio_the_user_picked_onto_a_new_audio_track() {
    let importing = a_saved_song("claude");
    let picked = importing.taken_in(&importing.a_wav_on_the_desktop("Vox.wav", 1));
    let asked = ClipChangeAsked::Import { track: None, bar: 3, pick: Some(Importing::pick_of(&picked)) };
    let audio = picked_for(&importing.state, Importing::pick_of(&picked)).unwrap();

    let made = importing.state.session.lock().unwrap().change_clip(asked.as_change().with_audio(Some(&audio))).unwrap();

    assert_eq!(made.changes, ["Imported \"Vox\" onto a new audio track \"Audio\", bar 3"]);
}
