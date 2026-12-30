use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::SystemTime;

use serde::de::{IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

mod backups;
mod safety_copy;
mod taught_sounds;
mod versions;

pub use backups::{BACKUPS_FOLDER, BACKUPS_KEPT, BackupName, LocalTime, backup_label, backup_name_free, backups_beyond_kept, backups_newest_first};

pub use safety_copy::{
    ConversationKept, SAFETY_COPY_FILE, SAFETY_COPY_FILE_LIMIT, SAFETY_COPY_FOLDER, SafetyCopy, safety_copy_from_saved_bytes, safety_copy_text,
};

pub use taught_sounds::{
    TAUGHT_SOUNDS_FILE, TaughtSoundsRead, taught_sounds_from_text, taught_sounds_read_from_bytes, taught_sounds_read_from_text,
    taught_sounds_text, taught_sounds_text_to_keep,
};
pub use taught_sounds::TAUGHT_SOUNDS_FILE_LIMIT;
pub use versions::{
    LONGEST_VERSION_NAME, NameRefused, VERSION_FILE, VERSION_FILE_LIMIT, VERSIONS_FOLDER, VersionRead, version_name_checked, version_read_from_bytes, version_text,
};

use crate::base64;
use crate::sections::{Section, SectionId, Sections};
use crate::clock::FrameClock;
use crate::commands::{clip_lengths, section_refusal_words, clips_overlap_on, looped_clip_shorter_than_a_beat};
use crate::sound_settings::tweak_kept;
use crate::saved_set_aside::{KeptFile, items_held, kept_from_files};
use crate::set_aside::SetAside;
use crate::stress_overrides::StressOverrides;
use crate::syllable_splits::SyllableSplits;
use crate::word_ways::WordWays;
use crate::place_stresses::PlaceStresses;
use crate::word_stresses::WordStresses;
use crate::{
    Automated, AutomationPoint, ControlId, Curve, CurveRefusal, EffectSlot, EffectSlotId, KnobCurve, Lyric, ReverbLeftBehind, TrackAutomation, is_straight,
    AudioSource, Clip, Fades, ProjectLens, Tone, ClipContent, ClipId, ClipPlacement, Cycling, GlideTime, Metronome, CountInSwitch, Key, MAX_AUDIO_TIMES_THROUGH, MAX_BARS, MAX_GLIDE_MS, MAX_COUNTER, MAX_CURVES_ON_AN_EFFECT, MAX_EFFECTS, MAX_HEARD_NOTES, MAX_TEMPO, MAX_TICKS, MAX_TRACKS, MIDI_MAX, MIN_TEMPO, Note, NoteId, PPQ,
    HARD_SIDE, LOUDEST_SEND, Send, SendAmount, MASTER_AT_REST, MASTER_RANGE, Pad, Pan, PluginRef, Project, REST_VOLUME, Strip, StripKey, Bus, BusId, MAX_BUSES, Output, RecordInput, Grid, ToolbarItem, TrackHeads, PaneWidths, SONG_MAP_HEIGHT_AS_BUILT, SINE_HARMONICS, Sound, SoundSettings, TimeSignature, Track, TrackColour, TrackId, TrackKind, Wave,
};

pub const PROJECT_FILE: &str = "project.json";
pub const FOLDER_EXTENSION: &str = "saw";

const PROJECT_FORMAT: &str = "saw-project";
const PROJECT_VERSION: u64 = 21;

const PROJECT_VERSION_BEFORE_KEEP_AI_OUT: u64 = 20;

#[derive(Debug, Clone, PartialEq)]
pub enum StorageError {
    NotAProject,
    NotRead(String),
    NewerVersion {
        found: u64,
        supported: u64,
    },
    Damaged(String),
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

#[derive(Serialize, Deserialize)]
struct ProjectFile {
    format: String,
    version: u64,
    #[serde(rename = "ppq")]
    ticks_per_quarter_note: u64,
    tempo_bpm: f64,
    time_signature: TimeSignatureFile,
    length_bars: u32,
    #[serde(rename = "loop")]
    loop_range: LoopFile,
    #[serde(default = "on_unless_turned_off", skip_serializing_if = "is_on")]
    cycle_on: bool,
    #[serde(default)]
    key: Option<KeyFile>,
    #[serde(default = "on_unless_turned_off")]
    others_shown: bool,
    #[serde(default, skip_serializing_if = "is_off")]
    clips_shown: bool,
    #[serde(default, skip_serializing_if = "is_off")]
    sound_menus: bool,
    #[serde(default, skip_serializing_if = "is_a_sixteenth")]
    grid: Grid,
    #[serde(default, deserialize_with = "crate::toolbar::known_items_only", skip_serializing_if = "Vec::is_empty")]
    toolbar_hidden: Vec<ToolbarItem>,
    #[serde(default, deserialize_with = "crate::lenient_read::read_or_default", skip_serializing_if = "all_shown")]
    track_heads: TrackHeadsFile,
    #[serde(default, deserialize_with = "crate::lenient_read::read_or_default", skip_serializing_if = "at_their_defaults")]
    pane_widths: PaneWidthsFile,
    #[serde(default = "crate::layout::song_map_height_as_built", deserialize_with = "crate::layout::song_map_height_or_as_built", skip_serializing_if = "is_as_built")]
    song_map_height: u16,
    #[serde(default, skip_serializing_if = "records_keys")]
    record_input: RecordInput,
    #[serde(default, skip_serializing_if = "is_off")]
    key_snap: bool,
    #[serde(default, skip_serializing_if = "is_off")]
    metronome_on: bool,
    #[serde(default, skip_serializing_if = "is_off")]
    count_in_off: bool,
    #[serde(default, skip_serializing_if = "is_off")]
    record_snap: bool,
    #[serde(default, deserialize_with = "crate::lenient_read::read_or_default", skip_serializing_if = "Option::is_none")]
    lens: Option<ProjectLens>,
    #[serde(default, deserialize_with = "crate::lenient_read::read_or_default", skip_serializing_if = "Option::is_none")]
    tone: Option<Tone>,
    #[serde(default, deserialize_with = "crate::lenient_read::read_or_default", skip_serializing_if = "WordStresses::is_empty")]
    word_stresses: WordStresses,
    #[serde(default, deserialize_with = "crate::lenient_read::read_or_default", skip_serializing_if = "StressOverrides::is_empty")]
    stress_overrides: StressOverrides,
    #[serde(default, deserialize_with = "crate::lenient_read::read_or_default", skip_serializing_if = "SyllableSplits::is_empty")]
    syllable_splits: SyllableSplits,
    #[serde(default, deserialize_with = "crate::lenient_read::read_or_default", skip_serializing_if = "WordWays::is_empty")]
    word_ways: WordWays,
    #[serde(default, deserialize_with = "crate::lenient_read::read_or_default", skip_serializing_if = "PlaceStresses::is_empty")]
    place_stresses: PlaceStresses,
    #[serde(default = "master_at_rest", skip_serializing_if = "master_is_at_rest")]
    master_volume: u8,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    master_volume_curve: Vec<PointFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    master_effects: Vec<EffectFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    buses: Vec<BusFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    sections: Vec<SectionFile>,
    tracks: Vec<TrackFile>,
    clips: Vec<ClipFile>,
    next_id: u32,
}

#[derive(Serialize, Deserialize)]
struct SectionFile {
    id: u32,
    name: String,
    start_tick: u64,
    end_tick: u64,
}

impl From<&Section> for SectionFile {
    fn from(section: &Section) -> Self {
        SectionFile { id: section.id.0, name: section.name.clone(), start_tick: section.start_tick, end_tick: section.end_tick }
    }
}

fn into_sections(listed: Vec<SectionFile>) -> Result<Sections, StorageError> {
    let sections = listed.into_iter().map(|file| Section { id: SectionId(file.id), name: file.name, start_tick: file.start_tick, end_tick: file.end_tick }).collect();
    Sections::read(sections).map_err(|refusal| damaged(format!("its sections: {}", section_refusal_words(&refusal))))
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
    root: u8,
    #[serde(rename = "scale")]
    scale_id: String,
}

#[derive(Serialize, Deserialize)]
struct TrackFile {
    id: u32,
    name: String,
    #[serde(default, skip_serializing_if = "KindFile::is_instrument")]
    kind: KindFile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sound: Option<String>,
    #[serde(default)]
    muted: bool,
    #[serde(default)]
    soloed: bool,
    #[serde(default = "rest_volume")]
    volume: f32,
    #[serde(default = "on_unless_turned_off")]
    shown_on_others: bool,
    #[serde(default = "on_unless_turned_off")]
    shows_others: bool,
    #[serde(default, skip_serializing_if = "is_off")]
    folded: bool,
    #[serde(default)]
    colour: Option<TrackColour>,
    #[serde(default = "glide_ms_at_rest", skip_serializing_if = "glide_ms_is_at_rest")]
    glide_ms: u64,
    #[serde(default, skip_serializing_if = "is_centred")]
    pan: i8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    instrument: Option<PluginFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    effects: Vec<EffectFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    output_bus: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    sends: Vec<SendFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    volume_curve: Vec<PointFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pan_curve: Vec<PointFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sound_settings: Option<SoundSettingsFile>,
    #[serde(default, skip_serializing_if = "is_off")]
    pans_as_an_instrument: bool,
    #[serde(default, skip_serializing_if = "is_off")]
    keep_ai_out: bool,
    placements: Vec<PlacementFile>,
}

#[derive(Serialize, Deserialize)]
struct BusFile {
    id: u32,
    name: String,
    #[serde(default)]
    muted: bool,
    #[serde(default)]
    soloed: bool,
    #[serde(default = "rest_volume")]
    volume: f32,
    #[serde(default, skip_serializing_if = "is_centred")]
    pan: i8,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    effects: Vec<EffectFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    sends: Vec<SendFile>,
}

#[derive(Serialize, Deserialize)]
struct SendFile {
    bus: u32,
    amount: u8,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    curve: Vec<PointFile>,
}

#[derive(Serialize, Deserialize, Clone, Copy)]
struct SoundSettingsFile {
    wave: WaveFile,
    gain: f32,
    attack_s: f32,
    decay_s: f32,
    sustain_level: f32,
    release_s: f32,
    settled_cutoff_hz: f32,
    opening_cutoff_hz: f32,
    opening_fades_s: f32,
    sine_under: f32,
    vibrato_depth: f32,
    breath: f32,
}

#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum WaveFile {
    Saw,
    TwoSaws { apart: f32 },
    Pulse { width: f32 },
    Fm { depth: f32, ratio: f32 },
    Sines { levels: [f32; SINE_HARMONICS.len()] },
}

impl From<SoundSettings> for SoundSettingsFile {
    fn from(settings: SoundSettings) -> Self {
        SoundSettingsFile {
            wave: WaveFile::from(settings.wave),
            gain: settings.gain,
            attack_s: settings.attack_s,
            decay_s: settings.decay_s,
            sustain_level: settings.sustain_level,
            release_s: settings.release_s,
            settled_cutoff_hz: settings.settled_cutoff_hz,
            opening_cutoff_hz: settings.opening_cutoff_hz,
            opening_fades_s: settings.opening_fades_s,
            sine_under: settings.sine_under,
            vibrato_depth: settings.vibrato_depth,
            breath: settings.breath,
        }
    }
}

impl From<SoundSettingsFile> for SoundSettings {
    fn from(file: SoundSettingsFile) -> Self {
        SoundSettings {
            wave: Wave::from(file.wave),
            gain: file.gain,
            attack_s: file.attack_s,
            decay_s: file.decay_s,
            sustain_level: file.sustain_level,
            release_s: file.release_s,
            settled_cutoff_hz: file.settled_cutoff_hz,
            opening_cutoff_hz: file.opening_cutoff_hz,
            opening_fades_s: file.opening_fades_s,
            sine_under: file.sine_under,
            vibrato_depth: file.vibrato_depth,
            breath: file.breath,
        }
    }
}

impl From<Wave> for WaveFile {
    fn from(wave: Wave) -> Self {
        match wave {
            Wave::Saw => WaveFile::Saw,
            Wave::TwoSaws { apart } => WaveFile::TwoSaws { apart },
            Wave::Pulse { width } => WaveFile::Pulse { width },
            Wave::Fm { depth, ratio } => WaveFile::Fm { depth, ratio },
            Wave::Sines { levels } => WaveFile::Sines { levels },
        }
    }
}

impl From<WaveFile> for Wave {
    fn from(file: WaveFile) -> Self {
        match file {
            WaveFile::Saw => Wave::Saw,
            WaveFile::TwoSaws { apart } => Wave::TwoSaws { apart },
            WaveFile::Pulse { width } => Wave::Pulse { width },
            WaveFile::Fm { depth, ratio } => Wave::Fm { depth, ratio },
            WaveFile::Sines { levels } => Wave::Sines { levels },
        }
    }
}

#[derive(Serialize, Deserialize)]
struct PointFile {
    tick: u64,
    value: f32,
    #[serde(default, skip_serializing_if = "is_straight")]
    bend: f32,
}

fn points_file(curve: &Curve) -> Vec<PointFile> {
    curve.points().iter().map(|point| PointFile { tick: point.tick, value: point.value, bend: point.bend }).collect()
}

fn curve_from(points: &[PointFile], of: Automated) -> Result<Curve, CurveRefusal> {
    Curve::checked(points.iter().map(|point| AutomationPoint { tick: point.tick, value: point.value, bend: point.bend }).collect(), of)
}

#[derive(Serialize, Deserialize)]
struct PluginFile {
    id: String,
    state: String,
}

#[derive(Serialize, Deserialize)]
struct EffectFile {
    #[serde(flatten)]
    plugin: PluginFile,
    #[serde(default = "on_unless_turned_off", skip_serializing_if = "is_on")]
    on: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    slot: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    curves: Vec<KnobCurveFile>,
}

#[derive(Serialize, Deserialize)]
struct KnobCurveFile {
    control: u32,
    points: Vec<PointFile>,
}

#[derive(Serialize, Deserialize, Clone, Copy)]
struct TrackHeadsFile {
    #[serde(default = "on_unless_turned_off")]
    pan: bool,
    #[serde(default = "on_unless_turned_off")]
    notes_behind: bool,
}

impl From<TrackHeads> for TrackHeadsFile {
    fn from(TrackHeads { pan, notes_behind }: TrackHeads) -> Self {
        TrackHeadsFile { pan, notes_behind }
    }
}

impl From<TrackHeadsFile> for TrackHeads {
    fn from(TrackHeadsFile { pan, notes_behind }: TrackHeadsFile) -> Self {
        TrackHeads { pan, notes_behind }
    }
}

impl Default for TrackHeadsFile {
    fn default() -> Self {
        TrackHeads::ALL_SHOWN.into()
    }
}

fn all_shown(heads: &TrackHeadsFile) -> bool {
    TrackHeads::from(*heads) == TrackHeads::ALL_SHOWN
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy)]
#[serde(from = "PaneWidthsKeptInTheFile")]
struct PaneWidthsFile {
    track_list: u16,
    chat: u16,
}

