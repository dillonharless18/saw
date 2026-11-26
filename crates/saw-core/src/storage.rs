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
    Clip, ClipContent, ClipId, ClipPlacement, Key, MAX_BARS, MAX_TEMPO, MAX_TICKS, MIDI_MAX, MIN_TEMPO, Note, NoteId, PPQ,
    Project, REST_VOLUME, Sound, TimeSignature, Track, TrackId,
};

/// The file inside a project folder that holds the project.
pub const PROJECT_FILE: &str = "project.json";
/// What a project folder's name ends in.
pub const FOLDER_EXTENSION: &str = "saw";

/// What `format` says in every project file.
const FORMAT: &str = "saw-project";
/// The file format this version writes, and the newest it reads.
const VERSION: u64 = 1;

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
    NewerVersion {
        found: u64,
        /// The newest version of that kind of file this app reads.
        supported: u64,
    },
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
            StorageError::NewerVersion { found, supported } => write!(
                f,
                "it was made by a newer version of SAW (file format {found}; this version reads up to {supported})"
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
    /// The key, or null for none. Absent from files saved before projects had one.
    #[serde(default)]
    key: Option<KeyFile>,
    /// Whether any track's notes are drawn behind another's. Absent from files saved before this could be turned off.
    #[serde(default = "yes")]
    others_shown: bool,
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
struct KeyFile {
    /// 0 is C, 11 is B.
    root: u8,
    /// A scale's id, from the table of scales.
    scale: String,
}

#[derive(Serialize, Deserialize)]
struct TrackFile {
    id: u32,
    name: String,
    /// What its notes are played with. Absent from files saved before tracks had sounds: they were all synths.
    #[serde(default = "synth")]
    sound: String,
    // How it is heard and shown. Absent from files saved before tracks had such settings.
    #[serde(default)]
    muted: bool,
    #[serde(default)]
    soloed: bool,
    #[serde(default = "rest_volume")]
    volume: f32,
    #[serde(default = "yes")]
    shown_on_others: bool,
    #[serde(default = "yes")]
    shows_others: bool,
    placements: Vec<PlacementFile>,
}

/// What a file that does not say gets for a setting that is on unless turned off.
fn yes() -> bool {
    true
}

fn synth() -> String {
    Sound::Synth.id().to_string()
}

fn rest_volume() -> f32 {
    REST_VOLUME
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
        let file = ProjectFile {
            format: FORMAT.to_string(),
            version: VERSION,
            ppq: PPQ,
            tempo_bpm: self.tempo_bpm,
            time_signature: self.time_signature.into(),
            length_bars: self.length_bars,
            loop_range: self.loop_range.into(),
            key: self.key.map(KeyFile::from),
            others_shown: self.others_shown,
            tracks: self.tracks.iter().map(TrackFile::from).collect(),
            clips: self.clips.iter().map(ClipFile::from).collect(),
            next_id: self.next_id,
        };
        file_text(&file, &PROJECT_KIND)
    }

    /// The project a project file's text describes. Everything in it is
    /// checked, since the file may have been edited or cut short: what comes
    /// back keeps every rule a project made in the app keeps.
    pub fn from_file_text(text: &str) -> Result<Project, StorageError> {
        let file: ProjectFile = parse_file(text, &PROJECT_KIND)?;
        file.into_project()
    }
}

impl From<TimeSignature> for TimeSignatureFile {
    fn from(time_signature: TimeSignature) -> Self {
        TimeSignatureFile {
            numerator: time_signature.numerator,
            denominator: time_signature.denominator,
        }
    }
}

impl From<(u64, u64)> for LoopFile {
    fn from((start_tick, end_tick): (u64, u64)) -> Self {
        LoopFile { start_tick, end_tick }
    }
}

impl From<Key> for KeyFile {
    fn from(key: Key) -> Self {
        KeyFile {
            root: key.root(),
            scale: key.scale().id.to_string(),
        }
    }
}

impl From<&Track> for TrackFile {
    fn from(track: &Track) -> Self {
        TrackFile {
            id: track.id.0,
            name: track.name.clone(),
            sound: track.sound.id().to_string(),
            muted: track.muted,
            soloed: track.soloed,
            volume: track.volume,
            shown_on_others: track.shown_on_others,
            shows_others: track.shows_others,
            placements: track.placements.iter().map(PlacementFile::from).collect(),
        }
    }
}

impl From<&ClipPlacement> for PlacementFile {
    fn from(placement: &ClipPlacement) -> Self {
        PlacementFile {
            clip: placement.clip.0,
            start_tick: placement.start_tick,
        }
    }
}

