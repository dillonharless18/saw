use serde::{Deserialize, Serialize};

use super::{FileLimit, PROJECT_VERSION, StorageError};

pub const VERSIONS_FOLDER: &str = "Versions";

pub const VERSION_FILE: &str = "version.json";

pub const VERSION_FILE_LIMIT: FileLimit = FileLimit { called: "kept version's name file", largest_bytes: 64 * 1024 };

pub const LONGEST_VERSION_NAME: usize = 80;

const VERSION_FORMAT: &str = "saw-kept-version";

const VERSION_FILE_VERSION: u64 = 1;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VersionFile {
    format: String,
    version: u64,
    name: String,
    song_file_version: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VersionRead {
    Named(String),
    Damaged,
    MadeByANewerSaw,
}

impl VersionRead {
    pub fn name(&self) -> Option<&str> {
        match self {
            VersionRead::Named(name) => Some(name),
            _ => None,
        }
    }
}

pub fn version_text(name: &str) -> Result<String, StorageError> {
    let file = VersionFile { format: VERSION_FORMAT.to_string(), version: VERSION_FILE_VERSION, name: name.to_string(), song_file_version: PROJECT_VERSION };
    serde_json::to_string_pretty(&file).map_err(|e| StorageError::NotWritten(e.to_string()))
}

pub fn version_read_from_bytes(bytes: &[u8]) -> VersionRead {
    match serde_json::from_slice::<VersionFile>(bytes) {
        Ok(file) if file.format != VERSION_FORMAT => VersionRead::Damaged,
        Ok(file) if file.version > VERSION_FILE_VERSION || file.song_file_version > PROJECT_VERSION => VersionRead::MadeByANewerSaw,
        Ok(file) => match version_name_checked(&file.name, []) {
            Ok(name) => VersionRead::Named(name),
            Err(_) => VersionRead::Damaged,
        },
        Err(_) => VersionRead::Damaged,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NameRefused {
    Empty,
    TooLong,
    HasALineBreakOrControl,
    Taken(String),
}

impl std::fmt::Display for NameRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NameRefused::Empty => write!(f, "Give the version a name."),
            NameRefused::TooLong => write!(f, "A version's name is at most {LONGEST_VERSION_NAME} characters."),
            NameRefused::HasALineBreakOrControl => write!(f, "A version's name is one line, without tabs."),
            NameRefused::Taken(name) => write!(f, "A version called \u{201c}{name}\u{201d} is already kept."),
        }
    }
}

pub fn version_name_checked<'a>(typed: &str, others: impl IntoIterator<Item = &'a str>) -> Result<String, NameRefused> {
    let name = typed.trim();
    if name.is_empty() {
        return Err(NameRefused::Empty);
    }
    if name.chars().any(char::is_control) {
        return Err(NameRefused::HasALineBreakOrControl);
    }
    if name.chars().count() > LONGEST_VERSION_NAME {
        return Err(NameRefused::TooLong);
    }
    let same = |other: &str| other.trim().to_lowercase() == name.to_lowercase();
    match others.into_iter().find(|other| same(other)) {
        Some(taken) => Err(NameRefused::Taken(taken.to_string())),
        None => Ok(name.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_trimmed_and_may_hold_any_character_a_file_name_cannot() {
        assert_eq!(version_name_checked("  before the new chorus ", []), Ok("before the new chorus".to_string()));
        assert_eq!(version_name_checked("a/b:c*?\"<>|\\ é 🎸", []), Ok("a/b:c*?\"<>|\\ é 🎸".to_string()));
        assert_eq!(version_name_checked("..", []), Ok("..".to_string()));
    }

    #[test]
    fn a_name_that_is_empty_too_long_or_more_than_one_line_is_refused() {
        assert_eq!(version_name_checked("   ", []), Err(NameRefused::Empty));
        assert_eq!(version_name_checked(&"x".repeat(LONGEST_VERSION_NAME + 1), []), Err(NameRefused::TooLong));
        assert_eq!(version_name_checked(&"é".repeat(LONGEST_VERSION_NAME), []), Ok("é".repeat(LONGEST_VERSION_NAME)));
        assert_eq!(version_name_checked("two\nlines", []), Err(NameRefused::HasALineBreakOrControl));
        assert_eq!(version_name_checked("a\ttab", []), Err(NameRefused::HasALineBreakOrControl));
    }

    #[test]
    fn a_name_already_kept_is_refused_whatever_its_capitals_and_says_which() {
        assert_eq!(version_name_checked("Verse Idea", ["chorus", "verse idea"]), Err(NameRefused::Taken("verse idea".to_string())));
        assert_eq!(NameRefused::Taken("verse idea".to_string()).to_string(), "A version called \u{201c}verse idea\u{201d} is already kept.");
        assert_eq!(version_name_checked("verse idea 2", ["verse idea"]), Ok("verse idea 2".to_string()));
    }

    #[test]
    fn the_name_file_reads_back_the_name_it_was_written_with() {
        let text = version_text("before \u{201c}the\u{201d} chorus").unwrap();
        assert_eq!(version_read_from_bytes(text.as_bytes()), VersionRead::Named("before \u{201c}the\u{201d} chorus".to_string()));
        assert_eq!(version_read_from_bytes(text.as_bytes()).name(), Some("before \u{201c}the\u{201d} chorus"));
    }

    #[test]
    fn a_name_file_that_is_not_one_reads_as_damaged() {
        assert_eq!(version_read_from_bytes(b"{ not json"), VersionRead::Damaged);
        assert_eq!(version_read_from_bytes(br#"{"format":"saw-project","version":1,"name":"x","songFileVersion":1}"#), VersionRead::Damaged);
        assert_eq!(version_read_from_bytes(br#"{"format":"saw-kept-version","version":1,"name":"  ","songFileVersion":1}"#), VersionRead::Damaged);
        assert_eq!(VersionRead::Damaged.name(), None);
    }

    #[test]
    fn a_version_written_by_a_newer_saw_says_so() {
        let newer_name_file = format!(r#"{{"format":"saw-kept-version","version":{},"name":"x","songFileVersion":1}}"#, VERSION_FILE_VERSION + 1);
        let newer_song = format!(r#"{{"format":"saw-kept-version","version":1,"name":"x","songFileVersion":{}}}"#, PROJECT_VERSION + 1);
        assert_eq!(version_read_from_bytes(newer_name_file.as_bytes()), VersionRead::MadeByANewerSaw);
        assert_eq!(version_read_from_bytes(newer_song.as_bytes()), VersionRead::MadeByANewerSaw);
    }
}