#[derive(Deserialize)]
struct PaneWidthsKeptInTheFile {
    #[serde(default, deserialize_with = "crate::lenient_read::read_or_default")]
    track_list: Option<u16>,
    #[serde(default, deserialize_with = "crate::lenient_read::read_or_default")]
    chat: Option<u16>,
}

impl From<PaneWidthsKeptInTheFile> for PaneWidthsFile {
    fn from(PaneWidthsKeptInTheFile { track_list, chat }: PaneWidthsKeptInTheFile) -> Self {
        PaneWidths::read_as(track_list, chat).into()
    }
}

impl From<PaneWidths> for PaneWidthsFile {
    fn from(PaneWidths { track_list, chat }: PaneWidths) -> Self {
        PaneWidthsFile { track_list, chat }
    }
}

impl From<PaneWidthsFile> for PaneWidths {
    fn from(PaneWidthsFile { track_list, chat }: PaneWidthsFile) -> Self {
        PaneWidths { track_list, chat }
    }
}

impl Default for PaneWidthsFile {
    fn default() -> Self {
        PaneWidths::DEFAULT.into()
    }
}

fn at_their_defaults(widths: &PaneWidthsFile) -> bool {
    PaneWidths::from(*widths) == PaneWidths::DEFAULT
}

fn is_as_built(height: &u16) -> bool {
    *height == SONG_MAP_HEIGHT_AS_BUILT
}

fn is_off(on: &bool) -> bool {
    !on
}

fn is_on(on: &bool) -> bool {
    *on
}

fn is_a_sixteenth(grid: &Grid) -> bool {
    *grid == Grid::Sixteenth
}

fn records_keys(input: &RecordInput) -> bool {
    *input == RecordInput::Keys
}

fn master_at_rest() -> u8 {
    MASTER_AT_REST
}

fn master_is_at_rest(percent: &u8) -> bool {
    *percent == MASTER_AT_REST
}

fn on_unless_turned_off() -> bool {
    true
}

#[derive(Serialize, Deserialize, Default, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum KindFile {
    #[default]
    Instrument,
    Audio,
}

impl KindFile {
    fn is_instrument(&self) -> bool {
        *self == KindFile::Instrument
    }

    fn of(kind: TrackKind) -> KindFile {
        match kind {
            TrackKind::Instrument(_) => KindFile::Instrument,
            TrackKind::Audio => KindFile::Audio,
        }
    }
}

const SOUND_OF_TRACKS_SAVED_BEFORE_THERE_WERE_SOUNDS: Sound = Sound::Synth;

fn rest_volume() -> f32 {
    REST_VOLUME
}

fn is_centred(pan: &i8) -> bool {
    *pan == Pan::CENTRE.towards_the_right()
}

fn glide_ms_at_rest() -> u64 {
    GlideTime::AT_REST.ms().into()
}

fn glide_ms_is_at_rest(glide_ms: &u64) -> bool {
    *glide_ms == glide_ms_at_rest()
}

#[derive(Serialize, Deserialize)]
struct PlacementFile {
    clip: u32,
    start_tick: u64,
    #[serde(default, skip_serializing_if = "plays_from_the_clips_start")]
    offset_ticks: u64,
    #[serde(default, skip_serializing_if = "does_not_loop")]
    loop_ticks: u64,
}

fn plays_from_the_clips_start(offset_ticks: &u64) -> bool {
    *offset_ticks == 0
}

fn does_not_loop(loop_ticks: &u64) -> bool {
    *loop_ticks == 0
}

#[derive(Serialize, Deserialize)]
struct ClipFile {
    id: u32,
    #[serde(default)]
    name: Option<String>,
    #[serde(default, skip_serializing_if = "ClipKindFile::is_midi")]
    kind: ClipKindFile,
    length_ticks: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    notes: Option<Vec<NoteFile>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    next_note_id: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    start_frame: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    frames: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rate: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    trimmed_frames: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fade_in_frames: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fade_out_frames: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    crossfade_frames: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rings_out_from: Option<u64>,
}

#[derive(Serialize, Deserialize, Default, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum ClipKindFile {
    #[default]
    Midi,
    Audio,
}

impl ClipKindFile {
    fn is_midi(&self) -> bool {
        *self == ClipKindFile::Midi
    }
}

pub const MAX_AUDIO_RATE: u32 = 768_000;

#[derive(Serialize, Deserialize)]
struct NoteFile {
    id: u32,
    pitch: u8,
    #[serde(rename = "start_tick")]
    start_tick_in_clip: u64,
    duration_ticks: u64,
    velocity: u8,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    lyric: String,
}

impl Project {
    pub fn to_file_text(&self) -> String {
        let file = ProjectFile {
            format: PROJECT_FORMAT.to_string(),
            version: project_version_holding(&self.tracks),
            ticks_per_quarter_note: PPQ,
            tempo_bpm: self.tempo_bpm,
            time_signature: self.time_signature.into(),
            length_bars: self.length_bars,
            loop_range: self.loop_range.into(),
            cycle_on: self.cycling.is_on(),
            key: self.key.map(KeyFile::from),
            others_shown: self.others_shown,
            clips_shown: self.clips_shown,
            sound_menus: self.sound_menus,
            grid: self.grid,
            toolbar_hidden: self.toolbar_hidden.clone(),
            track_heads: self.track_heads.into(),
            pane_widths: self.pane_widths.into(),
            song_map_height: self.song_map_height,
            record_input: self.record_input,
            key_snap: self.key_snap,
            metronome_on: self.metronome.is_on(),
            count_in_off: !self.count_in.is_on(),
            record_snap: self.record_snap,
            lens: self.lens.clone(),
            tone: self.tone.clone(),
            word_stresses: self.song_stresses.clone(),
            stress_overrides: self.stress_overrides.clone(),
            syllable_splits: self.syllable_splits.clone(),
            word_ways: self.word_ways.clone(),
            place_stresses: PlaceStresses(self.place_stresses()),
            master_volume: self.master_volume,
            master_volume_curve: points_file(&self.master_volume_curve),
            master_effects: effect_files(&self.master),
            buses: self.buses.iter().map(BusFile::from).collect(),
            sections: self.sections.in_song_order().iter().map(SectionFile::from).collect(),
            tracks: self.tracks.iter().map(TrackFile::from).collect(),
            clips: self.clips.iter().map(ClipFile::from).collect(),
            next_id: self.next_id,
        };
        file_text(&file, &PROJECT_KIND)
    }

    pub fn from_file_text(text: &str) -> Result<Project, StorageError> {
        let file: ProjectFile = parse_file(text, &PROJECT_KIND)?;
        file.into_project()
    }
}

fn project_version_holding(tracks: &[Track]) -> u64 {
    if tracks.iter().any(|track| track.locked) { PROJECT_VERSION } else { PROJECT_VERSION_BEFORE_KEEP_AI_OUT }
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
            scale_id: key.scale().id.to_string(),
        }
    }
}

impl From<&Track> for TrackFile {
    fn from(track: &Track) -> Self {
        TrackFile {
            id: track.id.0,
            name: track.name.clone(),
            kind: KindFile::of(track.kind),
            sound: track.sound().map(|sound| sound.id().to_string()),
            muted: track.strip.muted,
            soloed: track.strip.soloed,
            volume: track.strip.volume,
            shown_on_others: track.shown_on_others,
            shows_others: track.shows_others,
            folded: track.folded,
            colour: Some(track.colour),
            glide_ms: track.glide_time.ms().into(),
            pan: track.strip.pan.towards_the_right(),
            instrument: track.instrument.as_ref().map(PluginFile::from),
            effects: effect_files(&track.strip),
            output_bus: track.output.bus().map(|bus| bus.0),
            sends: send_files(&track.strip),
            volume_curve: points_file(&track.automation.volume),
            pan_curve: points_file(&track.automation.pan),
            sound_settings: track.settings_tweaked.map(SoundSettingsFile::from),
            pans_as_an_instrument: track.pans_as_an_instrument,
            keep_ai_out: track.locked,
            placements: track.placements.iter().map(PlacementFile::from).collect(),
        }
    }
}