impl From<&(ClipId, Clip)> for ClipFile {
    fn from((id, clip): &(ClipId, Clip)) -> Self {
        ClipFile {
            id: id.0,
            length_ticks: clip.length_ticks,
            notes: clip.notes().iter().map(NoteFile::from).collect(),
            next_note_id: clip.next_note_id,
        }
    }
}

impl From<&(NoteId, Note)> for NoteFile {
    fn from((id, note): &(NoteId, Note)) -> Self {
        NoteFile {
            id: id.0,
            pitch: note.pitch,
            start_tick: note.start_tick,
            duration_ticks: note.duration_ticks,
            velocity: note.velocity,
        }
    }
}

fn file_text(file: &impl Serialize, kind: &FileKind) -> String {
    let mut text =
        serde_json::to_string_pretty(file).unwrap_or_else(|e| panic!("a {} is plain data: {e:?}", kind.called));
    text.push('\n');
    text
}

/// One of the kinds of file in a project folder: what it is called in
/// messages, what its `format` says, and the newest version this app reads.
struct FileKind {
    called: &'static str,
    format: &'static str,
    version: u64,
    /// What JSON that does not name this format is refused as.
    not_one: fn() -> StorageError,
}

const PROJECT_KIND: FileKind = FileKind {
    called: "project file",
    format: FORMAT,
    version: VERSION,
    not_one: || StorageError::NotAProject,
};

/// Read `text` as a file of `kind`: JSON that names that format and a
/// version this app reads, laid out as `T`.
fn parse_file<T: serde::de::DeserializeOwned>(text: &str, kind: &FileKind) -> Result<T, StorageError> {
    let value = read_json(text, kind)?;
    if !names_format(&value, kind.format) {
        return Err((kind.not_one)());
    }
    check_version_before_anything_else(&value, kind.version)?;
    lay_out(value, kind)
}

fn read_json(text: &str, kind: &FileKind) -> Result<Value, StorageError> {
    let called = kind.called;
    if text.trim().is_empty() {
        return Err(damaged(format!("the {called} is empty")));
    }
    serde_json::from_str(text).map_err(|e| {
        damaged(format!(
            "the {called} stops making sense at line {}, column {}",
            e.line(),
            e.column()
        ))
    })
}

fn names_format(value: &Value, format: &str) -> bool {
    value.get("format").and_then(Value::as_str) == Some(format)
}

fn check_version_before_anything_else(value: &Value, newest_version: u64) -> Result<(), StorageError> {
    match value.get("version").and_then(Value::as_u64) {
        Some(found) if found > newest_version => Err(StorageError::NewerVersion {
            found,
            supported: newest_version,
        }),
        Some(1..) => Ok(()),
        _ => Err(damaged("the file format version is not a whole number from 1")),
    }
}

fn lay_out<T: serde::de::DeserializeOwned>(value: Value, kind: &FileKind) -> Result<T, StorageError> {
    serde_json::from_value(value).map_err(|e| damaged(format!("the {} is not laid out as expected ({e})", kind.called)))
}

impl ProjectFile {
    fn into_project(self) -> Result<Project, StorageError> {
        check_ticks_per_quarter_note(self.ppq)?;
        let time_signature = self.time_signature.into_time_signature()?;
        check_tempo(self.tempo_bpm)?;
        check_length(self.length_bars)?;
        let loop_range = self.loop_range.inside(project_length_ticks(self.length_bars, time_signature))?;

        check_id_counter(self.next_id)?;
        check_ticks_within_reach(&self.tracks, &self.clips)?;
        check_ids_given_out_once(ids_drawn_from_the_shared_counter(&self.tracks, &self.clips), self.next_id)?;
        let clips = into_clips(self.clips)?;
        let tracks = into_tracks(self.tracks, &clips)?;
        let key = self.key.map(KeyFile::into_key).transpose()?;

        Ok(Project {
            tempo_bpm: self.tempo_bpm,
            time_signature,
            clips,
            tracks,
            length_bars: self.length_bars,
            loop_range,
            key,
            others_shown: self.others_shown,
            next_id: self.next_id,
        })
    }
}

fn check_ticks_per_quarter_note(ppq: u64) -> Result<(), StorageError> {
    if ppq != PPQ {
        return Err(damaged(format!("it counts {ppq} ticks to a quarter note, and SAW counts {PPQ}")));
    }
    Ok(())
}

