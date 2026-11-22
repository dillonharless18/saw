//! A project on disk: a folder named `<name>.saw` holding `project.json`,
//! readable text that carries a format version. Only the project is saved;
//! the undo history and an open proposal belong to the session and are not.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    Clip, ClipContent, ClipId, ClipPlacement, MAX_BARS, MAX_TEMPO, MIDI_MAX, MIN_TEMPO, Note, NoteId, PPQ, Project,
    TimeSignature, Track, TrackId,
};

/// The file inside a project folder that holds the project.
pub const PROJECT_FILE: &str = "project.json";
/// What a project folder's name ends in.
pub const FOLDER_EXTENSION: &str = "saw";

/// What `format` says in every project file.
const FORMAT: &str = "saw-project";
/// The file format this version writes, and the newest it reads.
const VERSION: u64 = 1;

/// No tick count in a file may be larger than this: far beyond the longest
/// project, and small enough that sums of them cannot overflow.
const MAX_FILE_TICKS: u64 = 1 << 40;
/// No id counter in a file may be larger than this, so it can keep counting.
const MAX_FILE_COUNTER: u32 = 1 << 31;

/// Why a project could not be opened or saved. Each reads as the end of a
/// sentence about the project: "Could not open “Song”: it is damaged: …".
#[derive(Debug, Clone, PartialEq)]
pub enum StorageError {
    /// There is no project there: no such folder, no project file in it, or
    /// a file that is not a SAW project at all.
    NotAProject,
    /// The project file is there but could not be read.
    NotRead(String),
    /// The file was written by a later version of the app.
    NewerVersion { found: u64 },
    /// It is a project file, but what it holds cannot be a project.
    Damaged(String),
    /// The save did not happen; whatever was there before is untouched.
    NotWritten(String),
}

impl std::fmt::Display for StorageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StorageError::NotAProject => write!(f, "it is not a SAW project"),
            StorageError::NotRead(why) => write!(f, "it could not be read: {why}"),
            StorageError::NewerVersion { found } => write!(
                f,
                "it was made by a newer version of SAW (file format {found}; this version reads up to {VERSION})"
            ),
            StorageError::Damaged(what) => write!(f, "it is damaged: {what}"),
            StorageError::NotWritten(why) => write!(f, "it could not be written: {why}"),
        }
    }
}

impl std::error::Error for StorageError {}

fn damaged(what: impl Into<String>) -> StorageError {
    StorageError::Damaged(what.into())
}

/// The project file, field for field. Kept apart from the model so the
/// model can change without the file changing by accident.
#[derive(Serialize, Deserialize)]
struct ProjectFile {
    format: String,
    version: u64,
    /// Ticks to a quarter note: what every tick count below is measured in.
    ppq: u64,
    tempo_bpm: f64,
    time_signature: TimeSignatureFile,
    length_bars: u32,
    #[serde(rename = "loop")]
    loop_range: LoopFile,
    tracks: Vec<TrackFile>,
    clips: Vec<ClipFile>,
    /// The next id a new track or clip gets, so ids are never reused.
    next_id: u32,
}

#[derive(Serialize, Deserialize)]
struct TimeSignatureFile {
    numerator: u8,
    denominator: u8,
}

#[derive(Serialize, Deserialize)]
struct LoopFile {
    start_tick: u64,
    end_tick: u64,
}

#[derive(Serialize, Deserialize)]
struct TrackFile {
    id: u32,
    name: String,
    placements: Vec<PlacementFile>,
}

#[derive(Serialize, Deserialize)]
struct PlacementFile {
    clip: u32,
    start_tick: u64,
}

#[derive(Serialize, Deserialize)]
struct ClipFile {
    id: u32,
    length_ticks: u64,
    /// Every note, including any that start beyond the project's end.
    notes: Vec<NoteFile>,
    /// The next id a new note in this clip gets.
    next_note_id: u32,
}

#[derive(Serialize, Deserialize)]
struct NoteFile {
    id: u32,
    pitch: u8,
    /// Counted from the clip's start.
    start_tick: u64,
    duration_ticks: u64,
    velocity: u8,
}

impl Project {
    /// The project as the text of its project file.
    pub fn to_file_text(&self) -> String {
        let (start_tick, end_tick) = self.loop_range;
        let file = ProjectFile {
            format: FORMAT.to_string(),
            version: VERSION,
            ppq: PPQ,
            tempo_bpm: self.tempo_bpm,
            time_signature: TimeSignatureFile {
                numerator: self.time_signature.numerator,
                denominator: self.time_signature.denominator,
            },
            length_bars: self.length_bars,
            loop_range: LoopFile { start_tick, end_tick },
            tracks: self
                .tracks
                .iter()
                .map(|track| TrackFile {
                    id: track.id.0,
                    name: track.name.clone(),
                    placements: track
                        .placements
                        .iter()
                        .map(|p| PlacementFile {
                            clip: p.clip.0,
                            start_tick: p.start_tick,
                        })
                        .collect(),
                })
                .collect(),
            clips: self
                .clips
                .iter()
                .map(|(id, clip)| {
                    let ClipContent::Midi { notes } = &clip.content;
                    ClipFile {
                        id: id.0,
                        length_ticks: clip.length_ticks,
                        notes: notes
                            .iter()
                            .map(|(id, n)| NoteFile {
                                id: id.0,
                                pitch: n.pitch,
                                start_tick: n.start_tick,
                                duration_ticks: n.duration_ticks,
                                velocity: n.velocity,
                            })
                            .collect(),
                        next_note_id: clip.next_note_id,
                    }
                })
                .collect(),
            next_id: self.next_id,
        };
        let mut text = serde_json::to_string_pretty(&file).expect("a project file is plain data");
        text.push('\n');
        text
    }