fn send_files(strip: &Strip) -> Vec<SendFile> {
    strip.sends.iter().map(|send| SendFile { bus: send.bus.0, amount: send.amount.percent(), curve: points_file(&send.curve) }).collect()
}

fn strip_sends(what: &str, from: StripKey, sends: &[SendFile], bus_ids: &HashSet<u32>) -> Result<Vec<Send>, StorageError> {
    sends
        .iter()
        .map(|send| {
            if !bus_ids.contains(&send.bus) {
                return Err(damaged(format!("{what} sends to bus {}, which is not in the file", send.bus)));
            }
            let amount = SendAmount::of(send.amount)
                .ok_or_else(|| damaged(format!("{what} has a send of {}, which is not from 0 to {LOUDEST_SEND}", send.amount)))?;
            let to = BusId(send.bus);
            let curve = curve_from(&send.curve, Automated::Send { from, to })
                .map_err(|refusal| damaged(format!("the curve of {what}'s send to bus {}: {refusal}", send.bus)))?;
            Ok(Send { bus: to, amount, curve })
        })
        .collect()
}

fn effect_files(strip: &Strip) -> Vec<EffectFile> {
    strip
        .effects_switched()
        .zip(&strip.effect_slots)
        .map(|((effect, on), slot)| EffectFile {
            plugin: PluginFile::from(effect),
            on,
            slot: Some(slot.id.0),
            curves: slot.curves.iter().map(|knob| KnobCurveFile { control: knob.control.0, points: points_file(&knob.curve) }).collect(),
        })
        .collect()
}

impl From<&Bus> for BusFile {
    fn from(bus: &Bus) -> Self {
        BusFile {
            id: bus.id.0,
            name: bus.name.clone(),
            muted: bus.strip.muted,
            soloed: bus.strip.soloed,
            volume: bus.strip.volume,
            pan: bus.strip.pan.towards_the_right(),
            effects: effect_files(&bus.strip),
            sends: send_files(&bus.strip),
        }
    }
}

impl BusFile {
    fn what(&self) -> String {
        format!("bus \"{}\"", self.name)
    }

    fn into_bus(self, bus_ids: &HashSet<u32>) -> Result<Bus, StorageError> {
        let what = self.what();
        if is_blank(&self.name) {
            return Err(damaged(format!("bus {} has no name", self.id)));
        }
        let strip = Strip {
            muted: self.muted,
            soloed: self.soloed,
            volume: strip_volume(&what, self.volume)?,
            pan: strip_pan(&what, self.pan)?,
            sends: strip_sends(&what, StripKey::Bus(BusId(self.id)), &self.sends, bus_ids)?,
            ..Strip::AT_REST
        }
        .with_effects_read(&what, StripKey::Bus(BusId(self.id)), &self.effects)?;
        Ok(Bus { id: BusId(self.id), name: crate::track_name(self.name.trim()), strip })
    }
}

fn into_buses(buses: Vec<BusFile>) -> Result<Vec<Bus>, StorageError> {
    if buses.len() > MAX_BUSES {
        return Err(damaged(format!("it has {} buses, and a project holds at most {MAX_BUSES}", buses.len())));
    }
    let mut names = HashSet::with_capacity(buses.len());
    let bus_ids: HashSet<u32> = buses.iter().map(|bus| bus.id).collect();
    buses
        .into_iter()
        .map(|bus| {
            if !names.insert(crate::track_name(bus.name.trim())) {
                return Err(damaged(format!("two buses are called \"{}\"", bus.name)));
            }
            bus.into_bus(&bus_ids)
        })
        .collect()
}

fn strip_volume(what: &str, volume: f32) -> Result<f32, StorageError> {
    if !volume_in_range(volume) {
        return Err(damaged(format!("{what} has a volume of {volume}, which is not from 0 to 1")));
    }
    Ok(volume)
}

fn strip_pan(what: &str, pan: i8) -> Result<Pan, StorageError> {
    Pan::of(pan).ok_or_else(|| damaged(format!("{what} has a pan of {pan}, which is not from -{HARD_SIDE} to {HARD_SIDE}")))
}

fn master_strip(effects: &[EffectFile]) -> Result<Strip, StorageError> {
    Strip::AT_REST.with_effects_read(crate::strip::MASTER_WORDS, StripKey::Master, effects)
}

impl Strip {
    fn with_effects_read(self, what: &str, key: StripKey, effects: &[EffectFile]) -> Result<Strip, StorageError> {
        Ok(Strip {
            effects: (1..).zip(effects).map(|(n, effect)| effect.plugin.to_plugin(what, PluginPlace::Effect(n))).collect::<Result<_, _>>()?,
            effects_on: effects.iter().map(|effect| effect.on).collect(),
            effect_slots: (1..).zip(effects).map(|(n, effect)| effect.slot_read(&format!("effect {n} on {what}"), key)).collect::<Result<_, _>>()?,
            ..self
        })
    }
}

impl EffectFile {
    fn slot_read(&self, what: &str, strip: StripKey) -> Result<EffectSlot, StorageError> {
        let id = EffectSlotId(self.slot.ok_or_else(|| damaged(format!("{what} has no slot id")))?);
        check_curve_count(what, self.curves.len())?;
        let mut slot = EffectSlot::new(id);
        for knob in &self.curves {
            let control = ControlId(knob.control);
            if slot.curves.iter().any(|kept: &KnobCurve| kept.control == control) {
                return Err(damaged(format!("{what} has two curves for control {}", knob.control)));
            }
            let curve = curve_from(&knob.points, Automated::Control { strip, effect: id, control })
                .map_err(|refusal| damaged(format!("the curve of control {} of {what}: {refusal}", knob.control)))?;
            slot.replace_curve(control, curve);
        }
        Ok(slot)
    }
}

impl ProjectFile {
    fn with_effect_slots_given(mut self) -> Result<ProjectFile, StorageError> {
        let effects = self
            .tracks
            .iter_mut()
            .flat_map(|track| &mut track.effects)
            .chain(self.buses.iter_mut().flat_map(|bus| &mut bus.effects))
            .chain(&mut self.master_effects);
        for effect in effects.filter(|effect| effect.slot.is_none()) {
            effect.slot = Some(self.next_id);
            self.next_id = self.next_id.checked_add(1).filter(|next| *next <= MAX_COUNTER).ok_or_else(|| damaged("its id counter is too large"))?;
        }
        Ok(self)
    }
}

fn effects_listed<'a>(tracks: &'a [TrackFile], buses: &'a [BusFile], master: &'a [EffectFile]) -> impl Iterator<Item = &'a EffectFile> + 'a {
    let on_tracks = tracks.iter().flat_map(|track| &track.effects);
    let on_buses = buses.iter().flat_map(|bus| &bus.effects);
    on_tracks.chain(on_buses).chain(master)
}

fn effect_slot_ids<'a>(tracks: &'a [TrackFile], buses: &'a [BusFile], master: &'a [EffectFile]) -> impl Iterator<Item = u32> + 'a {
    effects_listed(tracks, buses, master).filter_map(|effect| effect.slot)
}

fn output_of(track: &TrackFile, buses: &[Bus]) -> Result<Output, StorageError> {
    let Some(bus) = track.output_bus else { return Ok(Output::Master) };
    if !buses.iter().any(|held| held.id.0 == bus) {
        return Err(damaged(format!("track \"{}\" goes to bus {bus}, which is not in the file", track.name)));
    }
    Ok(Output::Bus(BusId(bus)))
}

impl From<&PluginRef> for PluginFile {
    fn from(plugin: &PluginRef) -> Self {
        PluginFile { id: plugin.id.clone(), state: base64::encoded(&plugin.state) }
    }
}

impl From<&ClipPlacement> for PlacementFile {
    fn from(placement: &ClipPlacement) -> Self {
        PlacementFile {
            clip: placement.clip.0,
            start_tick: placement.start_tick,
            offset_ticks: placement.offset_ticks,
            loop_ticks: placement.loop_ticks,
        }
    }
}

impl From<&(ClipId, Clip)> for ClipFile {
    fn from((id, clip): &(ClipId, Clip)) -> Self {
        let common_to_every_kind = ClipFile {
            id: id.0,
            name: Some(clip.name().to_string()),
            kind: ClipKindFile::Midi,
            length_ticks: clip.length_ticks,
            notes: None,
            next_note_id: None,
            file: None,
            start_frame: None,
            frames: None,
            rate: None,
            trimmed_frames: None,
            fade_in_frames: None,
            fade_out_frames: None,
            crossfade_frames: None,
            rings_out_from: None,
        };
        match &clip.content {
            ClipContent::Midi { notes } => ClipFile {
                notes: Some(notes.iter().map(NoteFile::from).collect()),
                next_note_id: Some(clip.next_note_id),
                ..common_to_every_kind
            },
            ClipContent::Audio(source) => ClipFile {
                kind: ClipKindFile::Audio,
                file: Some(source.file.clone()),
                start_frame: Some(source.start_frame),
                frames: Some(source.frames),
                rate: Some(source.rate),
                trimmed_frames: Some(source.trimmed_frames).filter(|trimmed| *trimmed > 0),
                fade_in_frames: Some(source.fades.in_frames).filter(|fade| *fade > 0),
                fade_out_frames: Some(source.fades.out_frames).filter(|fade| *fade > 0),
                crossfade_frames: Some(source.crossfade_frames).filter(|crossfade| *crossfade > 0),
                rings_out_from: source.rings_out_from,
                ..common_to_every_kind
            },
        }
    }
}

impl From<&(NoteId, Note)> for NoteFile {
    fn from((id, note): &(NoteId, Note)) -> Self {
        NoteFile {
            id: id.0,
            pitch: note.pitch,
            start_tick_in_clip: note.start_tick,
            duration_ticks: note.duration_ticks,
            velocity: note.velocity,
            lyric: note.lyric.to_string(),
        }
    }
}

fn file_text(file: &impl Serialize, kind: &FileKind) -> String {
    let mut text =
        serde_json::to_string_pretty(file).unwrap_or_else(|e| panic!("a {} is plain data: {e:?}", kind.called));
    text.push('\n');
    text
}

struct FileKind {
    called: &'static str,
    format: &'static str,
    newest_version: u64,
    older_versions_pad_maps: &'static [PadMap],
    largest_bytes: u64,
    refusal_when_not_this_format: fn() -> StorageError,
}

const MIB: u64 = 1 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileLimit {
    pub called: &'static str,
    pub largest_bytes: u64,
}

impl FileLimit {
    pub fn holds(&self, bytes: u64) -> bool {
        bytes <= self.largest_bytes
    }

    pub fn larger_than_read(&self) -> String {
        format!("the {} is {}", self.called, self.more_than_read())
    }

    fn more_than_read(&self) -> String {
        format!("larger than the {} MiB SAW reads", self.largest_bytes / MIB)
    }
}

impl FileKind {
    const fn limit(&self) -> FileLimit {
        FileLimit { called: self.called, largest_bytes: self.largest_bytes }
    }

