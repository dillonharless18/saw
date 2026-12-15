use std::io;
use std::path::{Path, PathBuf};

use crate::disk::{Writing, write_and_flush_to_disk, write_into_folder};
use crate::storage::{StorageError, UNTITLED};
use crate::{Project, ReverbSend, Track, TrackId, midi_file};

const MIDI_ENDING: &str = "mid";
const STEM_ENDING: &str = "wav";
const REVERB_STEM_NAME: &str = "Reverb";
const NOT_IN_A_FILE_NAME: [char; 3] = ['/', '\\', ':'];
const IN_THEIR_PLACE: char = '-';
const EXPORTING: Writing = Writing { a_folder: "a folder", place_words: "the export folder", retry_words: "export again" };

pub fn midi_file_name(project_name: &str) -> String {
    format!("{}.{MIDI_ENDING}", safe_for_a_file(project_name))
}

pub fn stem_file_name(number: usize, track_name: &str) -> String {
    format!("{number:02} {}.{STEM_ENDING}", safe_for_a_file(track_name))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemToWrite {
    pub track: TrackId,
    pub file_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SilentTracks {
    LeaveOut,
    Include,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReverbStemToWrite {
    pub sending: Vec<TrackId>,
    pub file_name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Export {
    pub project: Project,
    pub stems: Vec<StemToWrite>,
    pub reverb: Option<ReverbStemToWrite>,
}

pub fn export_of(project: &Project, silent: SilentTracks) -> Export {
    let left_out = match silent {
        SilentTracks::LeaveOut => project.silent_tracks(),
        SilentTracks::Include => Vec::new(),
    };
    let exported = project.without_tracks(&left_out);
    Export { stems: stems_kept(project, &left_out), reverb: reverb_stem(&exported, project.tracks().len()), project: exported }
}

fn stems_kept(project: &Project, left_out: &[TrackId]) -> Vec<StemToWrite> {
    let numbered = project.tracks().iter().zip(1..);
    numbered
        .filter(|(track, _)| !left_out.contains(&track.id))
        .map(|(track, number)| StemToWrite { track: track.id, file_name: stem_file_name(number, &track.name) })
        .collect()
}

fn reverb_stem(exported: &Project, tracks_listed: usize) -> Option<ReverbStemToWrite> {
    let tracks = exported.tracks();
    let a_send_is_up = tracks.iter().any(sends_at_some_point);
    a_send_is_up.then(|| ReverbStemToWrite {
        sending: tracks.iter().map(|track| track.id).collect(),
        file_name: stem_file_name(tracks_listed + 1, REVERB_STEM_NAME),
    })
}

fn sends_at_some_point(track: &Track) -> bool {
    let curve = &track.automation.reverb_send;
    if curve.is_empty() { track.strip.reverb_send != ReverbSend::NONE } else { curve.points().iter().any(|point| point.value > 0.0) }
}

fn safe_for_a_file(name: &str) -> String {
    let replaced: String = name.chars().map(|c| if NOT_IN_A_FILE_NAME.contains(&c) || c.is_control() { IN_THEIR_PLACE } else { c }).collect();
    let trimmed = replaced.trim().trim_start_matches('.').trim();
    if trimmed.is_empty() { UNTITLED.to_string() } else { trimmed.to_string() }
}

pub fn export_midi(folder: &Path, project: &Project, name: &str) -> Result<PathBuf, StorageError> {
    let bytes = midi_file(project, name);
    export_file(folder, &midi_file_name(name), |unfinished| write_bytes(unfinished, &bytes))
}

pub fn export_file(folder: &Path, file_name: &str, put: impl FnOnce(&Path) -> io::Result<()>) -> Result<PathBuf, StorageError> {
    write_into_folder(folder, file_name, &EXPORTING, put)?;
    Ok(folder.join(file_name))
}

pub fn write_bytes(unfinished: &Path, bytes: &[u8]) -> io::Result<()> {
    write_and_flush_to_disk(unfinished, bytes)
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
