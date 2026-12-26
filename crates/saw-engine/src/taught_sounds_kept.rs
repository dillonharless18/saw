use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use saw_disk as disk;
use saw_core::storage::StorageError;
use saw_core::{HitSound, RecordingRemoved, TaughtSoundId, TaughtSounds};

use crate::beatbox::hits;
use crate::wav::{MonoSound, is_a_rate_read, mono_float_wav_file, mono_wav};

pub const TAUGHT_SOUNDS_FOLDER: &str = "taught-sounds";
pub const CLIPS_FOLDER: &str = "clips";
const CLIP_ENDING: &str = ".wav";
const UNFINISHED_ENDING: &str = ".saving";
const SILENCE_AROUND_A_CLIP_SECONDS: f32 = 0.2;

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
    match disk::taught_sounds_read_in(&store_in(saw_folder)) {
        Ok(read) if read.described_the_old_way => {
            KeptSounds { taught: described_from_clips(&read.taught, |id| clips_of(saw_folder, id)), refused: None }
        }
        Ok(read) => KeptSounds { taught: read.taught, refused: None },
        Err(why) => KeptSounds { taught: TaughtSounds::default(), refused: Some(not_read_words(&why)) },
    }
}

fn described_from_clips(taught: &TaughtSounds, clips_of: impl Fn(TaughtSoundId) -> Vec<MonoSound>) -> TaughtSounds {
    taught.sounds().iter().fold(taught.clone(), |described, sound| {
        let examples: Vec<HitSound> = clips_of(sound.id).iter().filter_map(described_alone).collect();
        described.described_again(sound.id, examples).unwrap_or(described)
    })
}

fn described_alone(clip: &MonoSound) -> Option<HitSound> {
    let silence = vec![0.0; (SILENCE_AROUND_A_CLIP_SECONDS * clip.rate as f32) as usize];
    hits(&[silence.as_slice(), &clip.samples, &silence].concat(), clip.rate).first().map(|hit| hit.sound)
}

pub fn keep_taught_sounds(saw_folder: &Path, taught: &TaughtSounds, added: &[(TaughtSoundId, MonoSound)]) -> Result<(), String> {
    let store = store_in(saw_folder);
    let kept = disk::taught_sounds_file_in(&store).map_err(|why| {
        format!("SAW did not keep this change to your taught sounds, so as not to write over a file it could not read: {why}.")
    })?;
    if let Some(why) = refusal_of_clips(taught, added) {
        return Err(why);
    }
    clear_clips_of_sounds_not_in(&store, &kept);
    disk::write_taught_sounds_file(&store, taught).map_err(|why| format!("SAW could not keep your taught sounds: {why}."))?;
    added
        .iter()
        .try_for_each(|(id, clip)| add_clip(&clips_folder_of(&store, *id), clip))
        .map_err(|why| format!("SAW kept your taught sounds, but not every clip of them: {why}."))?;
    clear_clips_of_sounds_not_in(&store, taught);
    Ok(())
}

fn refusal_of_clips(taught: &TaughtSounds, added: &[(TaughtSoundId, MonoSound)]) -> Option<String> {
    added.iter().find_map(|(id, clip)| {
        if !is_held(taught, *id) {
            Some(format!("SAW cannot keep a clip for sound {}, which is not taught.", id.0))
        } else if !is_a_rate_read(clip.rate) {
            Some(format!("SAW cannot keep a clip recorded at {} a second, a rate it would not read back.", clip.rate))
        } else {
            None
        }
    })
}

pub fn clips_of(saw_folder: &Path, id: TaughtSoundId) -> Vec<MonoSound> {
    clip_files_of(saw_folder, id).iter().filter_map(|path| clip_read(path)).collect()
}

pub fn clip_of(saw_folder: &Path, id: TaughtSoundId, example: usize) -> Option<MonoSound> {
    clip_read(clip_files_of(saw_folder, id).get(example)?)
}