    fn check_fits_to_write(&self, text: &str) -> Result<(), StorageError> {
        let limit = self.limit();
        if !limit.holds(text.len() as u64) {
            return Err(StorageError::NotWritten(limit.larger_than_read()));
        }
        Ok(())
    }

    fn check_saves_again(&self, text: &str) -> Result<(), StorageError> {
        let limit = self.limit();
        if !limit.holds(text.len() as u64) {
            return Err(StorageError::NotRead(format!("the {}, saved again, would be {}", limit.called, limit.more_than_read())));
        }
        Ok(())
    }
}

const PROJECT_KIND: FileKind = FileKind {
    called: "project file",
    format: PROJECT_FORMAT,
    newest_version: PROJECT_VERSION,
    older_versions_pad_maps: &PADS_BEFORE_GENERAL_MIDI_UP_TO_VERSION_2,
    largest_bytes: 64 * MIB,
    refusal_when_not_this_format: || StorageError::NotAProject,
};

pub const PROJECT_FILE_LIMIT: FileLimit = PROJECT_KIND.limit();

fn parse_file<T: serde::de::DeserializeOwned>(text: &str, kind: &FileKind) -> Result<T, StorageError> {
    check_json(text, kind)?;
    let header = read_header(text);
    if header.format.as_deref() != Some(kind.format) {
        return Err((kind.refusal_when_not_this_format)());
    }
    check_version_before_layout(header.version, kind.newest_version)?;
    lay_out(text, kind)
}

fn check_json(text: &str, kind: &FileKind) -> Result<(), StorageError> {
    let called = kind.called;
    if is_blank(text) {
        return Err(damaged(format!("the {called} is empty")));
    }
    serde_json::from_str::<MakesSense>(text).map(|_| ()).map_err(|e| {
        damaged(format!(
            "the {called} stops making sense at line {}, column {}",
            e.line(),
            e.column()
        ))
    })
}

struct MakesSense;

impl<'de> Deserialize<'de> for MakesSense {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(EveryValueRead)
    }
}

struct EveryValueRead;

impl<'de> Visitor<'de> for EveryValueRead {
    type Value = MakesSense;

    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("any value")
    }

    fn visit_bool<E: serde::de::Error>(self, _: bool) -> Result<MakesSense, E> {
        Ok(MakesSense)
    }

    fn visit_i64<E: serde::de::Error>(self, _: i64) -> Result<MakesSense, E> {
        Ok(MakesSense)
    }

    fn visit_u64<E: serde::de::Error>(self, _: u64) -> Result<MakesSense, E> {
        Ok(MakesSense)
    }

    fn visit_f64<E: serde::de::Error>(self, _: f64) -> Result<MakesSense, E> {
        Ok(MakesSense)
    }

    fn visit_str<E: serde::de::Error>(self, _: &str) -> Result<MakesSense, E> {
        Ok(MakesSense)
    }

    fn visit_unit<E: serde::de::Error>(self) -> Result<MakesSense, E> {
        Ok(MakesSense)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<MakesSense, A::Error> {
        while items.next_element::<MakesSense>()?.is_some() {}
        Ok(MakesSense)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut fields: A) -> Result<MakesSense, A::Error> {
        while fields.next_entry::<MakesSense, MakesSense>()?.is_some() {}
        Ok(MakesSense)
    }
}

fn read_header(json: &str) -> Header {
    serde_json::from_str(json).unwrap_or_default()
}

#[derive(Default)]
struct Header {
    format: Option<String>,
    version: Option<u64>,
}

impl<'de> Deserialize<'de> for Header {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(HeaderFields)
    }
}

struct HeaderFields;

impl<'de> Visitor<'de> for HeaderFields {
    type Value = Header;

    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("an object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut fields: A) -> Result<Header, A::Error> {
        let mut header = Header::default();
        while let Some(key) = fields.next_key::<HeaderKey>()? {
            match key {
                HeaderKey::Format => header.format = fields.next_value::<Scalar>()?.text(),
                HeaderKey::Version => header.version = fields.next_value::<Scalar>()?.whole(),
                HeaderKey::Other => {
                    fields.next_value::<IgnoredAny>()?;
                }
            }
        }
        Ok(header)
    }
}

#[derive(Deserialize)]
#[serde(field_identifier, rename_all = "lowercase")]
enum HeaderKey {
    Format,
    Version,
    #[serde(other)]
    Other,
}

enum Scalar {
    Text(String),
    Whole(u64),
    Other,
}

impl Scalar {
    fn text(self) -> Option<String> {
        match self {
            Scalar::Text(text) => Some(text),
            _ => None,
        }
    }

    fn whole(self) -> Option<u64> {
        match self {
            Scalar::Whole(n) => Some(n),
            _ => None,
        }
    }
}

impl<'de> Deserialize<'de> for Scalar {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(ScalarOrSkipped)
    }
}

struct ScalarOrSkipped;

impl<'de> Visitor<'de> for ScalarOrSkipped {
    type Value = Scalar;

    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("any value")
    }

    fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<Scalar, E> {
        Ok(Scalar::Text(text.to_string()))
    }

    fn visit_u64<E: serde::de::Error>(self, n: u64) -> Result<Scalar, E> {
        Ok(Scalar::Whole(n))
    }

    fn visit_i64<E: serde::de::Error>(self, _: i64) -> Result<Scalar, E> {
        Ok(Scalar::Other)
    }

    fn visit_f64<E: serde::de::Error>(self, _: f64) -> Result<Scalar, E> {
        Ok(Scalar::Other)
    }

    fn visit_bool<E: serde::de::Error>(self, _: bool) -> Result<Scalar, E> {
        Ok(Scalar::Other)
    }

    fn visit_unit<E: serde::de::Error>(self) -> Result<Scalar, E> {
        Ok(Scalar::Other)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, items: A) -> Result<Scalar, A::Error> {
        IgnoredAny.visit_seq(items).map(|_| Scalar::Other)
    }

    fn visit_map<A: MapAccess<'de>>(self, fields: A) -> Result<Scalar, A::Error> {
        IgnoredAny.visit_map(fields).map(|_| Scalar::Other)
    }
}

fn check_version_before_layout(version: Option<u64>, newest_version: u64) -> Result<(), StorageError> {
    match version {
        Some(found) if found > newest_version => Err(StorageError::NewerVersion {
            found,
            supported: newest_version,
        }),
        Some(1..) => Ok(()),
        _ => Err(damaged("the file format version is not a whole number from 1")),
    }
}

fn lay_out<T: serde::de::DeserializeOwned>(json: &str, kind: &FileKind) -> Result<T, StorageError> {
    serde_json::from_str(json).map_err(|e| damaged(format!("the {} is not laid out as expected ({})", kind.called, without_position(&e))))
}

fn without_position(e: &serde_json::Error) -> String {
    let said = e.to_string();
    let position = format!(" at line {} column {}", e.line(), e.column());
    said.strip_suffix(&position).map_or_else(|| said.clone(), str::to_string)
}

pub(crate) type PadAt = fn(u8) -> Option<Pad>;

pub(crate) fn pitch_read_through(pad_at: PadAt, pitch: u8) -> u8 {
    pad_at(pitch).map_or(pitch, Pad::pitch)
}

struct PadMap {
    up_to_version: u64,
    pad_at: PadAt,
}

const LOWEST_PAD_BEFORE_GENERAL_MIDI: u8 = 36;

const PADS_BEFORE_GENERAL_MIDI: [Pad; 8] = [Pad::Kick, Pad::Snare, Pad::Clap, Pad::LowTom, Pad::MidTom, Pad::HighTom, Pad::ClosedHat, Pad::OpenHat];

fn pad_before_general_midi(pitch: u8) -> Option<Pad> {
    PADS_BEFORE_GENERAL_MIDI.get(usize::from(pitch.checked_sub(LOWEST_PAD_BEFORE_GENERAL_MIDI)?)).copied()
}

const PADS_BEFORE_GENERAL_MIDI_UP_TO_VERSION_2: [PadMap; 1] = [PadMap { up_to_version: 2, pad_at: pad_before_general_midi }];

impl FileKind {
    fn pad_at_in(&self, version: u64) -> PadAt {
        self.older_versions_pad_maps
            .iter()
            .filter(|map| version <= map.up_to_version)
            .min_by_key(|map| map.up_to_version)
            .map_or(Pad::at_pitch, |map| map.pad_at)
    }
}

fn clips_on_kit_tracks(tracks: &[TrackFile]) -> HashSet<u32> {
    tracks
        .iter()
        .filter(|track| track.sound.as_deref().and_then(Sound::with_id).is_some_and(Sound::is_kit))
        .flat_map(|track| track.placements.iter().map(|placement| placement.clip))
        .collect()
}

fn hits_read_through(pad_at: PadAt, clips: Vec<ClipFile>, on_kit_tracks: &HashSet<u32>) -> Vec<ClipFile> {
    clips
        .into_iter()
        .map(|clip| if on_kit_tracks.contains(&clip.id) && clip.kind.is_midi() { clip.with_hits_read_through(pad_at) } else { clip })
        .collect()
}

impl ClipFile {
    fn with_hits_read_through(self, pad_at: PadAt) -> ClipFile {
        let on_its_pad = |hit: NoteFile| NoteFile { pitch: pitch_read_through(pad_at, hit.pitch), ..hit };
        ClipFile { notes: self.notes.map(|hits| hits.into_iter().map(on_its_pad).collect()), ..self }
    }
}

impl ProjectFile {
    fn into_project(self) -> Result<Project, StorageError> {
        let pad_at = PROJECT_KIND.pad_at_in(self.version);
        self.into_project_reading_hits_through(pad_at)
    }

    fn into_project_reading_hits_through(self, pad_at: PadAt) -> Result<Project, StorageError> {
        self.with_effect_slots_given()?.into_project_with_effect_slots(pad_at)
    }

