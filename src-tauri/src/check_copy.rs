use std::path::{Path, PathBuf};

use saw_engine::Stereo;

#[cfg(feature = "check-copy")]
mod shell;
#[cfg(feature = "check-copy")]
pub(crate) use shell::*;

const FOLDER_FLAG: &str = "--check-folder";
const SCRIPT_FLAG: &str = "--check-script";
const THE_SMOKE_SCRIPT: &str = "smoke";
const SONGS: &str = "songs";
const EXPORTS: &str = "exports";
const REPORT: &str = "report.json";
const SONG_ENDING: &str = saw_core::storage::FOLDER_EXTENSION;
const PICTURES: &str = "pictures";
const APP_DATA: &str = "app-data";
const PICTURE_ENDING: &str = "png";
pub(crate) const NO_FOLDER: &str = "SAW Check starts only with a folder of its own to work in, given as --check-folder <the absolute path of a folder that exists>. Nothing was opened.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CheckFolder(PathBuf);

impl CheckFolder {
    pub(crate) fn songs(&self) -> PathBuf {
        self.0.join(SONGS)
    }

    pub(crate) fn pictures(&self) -> PathBuf {
        self.0.join(PICTURES)
    }

    pub(crate) fn app_data(&self) -> PathBuf {
        self.0.join(APP_DATA)
    }

    pub(crate) fn report(&self) -> PathBuf {
        self.0.join(REPORT)
    }
}

fn value_after(args: &[String], flag: &str) -> Option<String> {
    args.iter().position(|arg| arg == flag).and_then(|at| args.get(at + 1)).cloned()
}

pub(crate) fn check_folder_given(args: &[String], is_folder: impl Fn(&Path) -> bool) -> Result<CheckFolder, String> {
    let given = value_after(args, FOLDER_FLAG).map(PathBuf::from);
    match given {
        Some(folder) if folder.is_absolute() && is_folder(&folder) => Ok(CheckFolder(folder)),
        _ => Err(NO_FOLDER.to_string()),
    }
}

pub(crate) fn script_given(args: &[String]) -> String {
    value_after(args, SCRIPT_FLAG).unwrap_or_else(|| THE_SMOKE_SCRIPT.to_string())
}

fn is_a_plain_name(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn plain(kind: &str, name: &str) -> Result<(), String> {
    if is_a_plain_name(name) { Ok(()) } else { Err(format!("a {kind}'s name is letters, digits, - and _ only, not \"{name}\"")) }
}

pub(crate) fn picture_file(folder: &CheckFolder, name: &str) -> Result<PathBuf, String> {
    plain("picture", name)?;
    Ok(folder.pictures().join(name).with_extension(PICTURE_ENDING))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub(crate) struct PictureSize {
    pub(crate) width: u32,
    pub(crate) height: u32,
}

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const PNG_HEADER_CHUNK: &[u8] = b"IHDR";

fn big_endian_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

pub(crate) fn png_size(png: &[u8]) -> Option<PictureSize> {
    let is_png = png.starts_with(PNG_SIGNATURE) && png.get(12..16) == Some(PNG_HEADER_CHUNK);
    if !is_png {
        return None;
    }
    Some(PictureSize { width: big_endian_at(png, 16)?, height: big_endian_at(png, 20)? })
}

pub(crate) fn song_folder(folder: &CheckFolder, name: &str) -> Result<PathBuf, String> {
    plain("song", name)?;
    Ok(folder.songs().join(name).with_extension(SONG_ENDING))
}

pub(crate) fn export_folder(folder: &CheckFolder, name: &str) -> Result<PathBuf, String> {
    plain("export", name)?;
    Ok(folder.0.join(EXPORTS).join(name))
}

pub(crate) fn songs_named(entries: Vec<String>) -> Vec<String> {
    let mut names: Vec<String> = entries.iter().filter_map(|entry| entry.strip_suffix(&format!(".{SONG_ENDING}"))).filter(|name| is_a_plain_name(name)).map(String::from).collect();
    names.sort();
    names
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub(crate) struct Measured {
    pub(crate) file: String,
    pub(crate) peak: f32,
    pub(crate) left: f32,
    pub(crate) right: f32,
    pub(crate) brightness: f32,
}

fn loudness(samples: impl Iterator<Item = f32>) -> f32 {
    let (sum, count) = samples.fold((0.0f64, 0usize), |(sum, count), sample| (sum + f64::from(sample) * f64::from(sample), count + 1));
    if count == 0 { 0.0 } else { (sum / count as f64).sqrt() as f32 }
}

fn middle(frame: &Stereo) -> f32 {
    (frame.left + frame.right) / 2.0
}

fn brightness(frames: &[Stereo]) -> f32 {
    let whole = loudness(frames.iter().map(middle));
    let change = loudness(frames.windows(2).map(|pair| middle(&pair[1]) - middle(&pair[0])));
    if whole == 0.0 { 0.0 } else { change / whole }
}

pub(crate) fn measure(file: &str, frames: &[Stereo]) -> Measured {
    Measured {
        file: file.to_string(),
        peak: frames.iter().map(|frame| frame.left.abs().max(frame.right.abs())).fold(0.0, f32::max),
        left: loudness(frames.iter().map(|frame| frame.left)),
        right: loudness(frames.iter().map(|frame| frame.right)),
        brightness: brightness(frames),
    }
}

#[cfg(test)]
mod tests;
