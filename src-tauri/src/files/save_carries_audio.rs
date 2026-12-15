use std::path::{Path, PathBuf};

use saw_disk as disk;
use saw_core::storage;
use saw_core::{AudioSource, Clip, Command, Project, Session, TimeSignature, TrackKind};

use super::save_in;
use crate::AppState;
use crate::testing::app_state_on_an_engine;
use crate::where_saved::WhereSaved;

const RATE: u32 = 44_100;
const BAR: u64 = 3_840;
const TAKE: &str = "audio/take.wav";
const SAMPLES: &[u8] = b"the take's samples";

fn a_take_on_bar_2() -> Project {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: 4 }).unwrap();
    let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
    let source = AudioSource { file: TAKE.to_string(), start_frame: 0, frames: u64::from(RATE), rate: RATE, trimmed_frames: 0 };
    let take = project.add_clip(Clip::audio(BAR, source));
    project.place_clip(vocals, take, BAR);
    project
}

fn scratch(test: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("saw-save-in-{}-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

fn saved_in(folder: &Path, with_its_take: bool) -> AppState {
    let project = a_take_on_bar_2();
    disk::save(folder, &project).unwrap();
    if with_its_take {
        let take = disk::audio_file_in(folder, TAKE);
        std::fs::create_dir_all(take.parent().unwrap()).unwrap();
        std::fs::write(take, SAMPLES).unwrap();
    }
    let (state, _processor) = app_state_on_an_engine(Session::new(project), RATE);
    *state.where_saved.lock().unwrap() = WhereSaved::In(folder.to_path_buf());
    state.session.lock().unwrap().edit(vec![Command::SetTempo { bpm: 90.0 }]).unwrap();
    state
}

fn where_saved(state: &AppState) -> WhereSaved {
    state.where_saved.lock().unwrap().clone()
}

fn unsaved(state: &AppState) -> bool {
    state.session.lock().unwrap().has_unsaved_changes()
}

#[test]
fn saving_as_a_new_folder_takes_the_audio_there_and_keeps_working_once_the_old_one_is_gone() {
    let scratch = scratch("carried");
    let (old, new) = (scratch.join("Song.saw"), scratch.join("Song copy.saw"));
    let state = saved_in(&old, true);

    let saved = save_in(&state, new.clone()).unwrap();
    std::fs::remove_dir_all(&old).unwrap();

    assert_eq!(saved.name, "Song copy");
    assert_eq!(where_saved(&state), WhereSaved::In(new.clone()));
    assert!(!unsaved(&state));
    assert_eq!(disk::open(&new).unwrap().tempo_bpm(), 90.0);
    assert_eq!(std::fs::read(disk::audio_file_to_read(&new, TAKE).unwrap().path).unwrap(), SAMPLES);
}

#[test]
fn a_take_that_cannot_be_copied_stops_the_save_and_leaves_the_project_where_it_was() {
    let scratch = scratch("not-carried");
    let (old, new) = (scratch.join("Song.saw"), scratch.join("Song copy.saw"));
    let state = saved_in(&old, false);

    let refused = save_in(&state, new.clone()).err().unwrap();

    assert!(refused.starts_with(&format!("Could not save “Song copy”: it could not be written: the audio file {TAKE} could not be copied: ")), "{refused}");
    assert!(!new.join(storage::PROJECT_FILE).exists());
    assert_eq!(where_saved(&state), WhereSaved::In(old));
    assert!(unsaved(&state));
}

#[test]
fn deleting_the_take_and_saving_leaves_its_file_in_the_project_folder() {
    let folder = scratch("deleted").join("Song.saw");
    let state = saved_in(&folder, true);
    let take = state.session.lock().unwrap().project().tracks()[0].placements[0].clip;
    state.session.lock().unwrap().edit(vec![Command::DeleteClip { clip: take }]).unwrap();

    save_in(&state, folder.clone()).unwrap();

    assert!(disk::open(&folder).unwrap().tracks()[0].placements.is_empty());
    assert_eq!(std::fs::read(disk::audio_file_in(&folder, TAKE)).unwrap(), SAMPLES);
}