    fn into_project_with_effect_slots(self, pad_at: PadAt) -> Result<Project, StorageError> {
        check_ticks_per_quarter_note(self.ticks_per_quarter_note)?;
        let time_signature = self.time_signature.into_time_signature()?;
        check_tempo(self.tempo_bpm)?;
        check_master_volume(self.master_volume)?;
        check_length(self.length_bars)?;
        let loop_range = self.loop_range.inside(project_length_ticks(self.length_bars, time_signature))?;
        check_cycle_length(loop_range, time_signature)?;

        check_id_counter(self.next_id)?;
        check_track_count(self.tracks.len())?;
        check_effect_count(effects_listed(&self.tracks, &self.buses, &self.master_effects).count())?;
        check_ticks_within_reach(&self.tracks, &self.clips)?;
        check_ids_given_out_once(
            ids_drawn_from_the_shared_counter(&self.tracks, &self.buses, &self.clips)
                .chain(effect_slot_ids(&self.tracks, &self.buses, &self.master_effects))
                .chain(self.sections.iter().map(|section| section.id)),
            self.next_id,
        )?;
        let sections = into_sections(self.sections)?;
        let clips = hits_read_through(pad_at, self.clips, &clips_on_kit_tracks(&self.tracks));
        let clips = into_clips(clips, &track_names_by_clip(&self.tracks))?;
        let buses = into_buses(self.buses)?;
        let tracks = into_tracks(self.tracks, &clips, &buses)?;
        check_placements(&tracks, &clips)?;
        let (tracks, clips) = with_audio_trims_in_frames(self.tempo_bpm, tracks, clips);
        check_looping_clips_last_a_beat_at_least(&tracks, &clips, time_signature)?;
        let key = self.key.map(KeyFile::into_key).transpose()?;
        let master_volume_curve =
            curve_from(&self.master_volume_curve, Automated::MasterVolume).map_err(|refusal| damaged(format!("the master volume curve: {refusal}")))?;
        let master = master_strip(&self.master_effects)?;

        let project = Project {
            tempo_bpm: self.tempo_bpm,
            time_signature,
            clip_places: crate::places_of(&clips),
            clips,
            tracks,
            buses,
            length_bars: self.length_bars,
            loop_range,
            cycling: Cycling::on_if(self.cycle_on),
            key,
            others_shown: self.others_shown,
            clips_shown: self.clips_shown,
            sound_menus: self.sound_menus,
            grid: self.grid,
            toolbar_hidden: self.toolbar_hidden.clone(),
            track_heads: self.track_heads.into(),
            pane_widths: self.pane_widths.into(),
            song_map_height: self.song_map_height,
            record_input: self.record_input,
            key_snap: self.key_snap,
            metronome: Metronome::on_if(self.metronome_on),
            count_in: CountInSwitch::on_if(!self.count_in_off),
            record_snap: self.record_snap,
            lens: self.lens.clone(),
            tone: self.tone.clone(),
            song_stresses: self.word_stresses.clone(),
            stress_overrides: self.stress_overrides.clone(),
            syllable_splits: self.syllable_splits.clone(),
            word_ways: self.word_ways.clone(),
            place_stresses: self.place_stresses.clone(),
            master_volume: self.master_volume,
            master_volume_curve,
            master,
            sections,
            next_id: self.next_id,
        };
        check_times_heard(&project)?;
        with_sends_that_make_no_loop(project)
    }
}

fn with_sends_that_make_no_loop(mut project: Project) -> Result<Project, StorageError> {
    let sends = project.all_sends_taken();
    project.sends_put_on_one_by_one(sends).map_err(|refusal| damaged(refusal.to_string()))?;
    Ok(project)
}

fn check_times_heard(project: &Project) -> Result<(), StorageError> {
    if let Some(heard) = project.notes_heard_past_reach() {
        return Err(damaged(format!("its clips play {heard} notes, counting every repeat, and a project plays at most {MAX_HEARD_NOTES}")));
    }
    if let Some(times) = project.audio_times_through_past_reach() {
        return Err(damaged(format!("its audio clips play through {times} times, counting every repeat, and a project plays audio clips through at most {MAX_AUDIO_TIMES_THROUGH} times")));
    }
    Ok(())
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

fn check_master_volume(percent: u8) -> Result<(), StorageError> {
    if !MASTER_RANGE.contains(&percent) {
        return Err(damaged(format!("the master volume is {percent}; it must be 0 to {MASTER_AT_REST}")));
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
            return Err(damaged("the cycle does not lie inside the project"));
        }
        Ok((self.start_tick, self.end_tick))
    }
}

fn check_cycle_length(cycle @ (start_tick, end_tick): (u64, u64), time_signature: TimeSignature) -> Result<(), StorageError> {
    if !time_signature.holds_a_beat(cycle) {
        return Err(damaged(format!(
            "the cycle is {} ticks long; it must be at least one beat ({} ticks)",
            end_tick - start_tick,
            time_signature.ticks_per_beat()
        )));
    }
    Ok(())
}

fn check_id_counter(next_id: u32) -> Result<(), StorageError> {
    if next_id > MAX_COUNTER {
        return Err(damaged("its id counter is too large"));
    }
    Ok(())
}

fn check_track_count(tracks: usize) -> Result<(), StorageError> {
    if tracks > MAX_TRACKS {
        return Err(damaged(format!("it has {tracks} tracks, and a project holds at most {MAX_TRACKS}")));
    }
    Ok(())
}

fn check_effect_count(effects: usize) -> Result<(), StorageError> {
    if effects > MAX_EFFECTS {
        return Err(damaged(format!("it has {effects} effects, and a project holds at most {MAX_EFFECTS}")));
    }
    Ok(())
}

fn check_curve_count(what: &str, curves: usize) -> Result<(), StorageError> {
    if curves > MAX_CURVES_ON_AN_EFFECT {
        return Err(damaged(format!("{what} has {curves} curves, and an effect holds at most {MAX_CURVES_ON_AN_EFFECT}")));
    }
    Ok(())
}

fn check_ticks_within_reach(tracks: &[TrackFile], clips: &[ClipFile]) -> Result<(), StorageError> {
    let placed = tracks.iter().flat_map(|t| &t.placements).flat_map(|p| [p.start_tick, p.offset_ticks, p.loop_ticks]);
    let clip_lengths = clips.iter().map(|c| c.length_ticks);
    if placed.chain(clip_lengths).any(|ticks| ticks > MAX_TICKS) {
        return Err(damaged("a clip is placed too late or is too long"));
    }
    Ok(())
}

fn ids_drawn_from_the_shared_counter<'a>(
    tracks: &'a [TrackFile],
    buses: &'a [BusFile],
    clips: &'a [ClipFile],
) -> impl Iterator<Item = u32> + 'a {
    tracks.iter().map(|t| t.id).chain(buses.iter().map(|b| b.id)).chain(clips.iter().map(|c| c.id))
}

fn check_ids_given_out_once(ids: impl Iterator<Item = u32>, next_id: u32) -> Result<(), StorageError> {
    let mut seen = HashSet::new();
    for id in ids {
        if !seen.insert(id) {
            return Err(damaged(format!("two effects, tracks, buses, clips or sections share the id {id}")));
        }
        if id >= next_id {
            return Err(damaged("its id counter would give out an id already in use"));
        }
    }
    Ok(())
}

fn with_audio_trims_in_frames(tempo_bpm: f64, mut tracks: Vec<Track>, mut clips: Vec<(ClipId, Clip)>) -> (Vec<Track>, Vec<(ClipId, Clip)>) {
    let frames_at = |ticks: u64, rate: u32| FrameClock::new(tempo_bpm, rate).frame_at(ticks);
    let index_of: HashMap<ClipId, usize> = clips.iter().enumerate().map(|(index, (id, _))| (*id, index)).collect();
    for placed in tracks.iter_mut().flat_map(|track| track.placements.iter_mut()) {
        let Some(clip) = index_of.get(&placed.clip).map(|index| &mut clips[*index].1) else { continue };
        if let Some((untrimmed, trimmed)) = clip.with_its_audio_trimmed_from(*placed, frames_at) {
            *placed = untrimmed;
            *clip = trimmed;
        }
    }
    (tracks, clips)
}

fn check_placements(tracks: &[Track], clips: &[(ClipId, Clip)]) -> Result<(), StorageError> {
    check_each_clip_placed_once(tracks)?;
    let lengths = clip_lengths(clips);
    for track in tracks {
        check_clips_do_not_overlap(track, &lengths)?;
    }
    check_each_clip_placed(tracks, clips)
}

fn check_looping_clips_last_a_beat_at_least(tracks: &[Track], clips: &[(ClipId, Clip)], time_signature: TimeSignature) -> Result<(), StorageError> {
    match looped_clip_shorter_than_a_beat(tracks, clips, time_signature) {
        Some(clip) => Err(damaged(format!("clip {} loops, and is shorter than a beat", clip.0))),
        None => Ok(()),
    }
}

fn check_each_clip_placed_once(tracks: &[Track]) -> Result<(), StorageError> {
    let mut seen = HashSet::new();
    for placement in tracks.iter().flat_map(|t| &t.placements) {
        if !seen.insert(placement.clip) {
            return Err(damaged(format!("clip {} is placed twice", placement.clip.0)));
        }
    }
    Ok(())
}

fn check_clips_do_not_overlap(track: &Track, lengths: &HashMap<ClipId, u64>) -> Result<(), StorageError> {
    if clips_overlap_on(track, lengths) {
        return Err(damaged(format!("track \"{}\" has clips that overlap", track.name)));
    }
    Ok(())
}

fn check_each_clip_placed(tracks: &[Track], clips: &[(ClipId, Clip)]) -> Result<(), StorageError> {
    let placed: HashSet<ClipId> = tracks.iter().flat_map(|t| &t.placements).map(|p| p.clip).collect();
    match clips.iter().find(|(id, _)| !placed.contains(id)) {
        Some((id, _)) => Err(damaged(format!("clip {} is placed on no track", id.0))),
        None => Ok(()),
    }
}

fn track_names_by_clip(tracks: &[TrackFile]) -> HashMap<u32, &str> {
    tracks.iter().flat_map(|t| t.placements.iter().map(|p| (p.clip, t.name.as_str()))).collect()
}

fn into_clips(clips: Vec<ClipFile>, track_names: &HashMap<u32, &str>) -> Result<Vec<(ClipId, Clip)>, StorageError> {
    clips
        .into_iter()
        .map(|clip| {
            let its_track = track_names.get(&clip.id).copied().unwrap_or_default();
            Ok((ClipId(clip.id), clip.into_clip(its_track)?))
        })
        .collect()
}

fn kept_apart_once_cut(name: &str, earlier: &HashSet<String>) -> String {
    let cut = crate::track_name(name);
    if cut == name {
        return cut;
    }
    crate::first_free_track_name(name, "", |name| earlier.contains(name))
}

fn into_tracks(tracks: Vec<TrackFile>, clips: &[(ClipId, Clip)], buses: &[Bus]) -> Result<Vec<Track>, StorageError> {
    let clips: HashMap<u32, &Clip> = clips.iter().map(|(id, clip)| (id.0, clip)).collect();
    let bus_ids: HashSet<u32> = buses.iter().map(|bus| bus.id.0).collect();
    let mut names = HashSet::with_capacity(tracks.len());
    let mut done: Vec<Track> = Vec::with_capacity(tracks.len());
    for (place, track) in tracks.into_iter().enumerate() {
        let name = kept_apart_once_cut(&track.name, &names);
        let track = TrackFile { name, ..track };
        track.check_name_tells_it_apart(&names)?;
        let output = output_of(&track, buses)?;
        let colour = track.colour.unwrap_or(TrackColour::in_turn(place));
        let track = Track { output, ..track.into_track(&clips, &bus_ids, colour)? };
        names.insert(track.name.clone());
        done.push(track);
    }
    Ok(done)
}

impl TrackFile {
    fn into_track(self, clips: &HashMap<u32, &Clip>, bus_ids: &HashSet<u32>, colour: TrackColour) -> Result<Track, StorageError> {
        let placed = self.placed_clips(clips)?;
        self.check_volume()?;
        let glide_time = self.glide_time()?;
        let pan = self.pan()?;
        let kind = self.kind()?;
        self.check_kind_holds_its_clips(kind, &placed)?;
        let instrument = self.instrument(kind)?;
        let sends = strip_sends(&self.what(), StripKey::Track(TrackId(self.id)), &self.sends, bus_ids)?;
        let strip = Strip { muted: self.muted, soloed: self.soloed, volume: self.volume, pan, sends, ..Strip::AT_REST }.with_effects_read(&self.what(), StripKey::Track(TrackId(self.id)), &self.effects)?;
        let automation = self.automation()?;
        let settings_tweaked = self.settings_tweaked(kind)?;
        Ok(Track {
            id: TrackId(self.id),
            name: self.name,
            kind,
            strip,
            output: Output::Master,
            shown_on_others: self.shown_on_others,
            shows_others: self.shows_others,
            folded: self.folded,
            colour,
            glide_time,
            instrument,
            automation,
            settings_tweaked,
            pans_as_an_instrument: self.pans_as_an_instrument,
            locked: self.keep_ai_out,
            placements: self.placements.iter().map(ClipPlacement::from).collect(),
        })
    }