impl TimeSignatureFile {
    fn into_time_signature(self) -> Result<TimeSignature, StorageError> {
        TimeSignature::try_new(self.numerator, self.denominator).map_err(|e| damaged(e.to_string()))
    }
}

fn check_tempo(tempo_bpm: f64) -> Result<(), StorageError> {
    if !(MIN_TEMPO..=MAX_TEMPO).contains(&tempo_bpm) {
        return Err(damaged(format!("the tempo is {tempo_bpm} bpm; it must be {MIN_TEMPO} to {MAX_TEMPO}")));
    }
    Ok(())
}

fn check_length(length_bars: u32) -> Result<(), StorageError> {
    if !(1..=MAX_BARS).contains(&length_bars) {
        return Err(damaged(format!("the length is {length_bars} bars; it must be 1 to {MAX_BARS}")));
    }
    Ok(())
}

fn project_length_ticks(length_bars: u32, time_signature: TimeSignature) -> u64 {
    length_bars as u64 * time_signature.ticks_per_bar()
}

impl LoopFile {
    fn lies_inside(&self, length_ticks: u64) -> bool {
        self.start_tick < self.end_tick && self.end_tick <= length_ticks
    }

    fn inside(&self, length_ticks: u64) -> Result<(u64, u64), StorageError> {
        if !self.lies_inside(length_ticks) {
            return Err(damaged("the loop does not lie inside the project"));
        }
        Ok((self.start_tick, self.end_tick))
    }
}

fn check_id_counter(next_id: u32) -> Result<(), StorageError> {
    if next_id > MAX_FILE_COUNTER {
        return Err(damaged("its id counter is too large"));
    }
    Ok(())
}

fn check_ticks_within_reach(tracks: &[TrackFile], clips: &[ClipFile]) -> Result<(), StorageError> {
    let placed = tracks.iter().flat_map(|t| &t.placements).map(|p| p.start_tick);
    let clip_lengths = clips.iter().map(|c| c.length_ticks);
    if placed.chain(clip_lengths).any(|ticks| ticks > MAX_TICKS) {
        return Err(damaged("a clip is placed too late or is too long"));
    }
    Ok(())
}

fn ids_drawn_from_the_shared_counter<'a>(
    tracks: &'a [TrackFile],
    clips: &'a [ClipFile],
) -> impl Iterator<Item = u32> + 'a {
    tracks.iter().map(|t| t.id).chain(clips.iter().map(|c| c.id))
}

fn check_ids_given_out_once(ids: impl Iterator<Item = u32>, next_id: u32) -> Result<(), StorageError> {
    let mut seen = HashSet::new();
    for id in ids {
        if !seen.insert(id) {
            return Err(damaged(format!("two tracks or clips share the id {id}")));
        }
        if id >= next_id {
            return Err(damaged("its id counter would give out an id already in use"));
        }
    }
    Ok(())
}

fn into_clips(clips: Vec<ClipFile>) -> Result<Vec<(ClipId, Clip)>, StorageError> {
    clips.into_iter().map(|clip| Ok((ClipId(clip.id), clip.into_clip()?))).collect()
}

fn into_tracks(tracks: Vec<TrackFile>, clips: &[(ClipId, Clip)]) -> Result<Vec<Track>, StorageError> {
    let mut done: Vec<Track> = Vec::with_capacity(tracks.len());
    for track in tracks {
        let track = track.into_track(&done, clips)?;
        done.push(track);
    }
    Ok(done)
}

impl TrackFile {
    fn into_track(self, earlier: &[Track], clips: &[(ClipId, Clip)]) -> Result<Track, StorageError> {
        self.check_name_tells_it_apart(earlier)?;
        let placed = self.placed_clips(clips)?;
        self.check_volume()?;
        let sound = self.sound()?;
        self.check_sound_plays_every_note(sound, &placed)?;
        Ok(Track {
            id: TrackId(self.id),
            name: self.name,
            sound,
            muted: self.muted,
            soloed: self.soloed,
            volume: self.volume,
            shown_on_others: self.shown_on_others,
            shows_others: self.shows_others,
            placements: self.placements.iter().map(ClipPlacement::from).collect(),
        })
    }

    fn is_unnamed(&self) -> bool {
        self.name.trim().is_empty()
    }

    fn check_name_tells_it_apart(&self, earlier: &[Track]) -> Result<(), StorageError> {
        if self.is_unnamed() {
            return Err(damaged(format!("track {} has no name", self.id)));
        }
        if earlier.iter().any(|track| track.name == self.name) {
            return Err(damaged(format!("two tracks are called \"{}\"", self.name)));
        }
        Ok(())
    }

