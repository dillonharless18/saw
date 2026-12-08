use std::collections::HashSet;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use saw_core::storage;
use saw_core::{ClipChange, PickedAudio, Session, TrackId};
use saw_engine::{AudioId, ReadError, wav_shape};
use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

use crate::files::known_folder;
use crate::{AppState, EditResult, change, lock};

const WAV_ENDINGS: [&str; 2] = ["wav", "wave"];
const SAVE_FIRST: &str = "Save the project first: imported audio is copied into the project's folder.";
const NOTHING_PICKED: &str = "No audio file is waiting to be imported: choose File > Import Audio… again.";

#[derive(Default)]
pub(crate) struct AudioPicks {
    count: u32,
    last: Option<(u32, PickedAudio)>,
}

impl AudioPicks {
    fn keep(&mut self, picked: PickedAudio) -> u32 {
        self.count += 1;
        self.last = Some((self.count, picked));
        self.count
    }

    pub(crate) fn picked(&self, pick: u32) -> Option<&PickedAudio> {
        self.last.as_ref().filter(|(kept, _)| *kept == pick).map(|(_, picked)| picked)
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub(crate) struct AudioPicked {
    pick: u32,
    name: String,
}

#[tauri::command(async)]
pub(crate) fn pick_audio(app: AppHandle, window: tauri::WebviewWindow, state: tauri::State<'_, AppState>) -> Result<Option<AudioPicked>, String> {
    let folder = known_folder(&state)?.ok_or(SAVE_FIRST)?;
    let panel = app.dialog().file().set_parent(&window).set_title("Import audio").add_filter("WAV audio", &WAV_ENDINGS);
    let Some(chosen) = panel.blocking_pick_file().and_then(|chosen| chosen.into_path().ok()) else {
        return Ok(None);
    };
    take_in(&state, &folder, &chosen).map(Some)
}

pub(crate) fn take_in(state: &AppState, folder: &Path, chosen: &Path) -> Result<AudioPicked, String> {
    let chosen_name = chosen.file_name().unwrap_or_default().to_string_lossy().to_string();
    let could_not = |why: String| format!("Could not import “{chosen_name}”: {why}");
    let shape = File::open(chosen).map_err(|e| ReadError::CannotOpen(e.to_string())).and_then(|file| wav_shape(BufReader::new(file))).map_err(|e| could_not(read_words(e)))?;
    let named = files_named_by_clips(&*lock(&state.session, "session")?);
    let file = storage::free_audio_file(&chosen_name, |file| named.contains(file) || storage::audio_file_in(folder, file).exists());
    storage::copy_audio_in(folder, chosen, &file).map_err(|e| could_not(e.to_string()))?;
    decoded_into_the_pool(state, folder, &file).map_err(could_not)?;
    let picked = PickedAudio { file, frames: shape.frames, rate: shape.rate };
    let name = picked.clip_name();
    let pick = lock(&state.audio_picks, "audio picks")?.keep(picked);
    Ok(AudioPicked { pick, name })
}

fn files_named_by_clips(session: &Session) -> HashSet<String> {
    storage::audio_files_named(session.project()).into_iter().map(str::to_string).collect()
}

fn decoded_into_the_pool(state: &AppState, folder: &Path, file: &str) -> Result<(), String> {
    let copy = storage::audio_file_in(folder, file);
    let pool = lock(&state.audio, "audio")?.clone();
    pool.read(AudioId::new(file), copy.clone()).finished().map(|_| ()).map_err(|e| {
        let _ = std::fs::remove_file(&copy);
        read_words(e)
    })
}

fn read_words(error: ReadError) -> String {
    match error {
        ReadError::CannotOpen(why) => format!("it could not be opened: {why}"),
        ReadError::CannotDecode(why) => format!("it is not a WAV file SAW can read: {why}"),
    }
}

pub(crate) fn nothing_picked() -> String {
    NOTHING_PICKED.to_string()
}

pub(crate) fn picked_for(state: &AppState, pick: u32) -> Result<PickedAudio, String> {
    lock(&state.audio_picks, "audio picks")?.picked(pick).cloned().ok_or_else(nothing_picked)
}

#[tauri::command]
pub(crate) fn import_audio(state: tauri::State<'_, AppState>, pick: u32, track_id: Option<u32>, bar: u32) -> Result<EditResult, String> {
    imported(&state, pick, track_id.map(TrackId), bar)
}

pub(crate) fn imported(state: &AppState, pick: u32, onto: Option<TrackId>, bar: u32) -> Result<EditResult, String> {
    let picked = picked_for(state, pick)?;
    change(state, |session| {
        let place = session.project().audio_placed(onto, bar, &picked)?;
        session.edit(vec![place])
    })
}

pub(crate) fn with_the_picked_audio<'a>(change: ClipChange<'a>, picked: Option<&'a PickedAudio>) -> ClipChange<'a> {
    match change {
        ClipChange::Import { track, bar, .. } => ClipChange::Import { track, bar, audio: picked },
        other => other,
    }
}