    fn settings_tweaked(&self, kind: TrackKind) -> Result<Option<SoundSettings>, StorageError> {
        let Some(file) = self.sound_settings else { return Ok(None) };
        tweak_kept(&self.name, kind.sound(), Some(SoundSettings::from(file)))
            .map_err(|refusal| damaged(format!("the sound settings of track \"{}\": {refusal}", self.name)))
    }

    fn automation(&self) -> Result<TrackAutomation, StorageError> {
        let id = TrackId(self.id);
        Ok(TrackAutomation {
            volume: self.curve(&self.volume_curve, Automated::Volume(id), "volume")?,
            pan: self.curve(&self.pan_curve, Automated::Pan(id), "pan")?,
        })
    }

    fn curve(&self, points: &[PointFile], of: Automated, called: &str) -> Result<Curve, StorageError> {
        curve_from(points, of).map_err(|refusal| damaged(format!("the {called} curve of track \"{}\": {refusal}", self.name)))
    }

    fn instrument(&self, kind: TrackKind) -> Result<Option<PluginRef>, StorageError> {
        match (&self.instrument, kind) {
            (None, _) => Ok(None),
            (Some(plugin), TrackKind::Audio) => Err(damaged(format!(
                "track \"{}\" is an audio track, so it has no instrument, but the file gives it \"{}\"",
                self.name, plugin.id
            ))),
            (Some(plugin), TrackKind::Instrument(_)) => plugin.to_plugin(&self.what(), PluginPlace::Instrument).map(Some),
        }
    }

    fn is_unnamed(&self) -> bool {
        is_blank(&self.name)
    }

    fn check_name_tells_it_apart(&self, earlier: &HashSet<String>) -> Result<(), StorageError> {
        if self.is_unnamed() {
            return Err(damaged(format!("track {} has no name", self.id)));
        }
        if earlier.contains(&self.name) {
            return Err(damaged(format!("two tracks are called \"{}\"", self.name)));
        }
        Ok(())
    }

    fn placed_clips<'c>(&self, clips: &HashMap<u32, &'c Clip>) -> Result<Vec<&'c Clip>, StorageError> {
        self.placements
            .iter()
            .map(|placement| {
                clips.get(&placement.clip).copied().ok_or_else(|| {
                    damaged(format!(
                        "track \"{}\" places clip {}, which is not in the file",
                        self.name, placement.clip
                    ))
                })
            })
            .collect()
    }

    fn check_volume(&self) -> Result<(), StorageError> {
        strip_volume(&self.what(), self.volume).map(|_| ())
    }

    fn glide_time(&self) -> Result<GlideTime, StorageError> {
        GlideTime::of_ms(self.glide_ms).ok_or_else(|| {
            damaged(format!(
                "track \"{}\" has a glide time of {} ms, which is not from 0 to {MAX_GLIDE_MS} ms",
                self.name, self.glide_ms
            ))
        })
    }

    fn what(&self) -> String {
        format!("track \"{}\"", self.name)
    }

    fn pan(&self) -> Result<Pan, StorageError> {
        strip_pan(&self.what(), self.pan)
    }

    fn kind(&self) -> Result<TrackKind, StorageError> {
        match (self.kind, &self.sound) {
            (KindFile::Instrument, None) => Ok(TrackKind::Instrument(SOUND_OF_TRACKS_SAVED_BEFORE_THERE_WERE_SOUNDS)),
            (KindFile::Instrument, Some(sound)) => self.sound_called(sound).map(TrackKind::Instrument),
            (KindFile::Audio, None) => Ok(TrackKind::Audio),
            (KindFile::Audio, Some(sound)) => Err(damaged(format!(
                "track \"{}\" is an audio track, so it has no sound, but the file gives it \"{sound}\"",
                self.name
            ))),
        }
    }

    fn sound_called(&self, id: &str) -> Result<Sound, StorageError> {
        Sound::with_id(id).ok_or_else(|| {
            damaged(format!(
                "track \"{}\" has the sound \"{id}\", which this version of SAW does not have",
                self.name
            ))
        })
    }

    fn check_kind_holds_its_clips(&self, kind: TrackKind, placed: &[&Clip]) -> Result<(), StorageError> {
        match kind {
            TrackKind::Instrument(_) if let Some(audio) = placed.iter().find(|clip| clip.is_audio()) => Err(damaged(format!(
                "instrument track \"{}\" places the audio clip \"{}\"",
                self.name,
                audio.name()
            ))),
            TrackKind::Instrument(sound) => self.check_sound_plays_every_note(sound, placed),
            TrackKind::Audio if placed.iter().any(|clip| !clip.is_audio()) => {
                Err(damaged(format!("audio track \"{}\" places a clip of notes", self.name)))
            }
            TrackKind::Audio => Ok(()),
        }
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

enum PluginPlace {
    Instrument,
    Effect(usize),
}

impl std::fmt::Display for PluginPlace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PluginPlace::Instrument => write!(f, "an instrument"),
            PluginPlace::Effect(n) => write!(f, "effect {n}"),
        }
    }
}

impl PluginFile {
    fn to_plugin(&self, what: &str, which: PluginPlace) -> Result<PluginRef, StorageError> {
        if is_blank(&self.id) {
            return Err(damaged(format!("{what} has {which} with no plugin id")));
        }
        let state = base64::decoded(&self.state)
            .map_err(|_| damaged(format!("{what} has {which} whose saved state is not base64")))?;
        Ok(PluginRef { id: self.id.clone(), state })
    }
}

fn volume_in_range(volume: f32) -> bool {
    (0.0..=REST_VOLUME).contains(&volume)
}

impl From<&PlacementFile> for ClipPlacement {
    fn from(placement: &PlacementFile) -> Self {
        ClipPlacement {
            offset_ticks: placement.offset_ticks,
            ..ClipPlacement::at(ClipId(placement.clip), placement.start_tick).looping_over(placement.loop_ticks)
        }
    }
}

impl KeyFile {
    fn into_key(self) -> Result<Key, StorageError> {
        Key::named(self.root, &self.scale_id).map_err(|e| damaged(format!("its key is not one there is ({e})")))
    }
}

impl ClipFile {
    fn into_clip(self, its_track: &str) -> Result<Clip, StorageError> {
        let clip = self.id;
        if self.length_ticks < 1 {
            return Err(damaged(format!("clip {clip} has no length")));
        }
        let name = crate::clip_name(saved_name_or(self.name.as_deref(), its_track));
        let length_ticks = self.length_ticks;
        let (content, next_note_id) = match self.kind {
            ClipKindFile::Midi => self.into_notes()?,
            ClipKindFile::Audio => (ClipContent::Audio(self.into_audio_source()?), 1),
        };
        Ok(Clip { name, length_ticks, content, next_note_id })
    }

    fn says_where_its_audio_is(&self) -> bool {
        self.file.is_some() || self.start_frame.is_some() || self.frames.is_some() || self.rate.is_some() || self.trimmed_frames.is_some()
            || self.fade_in_frames.is_some()
            || self.fade_out_frames.is_some()
            || self.crossfade_frames.is_some()
            || self.rings_out_from.is_some()
    }

    fn into_notes(self) -> Result<(ClipContent, u32), StorageError> {
        let clip = self.id;
        if self.says_where_its_audio_is() {
            return Err(damaged(format!("clip {clip} holds notes and also says where its audio is")));
        }
        let (Some(saved), Some(next_note_id)) = (self.notes, self.next_note_id) else {
            return Err(damaged(format!("clip {clip} has no notes list")));
        };
        let notes = notes_in_order(clip, saved)?;
        check_note_counter(clip, next_note_id, notes.last().map_or(0, |(id, _)| id.0))?;
        Ok((ClipContent::Midi { notes }, next_note_id))
    }

    fn into_audio_source(self) -> Result<AudioSource, StorageError> {
        let clip = self.id;
        if self.notes.is_some() || self.next_note_id.is_some() {
            return Err(damaged(format!("audio clip {clip} holds notes")));
        }
        let missing = |field: &str| damaged(format!("audio clip {clip} has no {field}"));
        let source = AudioSource::new(
            self.file.ok_or_else(|| missing("file"))?,
            self.start_frame.ok_or_else(|| missing("start_frame"))?,
            self.frames.ok_or_else(|| missing("frames"))?,
            self.rate.ok_or_else(|| missing("rate"))?,
        )
        .trimmed(self.trimmed_frames.unwrap_or(0))
        .faded(Fades { in_frames: self.fade_in_frames.unwrap_or(0), out_frames: self.fade_out_frames.unwrap_or(0) })
        .crossfaded(self.crossfade_frames.unwrap_or(0))
        .ringing_out_from(self.rings_out_from);
        check_audio_source(clip, &source)?;
        Ok(source)
    }
}

fn check_audio_source(clip: u32, source: &AudioSource) -> Result<(), StorageError> {
    if !is_inside_the_project_folder(&source.file) {
        return Err(damaged(format!("audio clip {clip} names a file that is not inside the project folder")));
    }
    if source.frames < 1 {
        return Err(damaged(format!("audio clip {clip} has no frames")));
    }
    if !(1..=MAX_AUDIO_RATE).contains(&source.rate) {
        return Err(damaged(format!(
            "audio clip {clip} has a rate of {}, which is not from 1 to {MAX_AUDIO_RATE} a second",
            source.rate
        )));
    }
    if source.start_frame.checked_add(source.frames).is_none_or(|end| end > most_frames_placed_at(source.rate)) {
        return Err(damaged(format!("audio clip {clip} ends past the last frame there can be")));
    }
    if source.start_frame.checked_add(source.trimmed_frames).is_none_or(|first| first > most_frames_placed_at(source.rate)) {
        return Err(damaged(format!("audio clip {clip} is trimmed past the last frame there can be")));
    }
    if source.fades.in_frames.max(source.fades.out_frames).max(source.crossfade_frames) > most_frames_placed_at(source.rate) {
        return Err(damaged(format!("audio clip {clip} fades for longer than a clip can last")));
    }
    if source.rings_out_from.is_some_and(|from| from > most_frames_placed_at(source.rate)) {
        return Err(damaged(format!("audio clip {clip} rings out from past the last frame there can be")));
    }
    Ok(())
}

fn most_frames_placed_at(rate: u32) -> u64 {
    FrameClock::new(MIN_TEMPO, rate).frame_at(MAX_TICKS)
}

fn is_inside_the_project_folder(file: &str) -> bool {
    !file.is_empty() && file.split('/').all(is_a_plain_part)
}

fn is_a_plain_part(part: &str) -> bool {
    !part.is_empty() && part != "." && part != ".." && !part.contains(['\\', ':'])
}

fn notes_in_order(clip: u32, saved: Vec<NoteFile>) -> Result<Vec<(NoteId, Note)>, StorageError> {
    let mut last_id = 0;
    let mut notes = Vec::with_capacity(saved.len());
    for note in saved {
        let (id, note) = note.into_note(clip, last_id)?;
        last_id = id.0;
        notes.push((id, note));
    }
    Ok(notes)
}