    /// The project a project file's text describes. Everything in it is
    /// checked, since the file may have been edited or cut short: what comes
    /// back keeps every rule a project made in the app keeps.
    pub fn from_file_text(text: &str) -> Result<Project, StorageError> {
        // Text that is JSON but not ours is something else's file; text that
        // is not JSON at all is most likely ours, cut short or mistyped.
        if text.trim().is_empty() {
            return Err(damaged("the project file is empty"));
        }
        let value: Value = serde_json::from_str(text).map_err(|e| {
            damaged(format!(
                "the project file stops making sense at line {}, column {}",
                e.line(),
                e.column()
            ))
        })?;
        if value.get("format").and_then(Value::as_str) != Some(FORMAT) {
            return Err(StorageError::NotAProject);
        }
        // The version first: a newer file may differ in any other way.
        match value.get("version").and_then(Value::as_u64) {
            Some(found) if found > VERSION => return Err(StorageError::NewerVersion { found }),
            Some(1..) => {}
            _ => return Err(damaged("the file format version is not a whole number from 1")),
        }
        let file: ProjectFile = serde_json::from_value(value)
            .map_err(|e| damaged(format!("the project file is not laid out as expected ({e})")))?;
        file.into_project()
    }
}

impl ProjectFile {
    fn into_project(self) -> Result<Project, StorageError> {
        if self.ppq != PPQ {
            return Err(damaged(format!(
                "it counts {} ticks to a quarter note, and SAW counts {PPQ}",
                self.ppq
            )));
        }
        let time_signature = TimeSignature::try_new(self.time_signature.numerator, self.time_signature.denominator)
            .map_err(|e| damaged(e.to_string()))?;
        if !(MIN_TEMPO..=MAX_TEMPO).contains(&self.tempo_bpm) {
            return Err(damaged(format!(
                "the tempo is {} bpm; it must be {MIN_TEMPO} to {MAX_TEMPO}",
                self.tempo_bpm
            )));
        }
        if !(1..=MAX_BARS).contains(&self.length_bars) {
            return Err(damaged(format!(
                "the length is {} bars; it must be 1 to {MAX_BARS}",
                self.length_bars
            )));
        }
        let length_ticks = self.length_bars as u64 * time_signature.ticks_per_bar();
        let loop_range = (self.loop_range.start_tick, self.loop_range.end_tick);
        if loop_range.0 >= loop_range.1 || loop_range.1 > length_ticks {
            return Err(damaged("the loop does not lie inside the project"));
        }

        if self.next_id > MAX_FILE_COUNTER {
            return Err(damaged("its id counter is too large"));
        }
        let placed = self.tracks.iter().flat_map(|t| &t.placements).map(|p| p.start_tick);
        let clip_lengths = self.clips.iter().map(|c| c.length_ticks);
        if placed.chain(clip_lengths).any(|ticks| ticks > MAX_FILE_TICKS) {
            return Err(damaged("a clip is placed too late or is too long"));
        }

        // Tracks and clips draw their ids from one counter.
        let mut ids = HashSet::new();
        let all_ids = self.tracks.iter().map(|t| t.id).chain(self.clips.iter().map(|c| c.id));
        for id in all_ids {
            if !ids.insert(id) {
                return Err(damaged(format!("two tracks or clips share the id {id}")));
            }
            if id >= self.next_id {
                return Err(damaged("its id counter would give out an id already in use"));
            }
        }

        let mut clips = Vec::with_capacity(self.clips.len());
        for clip in self.clips {
            clips.push((ClipId(clip.id), clip.into_clip()?));
        }
        let mut tracks = Vec::with_capacity(self.tracks.len());
        for track in self.tracks {
            for placement in &track.placements {
                if !clips.iter().any(|(id, _)| id.0 == placement.clip) {
                    return Err(damaged(format!(
                        "track \"{}\" places clip {}, which is not in the file",
                        track.name, placement.clip
                    )));
                }
            }
            tracks.push(Track {
                id: TrackId(track.id),
                name: track.name,
                placements: track
                    .placements
                    .iter()
                    .map(|p| ClipPlacement {
                        clip: ClipId(p.clip),
                        start_tick: p.start_tick,
                    })
                    .collect(),
            });
        }

        Ok(Project {
            tempo_bpm: self.tempo_bpm,
            time_signature,
            clips,
            tracks,
            length_bars: self.length_bars,
            loop_range,
            next_id: self.next_id,
        })
    }
}

