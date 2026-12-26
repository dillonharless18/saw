use std::path::{Path, PathBuf};

#[cfg(feature = "check-copy")]
mod shell;
#[cfg(feature = "check-copy")]
pub(crate) use shell::*;

const FOLDER_FLAG: &str = "--check-folder";
const SONGS: &str = "songs";
const PICTURES: &str = "pictures";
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
}

pub(crate) fn check_folder_given(args: &[String], is_folder: impl Fn(&Path) -> bool) -> Result<CheckFolder, String> {
    let given = args.iter().position(|arg| arg == FOLDER_FLAG).and_then(|flag| args.get(flag + 1)).map(PathBuf::from);
    match given {
        Some(folder) if folder.is_absolute() && is_folder(&folder) => Ok(CheckFolder(folder)),
        _ => Err(NO_FOLDER.to_string()),
    }
}

fn is_a_plain_name(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

pub(crate) fn picture_file(folder: &CheckFolder, name: &str) -> Result<PathBuf, String> {
    if !is_a_plain_name(name) {
        return Err(format!("a picture's name is letters, digits, - and _ only, not \"{name}\""));
    }
    Ok(folder.pictures().join(name).with_extension(PICTURE_ENDING))
}

#[cfg(test)]
mod tests;
