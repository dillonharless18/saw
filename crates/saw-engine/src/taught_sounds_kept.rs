use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use saw_core::storage::{self, StorageError};
use saw_core::{TaughtSoundId, TaughtSounds};

use crate::wav::{MonoSound, mono_float_wav_file, mono_wav};

pub const TAUGHT_SOUNDS_FOLDER: &str = "taught-sounds";
pub const CLIPS_FOLDER: &str = "clips";
const CLIP_ENDING: &str = ".wav";

#[derive(Debug, Clone, PartialEq)]
pub struct KeptSounds {
    pub taught: TaughtSounds,
    pub refused: Option<String>,
}

fn store_in(saw_folder: &Path) -> PathBuf {
    saw_folder.join(TAUGHT_SOUNDS_FOLDER)
}

fn clips_folder_of(store: &Path, id: TaughtSoundId) -> PathBuf {
    store.join(CLIPS_FOLDER).join(id.0.to_string())
}

fn not_read_words(why: &StorageError) -> String {
    format!("SAW could not read the sounds you taught it, so it starts with none taught and leaves their file as it is: {why}.")
}

pub fn taught_sounds_in(saw_folder: &Path) -> KeptSounds {
    match storage::taught_sounds_in(&store_in(saw_folder)) {
        Ok(taught) => KeptSounds { taught, refused: None },
        Err(why) => KeptSounds { taught: TaughtSounds::default(), refused: Some(not_read_words(&why)) },
    }
}

pub fn keep_taught_sounds(saw_folder: &Path, taught: &TaughtSounds, added: &[(TaughtSoundId, MonoSound)]) -> Result<(), String> {
    let store = store_in(saw_folder);
    storage::taught_sounds_in(&store).map_err(|why| {
        format!("SAW did not keep this change to your taught sounds, so as not to write over a file it could not read: {why}.")
    })?;
    if let Some((id, _)) = added.iter().find(|(id, _)| !is_held(taught, *id)) {
        return Err(format!("SAW cannot keep a clip for sound {}, which is not taught.", id.0));
    }
    storage::keep_taught_sounds(&store, taught).map_err(|why| format!("SAW could not keep your taught sounds: {why}."))?;
    added
        .iter()
        .try_for_each(|(id, clip)| add_clip(&clips_folder_of(&store, *id), clip))
        .map_err(|why| format!("SAW kept your taught sounds, but not every clip of them: {why}."))?;
    clear_clips_of_sounds_gone(&store, taught);
    Ok(())
}

pub fn clips_of(saw_folder: &Path, id: TaughtSoundId) -> Vec<MonoSound> {
    let folder = clips_folder_of(&store_in(saw_folder), id);
    let mut numbered: Vec<u64> = names_in(&folder).iter().filter_map(|name| clip_number(name)).collect();
    numbered.sort_unstable();
    numbered
        .into_iter()
        .filter_map(|number| File::open(folder.join(clip_name(number))).ok())
        .filter_map(|file| mono_wav(file).ok())
        .collect()
}

fn is_held(taught: &TaughtSounds, id: TaughtSoundId) -> bool {
    taught.sounds().iter().any(|sound| sound.id == id)
}

fn add_clip(folder: &Path, clip: &MonoSound) -> std::io::Result<()> {
    fs::create_dir_all(folder)?;
    let name = clip_name(next_clip_number(&names_in(folder)));
    let mut file = File::create_new(folder.join(name))?;
    file.write_all(&mono_float_wav_file(clip))?;
    file.sync_all()
}

fn clear_clips_of_sounds_gone(store: &Path, taught: &TaughtSounds) {
    let clips = store.join(CLIPS_FOLDER);
    let held: Vec<TaughtSoundId> = taught.sounds().iter().map(|sound| sound.id).collect();
    for name in clip_folders_to_clear(&held, &names_in(&clips)) {
        let _ = fs::remove_dir_all(clips.join(name));
    }
}

fn names_in(folder: &Path) -> Vec<String> {
    fs::read_dir(folder)
        .map(|entries| entries.filter_map(Result::ok).filter_map(|entry| entry.file_name().into_string().ok()).collect())
        .unwrap_or_default()
}

fn clip_name(number: u64) -> String {
    format!("{number}{CLIP_ENDING}")
}

fn clip_number(name: &str) -> Option<u64> {
    name.strip_suffix(CLIP_ENDING)?.parse().ok()
}

fn next_clip_number(names: &[String]) -> u64 {
    names.iter().filter_map(|name| clip_number(name)).max().map_or(0, |last| last + 1)
}

fn clip_folders_to_clear(held: &[TaughtSoundId], names: &[String]) -> Vec<String> {
    names
        .iter()
        .filter(|name| name.parse::<u64>().is_ok_and(|id| !held.contains(&TaughtSoundId(id))))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn a_clip_is_numbered_after_the_last_one_kept() {
        assert_eq!(next_clip_number(&[]), 0);
        assert_eq!(next_clip_number(&names(&["0.wav", "4.wav", "2.wav", "notes.txt", ".DS_Store"])), 5);
    }

    #[test]
    fn only_the_folders_of_sounds_no_longer_taught_are_cleared() {
        let held = [TaughtSoundId(1), TaughtSoundId(3)];

        let cleared = clip_folders_to_clear(&held, &names(&["0", "1", "2", "3", ".DS_Store", "spare"]));

        assert_eq!(cleared, names(&["0", "2"]));
    }
}