impl ClipFile {
    fn into_clip(self) -> Result<Clip, StorageError> {
        let clip = self.id;
        let mut last_id = 0;
        let mut notes = Vec::with_capacity(self.notes.len());
        for note in self.notes {
            // Notes are kept in id order (see `Clip::restore_note`), ids from 1.
            if note.id <= last_id {
                return Err(damaged(format!("the notes of clip {clip} are not in order of their ids")));
            }
            last_id = note.id;
            let wrong = if note.pitch > MIDI_MAX {
                Some(format!("pitch {}", note.pitch))
            } else if note.velocity > MIDI_MAX {
                Some(format!("velocity {}", note.velocity))
            } else if note.duration_ticks < 1 {
                Some("no length".to_string())
            } else if note.duration_ticks > MAX_FILE_TICKS {
                Some("a length that is too long".to_string())
            } else {
                None
            };
            if let Some(wrong) = wrong {
                return Err(damaged(format!("a note in clip {clip} has {wrong}")));
            }
            if note.start_tick >= self.length_ticks {
                return Err(damaged(format!("a note in clip {clip} starts outside the clip")));
            }
            notes.push((
                NoteId(note.id),
                Note::new(note.pitch, note.start_tick, note.duration_ticks, note.velocity),
            ));
        }
        if self.next_note_id > MAX_FILE_COUNTER {
            return Err(damaged(format!("the note counter of clip {clip} is too large")));
        }
        if self.next_note_id <= last_id {
            return Err(damaged(format!(
                "the note counter of clip {clip} would give out an id already in use"
            )));
        }
        Ok(Clip {
            length_ticks: self.length_ticks,
            content: ClipContent::Midi { notes },
            next_note_id: self.next_note_id,
        })
    }
}

/// Save `project` in the project folder `folder`, making the folder if it
/// is not there. A save that fails leaves the last one whole, and anything
/// else in the folder is left alone.
pub fn save(folder: &Path, project: &Project) -> Result<(), StorageError> {
    write_whole(folder, PROJECT_FILE, &project.to_file_text())
}

/// Write `text` as the file `file_name` in the project folder `folder`,
/// making the folder if it is not there. The text is written under another
/// name, flushed to disk and moved into place, so a write that fails leaves
/// the file as it was.
fn write_whole(folder: &Path, file_name: &str, text: &str) -> Result<(), StorageError> {
    let not_written = |e: std::io::Error| StorageError::NotWritten(e.to_string());
    if folder.exists() && !folder.is_dir() {
        return Err(StorageError::NotWritten(
            "there is a file of that name, which is not a project folder".to_string(),
        ));
    }
    fs::create_dir_all(folder).map_err(not_written)?;
    let unfinished = folder.join(format!("{file_name}.saving"));
    let written = File::create(&unfinished)
        .and_then(|mut file| {
            file.write_all(text.as_bytes())?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(&unfinished, folder.join(file_name)));
    written.map_err(|e| {
        let _ = fs::remove_file(&unfinished);
        not_written(e)
    })
}

/// Open the project saved in the project folder `folder`.
pub fn open(folder: &Path) -> Result<Project, StorageError> {
    let bytes = fs::read(folder.join(PROJECT_FILE)).map_err(|e| match e.kind() {
        // No folder, no file in it, or `folder` is itself a file.
        ErrorKind::NotFound | ErrorKind::NotADirectory => StorageError::NotAProject,
        _ => StorageError::NotRead(e.to_string()),
    })?;
    let text = String::from_utf8(bytes).map_err(|_| damaged("the project file is not text"))?;
    Project::from_file_text(&text)
}

/// A project's name: its folder's name, without the `.saw`.
pub fn project_name(folder: &Path) -> String {
    let named = if folder.extension().is_some_and(|e| e == FOLDER_EXTENSION) {
        folder.file_stem()
    } else {
        folder.file_name()
    };
    named.unwrap_or(folder.as_os_str()).to_string_lossy().into_owned()
}

/// Note in the file `marker` that `folder` is the project last saved or
/// opened, for the next launch to reopen. A failure is not worth stopping
/// for: the app then simply starts on a new project next time.
pub fn remember_last(marker: &Path, folder: &Path) {
    let Some(folder) = folder.to_str() else {
        return;
    };
    if let Some(parent) = marker.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(marker, folder);
}

/// The project folder `remember_last` noted in `marker`, if any.
pub fn last_project(marker: &Path) -> Option<PathBuf> {
    let noted = fs::read_to_string(marker).ok()?;
    let noted = noted.trim();
    (!noted.is_empty()).then(|| PathBuf::from(noted))
}

/// Forget the project noted in `marker`.
pub fn forget_last(marker: &Path) {
    let _ = fs::remove_file(marker);
}
