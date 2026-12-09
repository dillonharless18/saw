use std::fs;
use std::path::{Path, PathBuf};

use crate::storage::{StorageError, Writing, put_beside_then_move_into_place, write_and_flush_to_disk};
use crate::{Project, midi_file};

const MIDI_ENDING: &str = "mid";
const NAME_OF_AN_UNNAMED_PROJECT: &str = "Untitled";
const NOT_IN_A_FILE_NAME: [char; 3] = ['/', '\\', ':'];
const IN_THEIR_PLACE: char = '-';
const EXPORTING: Writing = Writing { folder: "the export folder", again: "export again" };

pub fn midi_file_name(project_name: &str) -> String {
    format!("{}.{MIDI_ENDING}", safe_for_a_file(project_name))
}

fn safe_for_a_file(name: &str) -> String {
    let replaced: String = name.chars().map(|c| if NOT_IN_A_FILE_NAME.contains(&c) || c.is_control() { IN_THEIR_PLACE } else { c }).collect();
    let trimmed = replaced.trim().trim_start_matches('.').trim();
    if trimmed.is_empty() { NAME_OF_AN_UNNAMED_PROJECT.to_string() } else { trimmed.to_string() }
}

pub fn export_midi(folder: &Path, project: &Project, name: &str) -> Result<PathBuf, StorageError> {
    let file_name = midi_file_name(name);
    write_into(folder, &file_name, |unfinished| write_and_flush_to_disk(unfinished, &midi_file(project, name)))?;
    Ok(folder.join(file_name))
}

fn write_into(folder: &Path, file_name: &str, put: impl FnOnce(&Path) -> std::io::Result<()>) -> Result<(), StorageError> {
    if folder.exists() && !folder.is_dir() {
        return Err(StorageError::NotWritten("there is a file of that name, which is not a folder".to_string()));
    }
    fs::create_dir_all(folder).map_err(|e| StorageError::NotWritten(e.to_string()))?;
    put_beside_then_move_into_place(folder, file_name, &EXPORTING, put).map_err(StorageError::NotWritten)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn a_write_that_fails_part_way_leaves_no_file_of_the_exports_name_nor_a_half_written_one() {
        let folder = std::env::temp_dir().join(format!("saw-export-unit-{}-part-way", std::process::id()));
        let _ = fs::remove_dir_all(&folder);

        let failed = write_into(&folder, "Song.mid", |unfinished| {
            fs::File::create_new(unfinished)?.write_all(b"MThd half")?;
            Err(std::io::Error::other("the disk is full"))
        });

        assert_eq!(failed, Err(StorageError::NotWritten("the disk is full".to_string())));
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
    }
}