    fn placed_clips<'c>(&self, clips: &'c [(ClipId, Clip)]) -> Result<Vec<&'c Clip>, StorageError> {
        self.placements
            .iter()
            .map(|placement| {
                let clip = clips.iter().find(|(id, _)| id.0 == placement.clip).map(|(_, clip)| clip);
                clip.ok_or_else(|| {
                    damaged(format!(
                        "track \"{}\" places clip {}, which is not in the file",
                        self.name, placement.clip
                    ))
                })
            })
            .collect()
    }

    fn check_volume(&self) -> Result<(), StorageError> {
        if !volume_in_range(self.volume) {
            return Err(damaged(format!(
                "track \"{}\" has a volume of {}, which is not from 0 to 1",
                self.name, self.volume
            )));
        }
        Ok(())
    }

    fn sound(&self) -> Result<Sound, StorageError> {
        Sound::with_id(&self.sound).ok_or_else(|| {
            damaged(format!(
                "track \"{}\" has the sound \"{}\", which this version of SAW does not have",
                self.name, self.sound
            ))
        })
    }

    fn check_sound_plays_every_note(&self, sound: Sound, placed: &[&Clip]) -> Result<(), StorageError> {
        let mut notes = placed.iter().flat_map(|clip| clip.notes());
        if let Some((_, note)) = notes.find(|(_, note)| !sound.plays(note.pitch)) {
            return Err(damaged(format!(
                "drum track \"{}\" has a note of pitch {}, which is none of the kit's pads",
                self.name, note.pitch
            )));
        }
        Ok(())
    }
}

fn volume_in_range(volume: f32) -> bool {
    (0.0..=REST_VOLUME).contains(&volume)
}

impl From<&PlacementFile> for ClipPlacement {
    fn from(placement: &PlacementFile) -> Self {
        ClipPlacement {
            clip: ClipId(placement.clip),
            start_tick: placement.start_tick,
        }
    }
}

impl KeyFile {
    fn into_key(self) -> Result<Key, StorageError> {
        Key::named(self.root, &self.scale).map_err(|e| damaged(format!("its key is not one there is ({e})")))
    }
}

impl ClipFile {
    fn into_clip(self) -> Result<Clip, StorageError> {
        let clip = self.id;
        let mut last_id = 0;
        let mut notes = Vec::with_capacity(self.notes.len());
        for note in self.notes {
            let (id, note) = note.into_note(clip, last_id)?;
            last_id = id.0;
            notes.push((id, note));
        }
        check_note_counter(clip, self.next_note_id, last_id)?;
        Ok(Clip {
            length_ticks: self.length_ticks,
            content: ClipContent::Midi { notes },
            next_note_id: self.next_note_id,
        })
    }
}

fn check_note_counter(clip: u32, next_note_id: u32, last_id: u32) -> Result<(), StorageError> {
    if next_note_id > MAX_FILE_COUNTER {
        return Err(damaged(format!("the note counter of clip {clip} is too large")));
    }
    if next_note_id <= last_id {
        return Err(damaged(format!("the note counter of clip {clip} would give out an id already in use")));
    }
    Ok(())
}

impl NoteFile {
    fn into_note(self, clip: u32, last_id: u32) -> Result<(NoteId, Note), StorageError> {
        if !self.comes_after(last_id) {
            return Err(damaged(format!("the notes of clip {clip} are not in order of their ids")));
        }
        if let Some(fault) = self.fault() {
            return Err(damaged(format!("a note in clip {clip} has {fault}")));
        }
        if !self.starts_within_reach() {
            return Err(damaged(format!("a note in clip {clip} starts too late")));
        }
        Ok((
            NoteId(self.id),
            Note::new(self.pitch, self.start_tick, self.duration_ticks, self.velocity),
        ))
    }

    fn comes_after(&self, last_id: u32) -> bool {
        self.id > last_id
    }

    fn fault(&self) -> Option<String> {
        if self.pitch > MIDI_MAX {
            return Some(format!("pitch {}", self.pitch));
        }
        if self.velocity > MIDI_MAX {
            return Some(format!("velocity {}", self.velocity));
        }
        if self.duration_ticks < 1 {
            return Some("no length".to_string());
        }
        if self.duration_ticks > MAX_TICKS {
            return Some("a length that is too long".to_string());
        }
        None
    }

