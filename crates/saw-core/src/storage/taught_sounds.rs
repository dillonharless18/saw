use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{FileKind, MIB, StorageError, Writing, as_text, damaged, file_text, parse_file, read_if_there, write_and_flush_to_disk, write_into_folder};
use crate::{Example, HeardAt, HitSound, PADS, Pad, TaughtSound, TaughtSoundId, TaughtSounds, colour_free};

pub const TAUGHT_SOUNDS_FILE: &str = "taught-sounds.json";

const FIRST_VERSION_DESCRIBED_AS_NOW: u64 = 2;

const NOT_AS_KEPT: &str = "a sound has no examples or a number that is not a number, or an id repeats or was never given out";

const TAUGHT_SOUNDS_KIND: FileKind = FileKind {
    called: "taught sounds file",
    format: "saw-taught-sounds",
    newest_version: 3,
    older_versions_pad_maps: &[],
    largest_bytes: 16 * MIB,
    refusal_when_not_this_format: || damaged("the taught sounds file is not one SAW wrote"),
};

const KEEPING: Writing = Writing {
    a_folder: "a folder",
    place_words: "SAW's taught-sounds folder",
    retry_words: "try again",
};

#[derive(Serialize, Deserialize)]
struct TaughtSoundsFile {
    format: String,
    version: u64,
    next_id: u64,
    sounds: Vec<TaughtSoundFile>,
}

#[derive(Serialize, Deserialize)]
struct TaughtSoundFile {
    id: u64,
    pad: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    colour: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    examples: Vec<HitSoundFile>,
}

#[derive(Serialize, Deserialize)]
struct HitSoundFile {
    brightness: f32,
    low_share: f32,
    high_share: f32,
    noisiness: f32,
    decay: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    phrase: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    seconds: Option<f32>,
}

impl From<&Example> for HitSoundFile {
    fn from(example: &Example) -> Self {
        let HitSound { brightness, low_share, high_share, noisiness, decay } = example.sound;
        let (phrase, seconds) = example.heard.map_or((None, None), |at| (Some(at.phrase), Some(at.seconds)));
        HitSoundFile { brightness, low_share, high_share, noisiness, decay, phrase, seconds }
    }
}

impl From<HitSoundFile> for Example {
    fn from(file: HitSoundFile) -> Self {
        let HitSoundFile { brightness, low_share, high_share, noisiness, decay, phrase, seconds } = file;
        let heard = phrase.zip(seconds).map(|(phrase, seconds)| HeardAt { phrase, seconds });
        Example { sound: HitSound { brightness, low_share, high_share, noisiness, decay }, heard }
    }
}

fn pad_named(name: &str) -> Option<Pad> {
    PADS.into_iter().find(|pad| pad.name() == name)
}

fn sound_read(file: TaughtSoundFile, taken: &mut Vec<usize>) -> Result<TaughtSound, StorageError> {
    let pad = pad_named(&file.pad).ok_or_else(|| damaged(format!("the taught sounds file names a pad SAW has not got, {:?}", file.pad)))?;
    let colour = file.colour.unwrap_or_else(|| colour_free(taken.iter().copied()));
    taken.push(colour);
    let examples = file.examples.into_iter().map(Example::from).collect();
    Ok(TaughtSound { id: TaughtSoundId(file.id), pad, colour, name: file.name, examples })
}

fn sounds_read(files: Vec<TaughtSoundFile>) -> Result<Vec<TaughtSound>, StorageError> {
    let mut taken: Vec<usize> = files.iter().filter_map(|file| file.colour).collect();
    files.into_iter().map(|file| sound_read(file, &mut taken)).collect()
}

pub fn taught_sounds_text(taught: &TaughtSounds) -> String {
    let file = TaughtSoundsFile {
        format: TAUGHT_SOUNDS_KIND.format.to_string(),
        version: TAUGHT_SOUNDS_KIND.newest_version,
        next_id: taught.next_id(),
        sounds: taught
            .sounds()
            .iter()
            .map(|sound| TaughtSoundFile {
                id: sound.id.0,
                pad: sound.pad.name().to_string(),
                colour: Some(sound.colour),
                name: sound.name.clone(),
                examples: sound.examples.iter().map(HitSoundFile::from).collect(),
            })
            .collect(),
    };
    file_text(&file, &TAUGHT_SOUNDS_KIND)
}

#[derive(Debug, Clone, PartialEq)]
pub struct TaughtSoundsRead {
    pub taught: TaughtSounds,
    pub described_the_old_way: bool,
}

pub fn taught_sounds_read_from_text(text: &str) -> Result<TaughtSoundsRead, StorageError> {
    let file: TaughtSoundsFile = parse_file(text, &TAUGHT_SOUNDS_KIND)?;
    let described_the_old_way = file.version < FIRST_VERSION_DESCRIBED_AS_NOW;
    let sounds = sounds_read(file.sounds)?;
    let taught = TaughtSounds::rebuilt(sounds, file.next_id).ok_or_else(|| damaged(NOT_AS_KEPT))?;
    Ok(TaughtSoundsRead { taught, described_the_old_way })
}

pub fn taught_sounds_from_text(text: &str) -> Result<TaughtSounds, StorageError> {
    taught_sounds_read_from_text(text).map(|read| read.taught)
}

pub fn taught_sounds_read_in(folder: &Path) -> Result<TaughtSoundsRead, StorageError> {
    match read_if_there(folder, TAUGHT_SOUNDS_FILE, &TAUGHT_SOUNDS_KIND)? {
        None => Ok(TaughtSoundsRead { taught: TaughtSounds::default(), described_the_old_way: false }),
        Some(bytes) => taught_sounds_read_from_text(&as_text(bytes, &TAUGHT_SOUNDS_KIND)?),
    }
}

pub fn taught_sounds_file_in(folder: &Path) -> Result<TaughtSounds, StorageError> {
    taught_sounds_read_in(folder).map(|read| read.taught)
}

pub fn write_taught_sounds_file(folder: &Path, taught: &TaughtSounds) -> Result<(), StorageError> {
    let text = taught_sounds_text(taught);
    if !TAUGHT_SOUNDS_KIND.holds(text.len() as u64) {
        return Err(StorageError::NotWritten(TAUGHT_SOUNDS_KIND.larger_than_read()));
    }
    if taught_sounds_from_text(&text).as_ref() != Ok(taught) {
        return Err(StorageError::NotWritten(format!("the taught sounds would not read back as they are: {NOT_AS_KEPT}")));
    }
    write_into_folder(folder, TAUGHT_SOUNDS_FILE, &KEEPING, |unfinished| write_and_flush_to_disk(unfinished, text.as_bytes()))
}