fn saved_name_or<'a>(saved: Option<&'a str>, its_track: &'a str) -> &'a str {
    saved.filter(|name| !is_blank(name)).unwrap_or(its_track)
}

pub(crate) fn is_blank(text: &str) -> bool {
    text.trim().is_empty()
}

fn check_note_counter(clip: u32, next_note_id: u32, last_id: u32) -> Result<(), StorageError> {
    if next_note_id > MAX_COUNTER {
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
        let lyric = Lyric::new(&self.lyric).map_err(|refused| damaged(format!("a note in clip {clip} has a lyric that SAW refuses: {refused}")))?;
        Ok((
            NoteId(self.id),
            Note::new(self.pitch, self.start_tick_in_clip, self.duration_ticks, self.velocity).sung(lyric),
        ))
    }

    fn comes_after(&self, last_id: u32) -> bool {
        self.id > last_id
    }

    fn fault(&self) -> Option<String> {
        note_fault(self.pitch, self.velocity, self.duration_ticks)
    }

    fn starts_within_reach(&self) -> bool {
        self.start_tick_in_clip <= MAX_TICKS
    }
}

pub(crate) fn note_fault(pitch: u8, velocity: u8, duration_ticks: u64) -> Option<String> {
    if pitch > MIDI_MAX {
        return Some(format!("pitch {pitch}"));
    }
    if velocity > MIDI_MAX {
        return Some(format!("velocity {velocity}"));
    }
    if duration_ticks < 1 {
        return Some("no length".to_string());
    }
    if duration_ticks > MAX_TICKS {
        return Some("a length that is too long".to_string());
    }
    None
}

pub fn project_text_to_save(project: &Project) -> Result<String, StorageError> {
    let text = text_that_opens_again(project)?;
    PROJECT_KIND.check_fits_to_write(&text)?;
    Ok(text)
}

pub fn audio_files_named(project: &Project) -> Vec<&str> {
    let mut listed = HashSet::new();
    project
        .clips
        .iter()
        .filter_map(|(_, clip)| clip.audio_source())
        .map(|source| source.file.as_str())
        .filter(|file| listed.insert(*file))
        .collect()
}

fn text_that_opens_again(project: &Project) -> Result<String, StorageError> {
    let text = project.to_file_text();
    check_opens_again(&text)?;
    Ok(text)
}

pub const AUDIO_FOLDER: &str = "audio";
const AUDIO_ENDING: &str = "wav";
const NAME_OF_AN_UNNAMED_FILE: &str = "audio";

pub fn free_audio_file(chosen: &str, taken: impl Fn(&str) -> bool) -> String {
    let stem = chosen.rsplit_once('.').map_or(chosen, |(stem, _)| stem).replace(['/', '\\', ':'], "-");
    let stem = if stem.trim().is_empty() { NAME_OF_AN_UNNAMED_FILE.to_string() } else { stem };
    std::iter::once(String::new())
        .chain((2u32..).map(|n| format!(" {n}")))
        .map(|number| format!("{AUDIO_FOLDER}/{stem}{number}.{AUDIO_ENDING}"))
        .find(|file| !taken(file))
        .expect("there are more numbers than files")
}

fn check_opens_again(text: &str) -> Result<(), StorageError> {
    match Project::from_file_text(text) {
        Ok(_) => Ok(()),
        Err(refusal) => Err(StorageError::NotWritten(format!("it would not open again, as {refusal}"))),
    }
}

pub const UNTITLED: &str = "Untitled";

#[derive(Debug, Clone, PartialEq)]
pub struct OpenedFile {
    pub project: Project,
    pub reverb_left_behind: ReverbLeftBehind,
}

pub fn opened_from_file_text(text: &str) -> Result<OpenedFile, StorageError> {
    let project = Project::from_file_text(text)?;
    Ok(OpenedFile { project, reverb_left_behind: ReverbLeftBehind::in_file_text(text) })
}

pub fn opened_from_saved_bytes(bytes: Vec<u8>) -> Result<OpenedFile, StorageError> {
    let opened = opened_from_file_text(&as_text(bytes, &PROJECT_KIND)?)?;
    PROJECT_KIND.check_saves_again(&opened.project.to_file_text())?;
    Ok(opened)
}

pub fn project_from_saved_bytes(bytes: Vec<u8>) -> Result<Project, StorageError> {
    opened_from_saved_bytes(bytes).map(|opened| opened.project)
}

fn as_text(bytes: Vec<u8>, kind: &FileKind) -> Result<String, StorageError> {
    String::from_utf8(bytes).map_err(|_| damaged(format!("the {} is not text", kind.called)))
}

pub fn project_name(folder: &Path) -> String {
    let named = if folder.extension().is_some_and(|e| e == FOLDER_EXTENSION) {
        folder.file_stem()
    } else {
        folder.file_name()
    };
    named.unwrap_or(folder.as_os_str()).to_string_lossy().into_owned()
}

pub const CHAT_FILE: &str = "chat.json";

const CHAT_VERSION: u64 = 6;

const CHAT_VERSION_BEFORE_THE_USERS_OWN_CARDS: u64 = 5;

fn chat_version_holding(lyrics: &[LyricsCard]) -> u64 {
    if lyrics.iter().any(LyricsCard::is_the_users_own) { CHAT_VERSION } else { CHAT_VERSION_BEFORE_THE_USERS_OWN_CARDS }
}

const CHAT_KIND: FileKind = FileKind {
    called: "chat file",
    format: "saw-chat",
    newest_version: CHAT_VERSION,
    older_versions_pad_maps: &PADS_BEFORE_GENERAL_MIDI_UP_TO_VERSION_2,
    largest_bytes: 64 * MIB,
    refusal_when_not_this_format: || damaged("the chat file is not a SAW chat file"),
};