    fn starts_within_reach(&self) -> bool {
        self.start_tick <= MAX_TICKS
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
    if is_taken_by_a_file(folder) {
        return Err(StorageError::NotWritten(
            "there is a file of that name, which is not a project folder".to_string(),
        ));
    }
    fs::create_dir_all(folder).map_err(not_written)?;
    let unfinished = folder.join(format!("{file_name}{UNFINISHED_SUFFIX}"));
    write_beside_then_move_into_place(&unfinished, &folder.join(file_name), text).map_err(|e| {
        let _ = fs::remove_file(&unfinished);
        not_written(e)
    })
}

const UNFINISHED_SUFFIX: &str = ".saving";

fn is_taken_by_a_file(folder: &Path) -> bool {
    folder.exists() && !folder.is_dir()
}

fn write_beside_then_move_into_place(unfinished: &Path, finished: &Path, text: &str) -> std::io::Result<()> {
    write_and_flush_to_disk(unfinished, text)?;
    fs::rename(unfinished, finished)
}

fn write_and_flush_to_disk(path: &Path, text: &str) -> std::io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()
}

fn not_written(e: std::io::Error) -> StorageError {
    StorageError::NotWritten(e.to_string())
}

/// Open the project saved in the project folder `folder`.
pub fn open(folder: &Path) -> Result<Project, StorageError> {
    let bytes = fs::read(folder.join(PROJECT_FILE)).map_err(|e| {
        if means_no_project_there(e.kind()) {
            StorageError::NotAProject
        } else {
            not_read(e)
        }
    })?;
    Project::from_file_text(&as_text(bytes, &PROJECT_KIND)?)
}

fn means_no_project_there(kind: ErrorKind) -> bool {
    matches!(kind, ErrorKind::NotFound | ErrorKind::NotADirectory)
}

fn not_read(e: std::io::Error) -> StorageError {
    StorageError::NotRead(e.to_string())
}

fn as_text(bytes: Vec<u8>, kind: &FileKind) -> Result<String, StorageError> {
    String::from_utf8(bytes).map_err(|_| damaged(format!("the {} is not text", kind.called)))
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

/// The file inside a project folder that holds the conversation with Claude.
pub const CHAT_FILE: &str = "chat.json";

const CHAT_KIND: FileKind = FileKind {
    called: "chat file",
    format: "saw-chat",
    version: 1,
    not_one: || damaged("the chat file is not a SAW chat file"),
};

/// Who an entry in the conversation is from. A notice is the app speaking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Speaker {
    User,
    Claude,
    Notice,
}

/// One entry of a saved conversation: what was said, and the cards it
/// carried as they stood when it was saved. Only what the user saw is kept;
/// what the model saw (tool calls, context) is not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatEntry {
    pub from: Speaker,
    pub text: String,
    /// The proposal this entry produced, if it wrote notes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal: Option<PastProposal>,
    /// The changes to the project's settings this entry made, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<PastSettingsChange>,
}

/// How a proposal ended. One still open when the chat was saved counts as
/// discarded: an open proposal is not saved with the project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "lowercase")]
pub enum PastProposal {
    /// Applied: which variation, if it offered several, and how many notes it added.
    Accepted { variation: Option<String>, added: u32 },
    Discarded,
}

/// A change Claude made to the project's settings: what changed, in words,
/// and whether it had been undone when the chat was saved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PastSettingsChange {
    pub changes: Vec<String>,
    pub undone: bool,
}

#[derive(Serialize)]
struct ChatFileOut<'a> {
    format: &'static str,
    version: u64,
    entries: &'a [ChatEntry],
}

#[derive(Deserialize)]
struct ChatFileIn {
    entries: Vec<ChatEntry>,
}

/// Save the conversation in the project folder `folder`, in place of any saved there before.
pub fn save_chat(folder: &Path, entries: &[ChatEntry]) -> Result<(), StorageError> {
    let file = ChatFileOut {
        format: CHAT_KIND.format,
        version: CHAT_KIND.version,
        entries,
    };
    write_whole(folder, CHAT_FILE, &file_text(&file, &CHAT_KIND))
}

/// The conversation saved in the project folder `folder`: empty if none was.
pub fn open_chat(folder: &Path) -> Result<Vec<ChatEntry>, StorageError> {
    let Some(bytes) = read_if_there(&folder.join(CHAT_FILE))? else {
        return Ok(Vec::new());
    };
    let file: ChatFileIn = parse_file(&as_text(bytes, &CHAT_KIND)?, &CHAT_KIND)?;
    Ok(file.entries)
}

fn read_if_there(path: &Path) -> Result<Option<Vec<u8>>, StorageError> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(not_read(e)),
    }
}
