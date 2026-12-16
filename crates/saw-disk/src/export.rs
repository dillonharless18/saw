use std::io;
use std::path::{Path, PathBuf};

use saw_core::export::midi_file_name;
use saw_core::{Project, midi_file};
use saw_core::storage::StorageError;

use crate::{Writing, write_and_flush_to_disk, write_into_folder};

const EXPORTING: Writing = Writing { a_folder: "a folder", place_words: "the export folder", retry_words: "export again" };

pub fn export_midi(folder: &Path, project: &Project, name: &str) -> Result<PathBuf, StorageError> {
    export_bytes(folder, &midi_file_name(name), &midi_file(project, name))
}

pub fn export_bytes(folder: &Path, file_name: &str, bytes: &[u8]) -> Result<PathBuf, StorageError> {
    export_file(folder, file_name, |unfinished| write_and_flush_to_disk(unfinished, bytes))
}

pub fn export_file(folder: &Path, file_name: &str, put: impl FnOnce(&Path) -> io::Result<()>) -> Result<PathBuf, StorageError> {
    write_into_folder(folder, file_name, &EXPORTING, put)?;
    Ok(folder.join(file_name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{self, File};
    use std::io::Write;

    fn scratch(test: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("saw-export-unit-{}-{test}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    fn fails_half_written(unfinished: &Path) -> std::io::Result<()> {
        File::create_new(unfinished)?.write_all(b"MThd half")?;
        Err(std::io::Error::other("the disk is full"))
    }

    #[test]
    fn a_write_that_fails_part_way_leaves_no_file_of_the_exports_name_nor_a_half_written_one() {
        let folder = scratch("part-way");

        let failed = write_into_folder(&folder, "Song.mid", &EXPORTING, fails_half_written);

        assert_eq!(failed, Err(StorageError::NotWritten("the disk is full".to_string())));
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
    }

    #[test]
    fn a_write_that_fails_part_way_leaves_the_earlier_export_as_it_was() {
        let folder = scratch("part-way-again");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("Song.mid"), b"the earlier export").unwrap();

        let failed = write_into_folder(&folder, "Song.mid", &EXPORTING, fails_half_written);

        assert!(failed.is_err());
        assert_eq!(fs::read(folder.join("Song.mid")).unwrap(), b"the earlier export");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
    }
}