pub const CHAT_FILE_LIMIT: FileLimit = CHAT_KIND.limit();

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Speaker {
    User,
    Claude,
    Notice,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatEntry {
    pub from: Speaker,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal: Option<PastProposal>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<PastSettingsChange>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lyrics: Vec<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<ChatPicture>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checklist: Option<PastChecklist>,
}

impl ChatEntry {
    pub fn said(from: Speaker, text: &str) -> Self {
        Self { from, text: text.to_string(), proposal: None, settings: Vec::new(), steps: Vec::new(), app: None, lyrics: Vec::new(), pictures: Vec::new(), checklist: None }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatPicture {
    pub media_type: String,
    pub data: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PastChecklist {
    pub title: String,
    pub steps: Vec<PastChecklistStep>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PastChecklistStep {
    pub step: String,
    pub state: ChecklistStepState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChecklistStepState {
    NotStarted,
    Working,
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyricsCard {
    pub id: u32,
    pub made: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claudes: Option<Lyrics>,
    pub yours: Lyrics,
    #[serde(default)]
    pub versions: Vec<LyricsVersion>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyricsVersion {
    pub saved: u64,
    pub lyrics: Lyrics,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lyrics {
    pub title: String,
    pub sections: Vec<LyricsSection>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyricsSection {
    pub name: String,
    pub lines: Vec<String>,
}

impl LyricsCard {
    fn items(&self) -> usize {
        let versions: usize = self.versions.iter().map(|version| 1 + version.lyrics.items()).sum();
        1 + self.claudes.as_ref().map_or(0, Lyrics::items) + self.yours.items() + versions
    }

    fn is_the_users_own(&self) -> bool {
        self.claudes.is_none()
    }
}

impl Lyrics {
    fn items(&self) -> usize {
        self.sections.iter().map(|section| 1 + section.lines.len()).sum()
    }
}

fn items_in_lyrics(lyrics: &[LyricsCard]) -> usize {
    lyrics.iter().map(LyricsCard::items).sum()
}

#[derive(Deserialize)]
struct LyricsCardBeforeHistory {
    claudes: Lyrics,
    yours: Lyrics,
}

impl LyricsCardBeforeHistory {
    fn kept_as(self, id: u32, made: u64) -> LyricsCard {
        let edited = self.yours != self.claudes;
        let versions = if edited { vec![LyricsVersion { saved: made, lyrics: self.yours.clone() }] } else { Vec::new() };
        LyricsCard { id, made, claudes: Some(self.claudes), yours: self.yours, versions }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum EntryLyricsFile {
    Kept(Vec<u32>),
    BeforeHistory(Vec<LyricsCardBeforeHistory>),
}

impl Default for EntryLyricsFile {
    fn default() -> Self {
        EntryLyricsFile::Kept(Vec::new())
    }
}

#[derive(Deserialize)]
struct ChatEntryFile {
    from: Speaker,
    text: String,
    #[serde(default)]
    proposal: Option<PastProposal>,
    #[serde(default)]
    settings: Vec<PastSettingsChange>,
    #[serde(default)]
    steps: Vec<String>,
    #[serde(default)]
    app: Option<String>,
    #[serde(default)]
    lyrics: EntryLyricsFile,
    #[serde(default)]
    pictures: Vec<ChatPicture>,
    #[serde(default)]
    checklist: Option<PastChecklist>,
}

fn lyrics_lifted_from_entries(entries: Vec<ChatEntryFile>, mut lyrics: Vec<LyricsCard>, made: u64) -> (Vec<ChatEntry>, Vec<LyricsCard>) {
    let mut next_id = lyrics.iter().map(|card| card.id).max().map_or(1, |id| id.saturating_add(1));
    let entries = entries
        .into_iter()
        .map(|file| {
            let ids = match file.lyrics {
                EntryLyricsFile::Kept(ids) => ids,
                EntryLyricsFile::BeforeHistory(cards) => cards
                    .into_iter()
                    .map(|card| {
                        let id = next_id;
                        next_id = next_id.saturating_add(1);
                        lyrics.push(card.kept_as(id, made));
                        id
                    })
                    .collect(),
            };
            ChatEntry { from: file.from, text: file.text, proposal: file.proposal, settings: file.settings, steps: file.steps, app: file.app, lyrics: ids, pictures: file.pictures, checklist: file.checklist }
        })
        .collect();
    (entries, lyrics)
}

fn has_a_number_twice(lyrics: &[LyricsCard]) -> bool {
    let mut seen = HashSet::new();
    !lyrics.iter().all(|card| seen.insert(card.id))
}

fn millis_since_1970(time: SystemTime) -> u64 {
    time.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "lowercase", try_from = "PastProposalFile")]
pub enum PastProposal {
    Accepted {
        variation: Option<String>,
        added: u32,
        undone: bool,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        tracks: Vec<PastTrackChange>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        left_out: Vec<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        id: Option<u32>,
    },
    SetAside {
        id: u32,
    },
    Discarded,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PastTrackChange {
    pub name: String,
    pub notes: u32,
    pub kinds: Vec<PastKindOfChange>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PastKindOfChange {
    pub kind: String,
    pub notes: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Outcome {
    Accepted,
    SetAside,
    Discarded,
}

#[derive(Deserialize)]
struct PastProposalFile {
    outcome: Outcome,
    variation: Option<String>,
    added: Option<u32>,
    #[serde(default)]
    undone: bool,
    #[serde(default)]
    tracks: Vec<PastTrackChange>,
    #[serde(default)]
    left_out: Vec<String>,
    id: Option<u32>,
}

impl TryFrom<PastProposalFile> for PastProposal {
    type Error = &'static str;

    fn try_from(file: PastProposalFile) -> Result<Self, Self::Error> {
        match file.outcome {
            Outcome::Accepted => Ok(PastProposal::Accepted {
                variation: file.variation,
                added: file.added.ok_or("missing field `added`")?,
                undone: file.undone,
                tracks: file.tracks,
                left_out: file.left_out,
                id: file.id.map(proposal_number).transpose()?,
            }),
            Outcome::SetAside => Ok(PastProposal::SetAside { id: proposal_number(file.id.ok_or("missing field `id`")?)? }),
            Outcome::Discarded => Ok(PastProposal::Discarded),
        }
    }
}

fn proposal_number(id: u32) -> Result<u32, &'static str> {
    if id > MAX_COUNTER { Err("a proposal number larger than SAW numbers them") } else { Ok(id) }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PastSettingsChange {
    pub changes: Vec<String>,
    pub undone: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatSummary {
    pub text: String,
    pub covers: u32,
}

impl ChatSummary {
    fn stands_within(&self, entries: &[ChatEntry]) -> bool {
        usize::try_from(self.covers).is_ok_and(|covers| covers <= entries.len())
    }
}

#[derive(Serialize)]
struct ChatFileOut<'a> {
    format: &'static str,
    version: u64,
    entries: &'a [ChatEntry],
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    lyrics: &'a [LyricsCard],
    #[serde(skip_serializing_if = "Option::is_none")]
    summary: Option<&'a ChatSummary>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    set_aside: Vec<KeptFile>,
}

#[derive(Deserialize)]
struct ChatFileIn {
    version: u64,
    entries: Vec<ChatEntryFile>,
    #[serde(default)]
    lyrics: Vec<LyricsCard>,
    #[serde(default)]
    summary: Option<ChatSummary>,
    #[serde(default)]
    set_aside: Vec<KeptFile>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SavedChat {
    pub entries: Vec<ChatEntry>,
    pub lyrics: Vec<LyricsCard>,
    pub summary: Option<ChatSummary>,
    pub set_aside: Vec<SetAside>,
    pub ids_named: Vec<u32>,
}

pub const MAX_CHAT_ITEMS: usize = 50_000;

fn items_in(entries: &[ChatEntry]) -> usize {
    let cards_and_changes: usize = entries.iter().flat_map(|e| &e.settings).map(|card| 1 + card.changes.len()).sum();
    let rows_and_kinds: usize = entries.iter().flat_map(|e| &e.proposal).map(rows_and_kinds_in).sum();
    let steps: usize = entries.iter().map(|e| e.steps.len()).sum();
    let checklists_and_their_steps: usize = entries.iter().flat_map(|e| &e.checklist).map(|checklist| 1 + checklist.steps.len()).sum();
    entries.len() + cards_and_changes + rows_and_kinds + steps + checklists_and_their_steps
}

fn rows_and_kinds_in(proposal: &PastProposal) -> usize {
    match proposal {
        PastProposal::Accepted { tracks, left_out, .. } => tracks.iter().map(|row| 1 + row.kinds.len()).sum::<usize>() + left_out.len(),
        PastProposal::SetAside { .. } | PastProposal::Discarded => 0,
    }
}

fn items_kept(set_aside: &[SetAside]) -> usize {
    set_aside.iter().map(items_held).sum()
}

fn holds_more_than_shown(items: usize, what: &str) -> Option<String> {
    (items > MAX_CHAT_ITEMS).then(|| format!("{what} holds more than the {MAX_CHAT_ITEMS} messages, cards, changes and notes SAW shows"))
}

fn within_what_the_conversation_leaves(held: usize, set_aside: &[SetAside]) -> &[SetAside] {
    let left = MAX_CHAT_ITEMS - held;
    let mut kept = 0;
    let fits = set_aside.iter().take_while(|one| { kept += items_held(one); kept <= left }).count();
    &set_aside[..fits]
}

pub fn chat_text_to_save(entries: &[ChatEntry], lyrics: &[LyricsCard], summary: Option<&ChatSummary>, set_aside: &[SetAside]) -> Result<String, StorageError> {
    let held = items_in(entries) + items_in_lyrics(lyrics);
    if let Some(why) = holds_more_than_shown(held, "the conversation") {
        return Err(StorageError::NotWritten(why));
    }
    if has_a_number_twice(lyrics) {
        return Err(StorageError::NotWritten(LYRICS_NUMBERED_TWICE.to_string()));
    }
    let set_aside = within_what_the_conversation_leaves(held, set_aside);
    let text = chat_file_text(entries, lyrics, summary, set_aside);
    CHAT_KIND.check_fits_to_write(&text)?;
    Ok(text)
}

const LYRICS_NUMBERED_TWICE: &str = "two lyrics cards have the same number";

fn chat_file_text(entries: &[ChatEntry], lyrics: &[LyricsCard], summary: Option<&ChatSummary>, set_aside: &[SetAside]) -> String {
    let file = ChatFileOut {
        format: CHAT_KIND.format,
        version: chat_version_holding(lyrics),
        entries,
        lyrics,
        summary,
        set_aside: set_aside.iter().map(KeptFile::of).collect(),
    };
    file_text(&file, &CHAT_KIND)
}

pub fn chat_from_saved_bytes(bytes: Vec<u8>, last_written: SystemTime, kit_tracks: &HashSet<TrackId>) -> Result<SavedChat, StorageError> {
    let file: ChatFileIn = parse_file(&as_text(bytes, &CHAT_KIND)?, &CHAT_KIND)?;
    let (entries, lyrics) = lyrics_lifted_from_entries(file.entries, file.lyrics, millis_since_1970(last_written));
    if has_a_number_twice(&lyrics) {
        return Err(damaged(format!("the {}: {LYRICS_NUMBERED_TWICE}", CHAT_KIND.called)));
    }
    let pad_at = CHAT_KIND.pad_at_in(file.version);
    let kept_files = file.set_aside.into_iter().map(|kept| kept.with_hits_read_through(pad_at, kit_tracks)).collect();
    let set_aside = kept_from_files(kept_files).map_err(|why| damaged(format!("the {} {why}", CHAT_KIND.called)))?;
    let held = items_in(&entries) + items_in_lyrics(&lyrics) + items_kept(&set_aside);
    if let Some(why) = holds_more_than_shown(held, &format!("the {}", CHAT_KIND.called)) {
        return Err(StorageError::NotRead(why));
    }
    let summary = file.summary.filter(|summary| summary.stands_within(&entries));
    CHAT_KIND.check_saves_again(&chat_file_text(&entries, &lyrics, summary.as_ref(), &set_aside))?;
    let ids_named = entries.iter().filter_map(id_named).collect();
    let entries = entries.into_iter().map(|entry| with_a_card_not_kept_as_discarded(entry, &set_aside)).collect();
    Ok(SavedChat { entries, lyrics, summary, set_aside, ids_named })
}

fn id_named(entry: &ChatEntry) -> Option<u32> {
    match entry.proposal {
        Some(PastProposal::SetAside { id } | PastProposal::Accepted { id: Some(id), .. }) => Some(id),
        _ => None,
    }
}

fn with_a_card_not_kept_as_discarded(entry: ChatEntry, set_aside: &[SetAside]) -> ChatEntry {
    let not_kept = id_named(&entry).is_some_and(|id| set_aside.iter().all(|kept| kept.proposal.id != id));
    if not_kept { ChatEntry { proposal: Some(PastProposal::Discarded), ..entry } } else { entry }
}

#[cfg(test)]
mod tests {
    use super::{PROJECT_KIND, PadAt, ProjectFile, parse_file};
    use crate::{AudioSource, Clip, ClipId, Note, Pad, Project, Sound, TimeSignature, TrackKind};

    const ONE_BAR: u64 = 3840;
    const AT_C2: u8 = 36;

    struct Saved {
        project: Project,
        drums: ClipId,
        bass: ClipId,
        take: ClipId,
    }

    fn take_source() -> AudioSource {
        AudioSource::new("audio/take.wav", 0, 88_200, 44_100)
    }

    fn a_kit_a_bass_and_a_take_each_with_a_clip() -> Saved {
        let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
        let hit = |pitch, start_tick| Note::new(pitch, start_tick, 240, 100);
        let kit = project.add_track_playing("Drums", Sound::DrumKit);
        let drums = project.add_clip(Clip::midi(ONE_BAR, vec![hit(Pad::Kick.pitch(), 0), hit(Pad::Snare.pitch(), 480), hit(Pad::Kick.pitch(), ONE_BAR + 240)]));
        project.place_clip(kit, drums, 0);
        let pitched = project.add_track_playing("Bass", Sound::Bass);
        let bass = project.add_clip(Clip::midi(ONE_BAR, vec![hit(AT_C2, 0)]));
        project.place_clip(pitched, bass, 0);
        let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
        let take = project.add_clip(Clip::audio(ONE_BAR, take_source()));
        project.place_clip(vocals, take, 0);
        Saved { project, drums, bass, take }
    }

    fn pitches_in(project: &Project, clip: ClipId) -> Vec<u8> {
        project.clip(clip).unwrap().notes().iter().map(|(_, note)| note.pitch).collect()
    }

    #[test]
    fn only_a_kit_tracks_hits_are_read_through_the_pad_map_hidden_ones_too() {
        let saved = a_kit_a_bass_and_a_take_each_with_a_clip();
        let file: ProjectFile = parse_file(&saved.project.to_file_text(), &PROJECT_KIND).unwrap();

        let opened = file.into_project_reading_hits_through(|_| Some(Pad::OpenHat)).unwrap();

        assert_eq!(pitches_in(&opened, saved.drums), [Pad::OpenHat.pitch(); 3]);
        assert_eq!(pitches_in(&opened, saved.bass), [AT_C2]);
        assert_eq!(opened.clip(saved.take).unwrap().audio_source(), Some(&take_source()));
    }

    fn opened_from_a_kit_clip_of(pitches: &[u8], pad_at: PadAt) -> Result<Vec<u8>, String> {
        let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
        let kit = project.add_track_playing("Drums", Sound::DrumKit);
        let clip = project.add_clip(Clip::midi(ONE_BAR, pitches.iter().map(|&pitch| Note::new(pitch, 0, 240, 100)).collect()));
        project.place_clip(kit, clip, 0);
        let file: ProjectFile = parse_file(&project.to_file_text(), &PROJECT_KIND).unwrap();
        let opened = file.into_project_reading_hits_through(pad_at).map_err(|refused| refused.to_string())?;
        Ok(pitches_in(&opened, clip))
    }

    #[test]
    fn the_refusal_of_a_hit_on_no_pad_checks_it_as_mapped_and_names_the_pitch_saved() {
        const ON_NO_PAD_TODAY: u8 = 50;
        const ON_NO_PAD_EVER: u8 = 20;
        let fifty_was_the_kick = |pitch| if pitch == ON_NO_PAD_TODAY { Some(Pad::Kick) } else { None };

        assert_eq!(opened_from_a_kit_clip_of(&[ON_NO_PAD_TODAY], fifty_was_the_kick), Ok(vec![Pad::Kick.pitch()]));
        assert_eq!(
            opened_from_a_kit_clip_of(&[ON_NO_PAD_TODAY, ON_NO_PAD_EVER], fifty_was_the_kick),
            Err(format!("it is damaged: drum track \"Drums\" has a note of pitch {ON_NO_PAD_EVER}, which is none of the kit's pads"))
        );
    }
}