pub fn keep_split(saw_folder: &Path, taught: &TaughtSounds, from: TaughtSoundId, example: usize, to: TaughtSoundId) -> Result<(), String> {
    let left_behind = clip_files_of(saw_folder, from).into_iter().nth(example);
    let added: Vec<(TaughtSoundId, MonoSound)> = left_behind.iter().filter_map(|path| Some((to, clip_read(path)?))).collect();
    keep_taught_sounds(saw_folder, taught, &added)?;
    let Some(left_behind) = left_behind else { return Ok(()) };
    fs::remove_file(left_behind).map_err(|why| format!("SAW split the hit off, but its clip is still kept with the sound it came from too: {why}."))
}

pub fn keep_recording_removed(saw_folder: &Path, removed: &RecordingRemoved) -> Result<(), String> {
    let clips_gone: Vec<PathBuf> = removed.hits_gone.iter().flat_map(|(id, places)| clips_at(saw_folder, &removed.taught, *id, places)).collect();
    keep_taught_sounds(saw_folder, &removed.taught, &[])?;
    clips_gone
        .iter()
        .try_for_each(fs::remove_file)
        .map_err(|why| format!("SAW removed the recording, but some of its clips are still kept: {why}."))
}

fn clips_at(saw_folder: &Path, taught_after: &TaughtSounds, id: TaughtSoundId, places: &[usize]) -> Vec<PathBuf> {
    let files = clip_files_of(saw_folder, id);
    let hits_left = taught_after.sounds().iter().find(|sound| sound.id == id).map_or(0, |sound| sound.examples.len());
    if files.len() != hits_left + places.len() {
        return Vec::new();
    }
    places.iter().filter_map(|&place| files.get(place).cloned()).collect()
}

pub fn clips_in_step(saw_folder: &Path, id: TaughtSoundId, examples: usize) -> bool {
    clip_files_of(saw_folder, id).len() == examples
}

fn clip_files_of(saw_folder: &Path, id: TaughtSoundId) -> Vec<PathBuf> {
    let folder = clips_folder_of(&store_in(saw_folder), id);
    let mut numbered: Vec<u64> = names_in(&folder).iter().filter_map(|name| clip_number(name)).collect();
    numbered.sort_unstable();
    numbered.into_iter().map(|number| folder.join(clip_name(number))).collect()
}

fn clip_read(path: &Path) -> Option<MonoSound> {
    mono_wav(File::open(path).ok()?).ok()
}

fn is_held(taught: &TaughtSounds, id: TaughtSoundId) -> bool {
    taught.sounds().iter().any(|sound| sound.id == id)
}

fn add_clip(folder: &Path, clip: &MonoSound) -> std::io::Result<()> {
    fs::create_dir_all(folder)?;
    let name = clip_name(next_clip_number(&names_in(folder)));
    let finished = folder.join(&name);
    let unfinished = folder.join(format!("{name}{UNFINISHED_ENDING}"));
    let written = write_then_move(&unfinished, &finished, &mono_float_wav_file(clip));
    if written.is_err() {
        let _ = fs::remove_file(&unfinished);
    }
    written
}

fn write_then_move(unfinished: &Path, finished: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = File::create(unfinished)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(unfinished, finished)
}

fn clear_clips_of_sounds_not_in(store: &Path, taught: &TaughtSounds) {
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
    whole_number(name.strip_suffix(CLIP_ENDING)?)
}

fn whole_number(name: &str) -> Option<u64> {
    name.parse().ok().filter(|number: &u64| number.to_string() == name)
}

fn next_clip_number(names: &[String]) -> u64 {
    names.iter().filter_map(|name| clip_number(name)).max().map_or(0, |last| last + 1)
}

fn clip_folders_to_clear(held: &[TaughtSoundId], names: &[String]) -> Vec<String> {
    names
        .iter()
        .filter(|name| whole_number(name).is_some_and(|id| !held.contains(&TaughtSoundId(id))))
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
        assert_eq!(next_clip_number(&names(&["0.wav", "4.wav", "2.wav", "notes.txt", ".DS_Store", "9.wav.saving", "07.wav", "+8.wav"])), 5);
    }

    #[test]
    fn only_the_folders_of_sounds_no_longer_taught_are_cleared() {
        let held = [TaughtSoundId(1), TaughtSoundId(3)];

        let cleared = clip_folders_to_clear(&held, &names(&["0", "1", "2", "3", ".DS_Store", "spare", "02", "+0"]));

        assert_eq!(cleared, names(&["0", "2"]));
    }
}
