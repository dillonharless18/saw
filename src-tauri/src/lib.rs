use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use saw_core::storage::{self, ChatEntry, StorageError};
use saw_core::{
    BarsCopied, BarsCopy, ClipId, Command, CommandError, Hearing, Key, KeyChange, MixChange, NoteId, NoteRef, NotesWrite, Project, ProjectSettings,
    PADS, Pad, Proposal, REST_VOLUME, SCALES, SOUNDS, SavePoint, Session, SettingsChange, Sound, TimeSignature, Track, TrackChange, TrackId, TrackSetting, Transform, TransformTarget, Variation,
};
use saw_engine::output::{OutputInfo, start_default_output};
use saw_engine::{EngineHandle, Sequence};
use security_framework::passwords::{get_generic_password, set_generic_password};
use serde::{Deserialize, Serialize};
use tauri::menu::{IsMenuItem, Menu, MenuEvent, MenuItem, MenuItemKind, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::DialogExt;

mod quit;

/// How often the playhead position is pushed to the UI.
const PLAYHEAD_INTERVAL: Duration = Duration::from_millis(33);

/// App state. Only UI-side threads take these locks; the audio thread
/// receives everything through the engine's lock-free queue.
struct AppState {
    engine: Arc<Mutex<EngineHandle>>,
    /// The project, its undo history and any pending proposal. Locked before the engine.
    session: Arc<Mutex<Session>>,
    /// The folder the open project was saved in or opened from, if any. Locked after the session.
    folder: Mutex<Option<PathBuf>>,
    /// Something to tell the user once the window is up: why the last project was not reopened.
    launch_notice: Mutex<Option<String>>,
    /// The output device's rate, for building sequences after each edit.
    sample_rate: u32,
}

/// What the UI needs to draw the piano roll.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProjectView {
    tempo_bpm: f64,
    /// The meter, chosen when the project was made.
    time_signature: TimeSignatureDto,
    ticks_per_beat: u64,
    ticks_per_bar: u64,
    /// The project's length, in bars and as the tick it ends at.
    length_bars: u32,
    length_ticks: u64,
    loop_range: TickRange,
    /// The key the project is in, if any.
    key: Option<KeyView>,
    /// Every track, in order.
    tracks: Vec<TrackView>,
    /// Whether any track's notes are drawn behind another's at all.
    others_shown: bool,
    /// Where a track's volume rests: the position at which it plays as written.
    rest_volume: f32,
    /// Every sound a track can have, in the order to offer them.
    sounds: Vec<SoundView>,
    /// The drum kit's pads, lowest pitch first: the rows of a drum track, from the bottom.
    pads: Vec<PadView>,
    /// The first track: the one the app shows until another is chosen.
    track_id: Option<u32>,
    /// Every track's notes, each with its track.
    notes: Vec<NoteView>,
    /// The AI edit waiting to be accepted or rejected, if any.
    proposal: Option<ProposalView>,
    /// The ids of the steps in effect (made and not undone), oldest first;
    /// the last is what the next undo would undo. A step keeps its id, so
    /// the UI can tell whether a change it showed still stands.
    done_steps: Vec<u64>,
    /// The id of the step the next redo would bring back, if any.
    redo_step: Option<u64>,
    /// Whether the project differs from what was last saved (or opened, or made).
    unsaved: bool,
}

/// A key as the UI shows it: what it is, and the notes it holds, so the UI
/// needs no table of scales of its own.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct KeyView {
    /// 0 is C, 11 is B.
    root: u8,
    /// The scale's id.
    scale: &'static str,
    /// The notes in the key whatever their octave, 0 (C) to 11 (B).
    pitch_classes: Vec<u8>,
}

impl From<Key> for KeyView {
    fn from(key: Key) -> Self {
        KeyView {
            root: key.root(),
            scale: key.scale().id,
            pitch_classes: key.pitch_classes(),
        }
    }
}

/// A scale as the UI offers it.
#[derive(Serialize)]
struct ScaleView {
    id: &'static str,
    name: &'static str,
}

#[derive(Deserialize)]
struct KeyDto {
    root: u8,
    scale: String,
}

/// A pending proposal (see `Proposal` in the core). `parts` are those of
/// the selected variation: what the roll draws, track by track.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProposalView {
    id: u32,
    /// Every variation, in order; `selected` indexes into it.
    variations: Vec<VariationView>,
    selected: usize,
    /// What the selected variation would do to each track it changes. Never empty.
    parts: Vec<PartView>,
    /// Which side is playing: the A/B of auditioning.
    hearing: HearingDto,
}

/// What a variation would do to one track (see `Part` in the core).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PartView {
    track_id: u32,
    range: TickRange,
    removed: Vec<NoteRefDto>,
    added: Vec<ProposedNote>,
}

#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
enum HearingDto {
    Original,
    Proposal,
}

impl From<Hearing> for HearingDto {
    fn from(hearing: Hearing) -> Self {
        match hearing {
            Hearing::Original => HearingDto::Original,
            Hearing::Proposal => HearingDto::Proposal,
        }
    }
}

impl From<HearingDto> for Hearing {
    fn from(hearing: HearingDto) -> Self {
        match hearing {
            HearingDto::Original => Hearing::Original,
            HearingDto::Proposal => Hearing::Proposal,
        }
    }
}

/// A variation as its tab shows it: its label and how many notes it changes.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VariationView {
    label: String,
    added: usize,
    removed: usize,
}

/// A note a proposal would add; it has no identity until accepted.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProposedNote {
    pitch: u8,
    start_tick: u64,
    duration_ticks: u64,
    velocity: u8,
}

impl ProposalView {
    fn of(proposal: &Proposal, hearing: Hearing) -> Self {
        Self {
            hearing: hearing.into(),
            id: proposal.id,
            variations: proposal
                .variations
                .iter()
                .map(|v| VariationView {
                    label: v.label.clone(),
                    added: notes_added(v),
                    removed: notes_removed(v),
                })
                .collect(),
            selected: proposal.selected,
            parts: proposal
                .chosen()
                .parts
                .iter()
                .map(|part| PartView {
                    track_id: part.track.0,
                    range: TickRange {
                        start_tick: part.start_tick,
                        end_tick: part.end_tick,
                    },
                    removed: part.removed.iter().copied().map(Into::into).collect(),
                    added: part
                        .added
                        .iter()
                        .map(|n| ProposedNote {
                            pitch: n.pitch,
                            start_tick: n.start_tick,
                            duration_ticks: n.duration_ticks,
                            velocity: n.velocity,
                        })
                        .collect(),
                })
                .collect(),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TickRange {
    start_tick: u64,
    end_tick: u64,
}

/// A track as the UI lists it: its name, and how it is heard and shown.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TrackView {
    id: u32,
    name: String,
    /// What its notes are played with: the word for one of the core's sounds ("synth", "bass", "drums" and the rest).
    sound: &'static str,
    muted: bool,
    soloed: bool,
    /// The fader's position, 0 to 1.
    volume: f32,
    shown_on_others: bool,
    shows_others: bool,
}

/// A sound a track can have: its word, what it is called, and whether its
/// notes are hits on the kit's pads, not pitches.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SoundView {
    id: &'static str,
    name: &'static str,
    kit: bool,
    /// The rows an empty track with this sound shows: where the sound sits.
    low_pitch: u8,
    high_pitch: u8,
}

/// A pad of the drum kit: the pitch its hits are written as, and what it is called.
#[derive(Serialize)]
struct PadView {
    pitch: u8,
    name: &'static str,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum TrackSettingDto {
    Muted { on: bool },
    Soloed { on: bool },
    Volume { volume: f32 },
    ShownOnOthers { on: bool },
    ShowsOthers { on: bool },
}

impl From<TrackSettingDto> for TrackSetting {
    fn from(dto: TrackSettingDto) -> Self {
        match dto {
            TrackSettingDto::Muted { on } => TrackSetting::Muted(on),
            TrackSettingDto::Soloed { on } => TrackSetting::Soloed(on),
            TrackSettingDto::Volume { volume } => TrackSetting::Volume(volume),
            TrackSettingDto::ShownOnOthers { on } => TrackSetting::ShownOnOthers(on),
            TrackSettingDto::ShowsOthers { on } => TrackSetting::ShowsOthers(on),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NoteView {
    clip_id: u32,
    note_id: u32,
    track_id: u32,
    pitch: u8,
    start_tick: u64,
    duration_ticks: u64,
    velocity: u8,
}

/// A time signature as the UI sends and receives it.
#[derive(Serialize, Deserialize, Clone, Copy)]
struct TimeSignatureDto {
    numerator: u8,
    denominator: u8,
}

impl ProjectView {
    fn of(session: &Session) -> Self {
        let project = session.project();
        let ts = project.time_signature();
        let (start_tick, end_tick) = project.loop_range();
        Self {
            tempo_bpm: project.tempo_bpm(),
            time_signature: TimeSignatureDto {
                numerator: ts.numerator,
                denominator: ts.denominator,
            },
            ticks_per_beat: ts.ticks_per_beat(),
            ticks_per_bar: ts.ticks_per_bar(),
            length_bars: project.length_bars(),
            length_ticks: project.length_ticks(),
            loop_range: TickRange {
                start_tick,
                end_tick,
            },
            key: project.key().map(Into::into),
            tracks: project
                .tracks()
                .iter()
                .map(|t| TrackView {
                    id: t.id.0,
                    name: t.name.clone(),
                    sound: t.sound.id(),
                    muted: t.muted,
                    soloed: t.soloed,
                    volume: t.volume,
                    shown_on_others: t.shown_on_others,
                    shows_others: t.shows_others,
                })
                .collect(),
            others_shown: project.others_shown(),
            rest_volume: REST_VOLUME,
            sounds: SOUNDS
                .iter()
                .map(|sound| {
                    let (low_pitch, high_pitch) = sound.home_range();
                    SoundView {
                        id: sound.id(),
                        name: sound.track_name(),
                        kit: sound.is_kit(),
                        low_pitch,
                        high_pitch,
                    }
                })
                .collect(),
            pads: PADS
                .iter()
                .map(|pad| PadView {
                    pitch: pad.pitch(),
                    name: pad.name(),
                })
                .collect(),
            track_id: project.tracks().first().map(|t| t.id.0),
            notes: project
                .timeline_notes()
                .iter()
                .map(|n| NoteView {
                    clip_id: n.id.clip.0,
                    note_id: n.id.note.0,
                    track_id: n.track.0,
                    pitch: n.pitch,
                    start_tick: n.start_tick,
                    duration_ticks: n.duration_ticks,
                    velocity: n.velocity,
                })
                .collect(),
            proposal: session.proposal().map(|p| ProposalView::of(p, session.hearing())),
            done_steps: session.done_step_ids(),
            redo_step: session.redo_step_id(),
            unsaved: session.has_unsaved_changes(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
struct NoteRefDto {
    clip_id: u32,
    note_id: u32,
}

impl From<NoteRefDto> for NoteRef {
    fn from(r: NoteRefDto) -> Self {
        NoteRef {
            clip: ClipId(r.clip_id),
            note: NoteId(r.note_id),
        }
    }
}

impl From<NoteRef> for NoteRefDto {
    fn from(r: NoteRef) -> Self {
        NoteRefDto {
            clip_id: r.clip.0,
            note_id: r.note.0,
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum CommandDto {
    AddNote {
        track_id: u32,
        pitch: u8,
        start_tick: u64,
        duration_ticks: u64,
        velocity: u8,
    },
    MoveNotes {
        notes: Vec<NoteRefDto>,
        delta_ticks: i64,
        delta_pitch: i32,
    },
    ResizeNotes {
        notes: Vec<NoteRefDto>,
        delta_ticks: i64,
    },
    DeleteNotes {
        notes: Vec<NoteRefDto>,
    },
    QuantiseNotes {
        notes: Vec<NoteRefDto>,
        step_ticks: u64,
    },
    SetVelocities {
        notes: Vec<NoteVelocityDto>,
    },
    SetLength {
        bars: u32,
    },
    SetKey {
        key: Option<KeyDto>,
    },
    RenameTrack {
        track_id: u32,
        name: String,
    },
    RemoveTrack {
        track_id: u32,
    },
    SetTrackSound {
        track_id: u32,
        sound: String,
    },
    SetLoop {
        start_tick: u64,
        end_tick: u64,
    },
    SetTempo {
        bpm: f64,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NoteVelocityDto {
    #[serde(flatten)]
    note: NoteRefDto,
    velocity: u8,
}

fn refs(notes: Vec<NoteRefDto>) -> Vec<NoteRef> {
    notes.into_iter().map(Into::into).collect()
}

impl TryFrom<CommandDto> for Command {
    type Error = String;

    fn try_from(dto: CommandDto) -> Result<Self, String> {
        Ok(match dto {
            CommandDto::AddNote {
                track_id,
                pitch,
                start_tick,
                duration_ticks,
                velocity,
            } => Command::AddNote {
                track: TrackId(track_id),
                pitch,
                start_tick,
                duration_ticks,
                velocity,
            },
            CommandDto::MoveNotes {
                notes,
                delta_ticks,
                delta_pitch,
            } => Command::MoveNotes {
                notes: refs(notes),
                delta_ticks,
                delta_pitch,
            },
            CommandDto::ResizeNotes { notes, delta_ticks } => Command::ResizeNotes {
                notes: refs(notes),
                delta_ticks,
            },
            CommandDto::DeleteNotes { notes } => Command::DeleteNotes { notes: refs(notes) },
            CommandDto::QuantiseNotes { notes, step_ticks } => Command::QuantiseNotes {
                notes: refs(notes),
                step_ticks,
            },
            CommandDto::SetVelocities { notes } => Command::SetVelocities {
                notes: notes.into_iter().map(|n| (n.note.into(), n.velocity)).collect(),
            },
            CommandDto::SetLength { bars } => Command::SetLength { bars },
            CommandDto::SetLoop { start_tick, end_tick } => Command::SetLoop { start_tick, end_tick },
            CommandDto::SetTempo { bpm } => Command::SetTempo { bpm },
            CommandDto::RenameTrack { track_id, name } => Command::RenameTrack {
                track: TrackId(track_id),
                name,
            },
            CommandDto::RemoveTrack { track_id } => Command::RemoveTrack {
                track: TrackId(track_id),
            },
            CommandDto::SetTrackSound { track_id, sound } => Command::SetTrackSound {
                track: TrackId(track_id),
                sound: sound_called(&sound)?,
            },
            CommandDto::SetKey { key: None } => Command::SetKey { key: None },
            CommandDto::SetKey {
                key: Some(KeyDto { root, scale }),
            } => {
                let key = Key::named(root, &scale).map_err(|e| e.to_string())?;
                Command::SetKey { key: Some(key) }
            }
        })
    }
}

/// The project after an edit, plus the notes the edit created or changed.
#[derive(Serialize)]
struct EditResult {
    project: ProjectView,
    notes: Vec<NoteRefDto>,
}

/// Lock shared state for an IPC command, turning a poisoned lock into an error for the UI.
fn lock<'a, T>(mutex: &'a Mutex<T>, name: &str) -> Result<MutexGuard<'a, T>, String> {
    mutex.lock().map_err(|_| format!("{name} lock poisoned"))
}

/// Toggle playback; returns whether the engine is now playing.
#[tauri::command]
fn toggle_playback(state: tauri::State<'_, AppState>) -> Result<bool, String> {
    Ok(lock(&state.engine, "engine")?.toggle())
}

/// Move the playhead to `tick` (or to the loop's start, if `tick` is at or
/// past the loop's end). Playback carries on from there, or starts
/// there when next played; it is also where the playhead returns on stop.
#[tauri::command]
fn seek(state: tauri::State<'_, AppState>, tick: u64) -> Result<(), String> {
    let frame = lock(&state.session, "session")?
        .project()
        .frame_at_tick(tick, state.sample_rate);
    lock(&state.engine, "engine")?.seek(frame);
    Ok(())
}

#[tauri::command]
fn get_project(state: tauri::State<'_, AppState>) -> Result<ProjectView, String> {
    Ok(ProjectView::of(&*lock(&state.session, "session")?))
}

/// Replace the open project with `project`, kept in `folder` if it has been
/// saved: a fresh session (no undo history, no proposal), playback stopped,
/// the playhead at the start.
fn replace_project(state: &AppState, project: Project, folder: Option<PathBuf>) -> Result<ProjectView, String> {
    // Every lock first (session, folder, engine, as everywhere), so the project is not half replaced if one fails.
    let mut session = lock(&state.session, "session")?;
    let mut saved_in = lock(&state.folder, "folder")?;
    let mut engine = lock(&state.engine, "engine")?;
    *session = Session::new(project);
    *saved_in = folder;
    engine.stop();
    engine.load(Sequence::from_project(&session.audible(), state.sample_rate));
    engine.seek(0);
    Ok(ProjectView::of(&session))
}

/// Start a new, empty project in the given meter, in place of the open one.
#[tauri::command]
fn new_project(state: tauri::State<'_, AppState>, time_signature: TimeSignatureDto) -> Result<ProjectView, String> {
    replace_project(&state, Project::empty(time_signature.asked()?), None)
}

impl TimeSignatureDto {
    fn asked(self) -> Result<TimeSignature, String> {
        TimeSignature::try_new(self.numerator, self.denominator).map_err(|e| e.to_string())
    }
}

/// Start from the demo loop, in place of the open project.
#[tauri::command]
fn new_from_demo(state: tauri::State<'_, AppState>) -> Result<ProjectView, String> {
    replace_project(&state, Project::demo(), None)
}

/// The folder inside the user's Music folder where projects are kept by default.
const PROJECTS_FOLDER: &str = "SAW";
/// What a project that has never been saved is offered as a name.
const UNTITLED: &str = "Untitled";

const LAST_PROJECT_MARKER: &str = "last-project.txt";

fn projects_folder_in(music: &Path) -> PathBuf {
    music.join(PROJECTS_FOLDER)
}

fn last_project_marker_in(config: &Path) -> PathBuf {
    config.join(LAST_PROJECT_MARKER)
}

/// Where the save and open panels start: `~/Music/SAW`.
fn projects_folder(app: &AppHandle) -> Option<PathBuf> {
    app.path().audio_dir().ok().map(|music| projects_folder_in(&music))
}

/// The file that notes which project to reopen at the next launch.
fn last_project_marker(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|config| last_project_marker_in(&config))
}

/// Note `folder` as the project to reopen at the next launch.
fn remember_as_last(app: &AppHandle, folder: &Path) {
    if let Some(marker) = last_project_marker(app) {
        storage::remember_last(&marker, folder);
    }
}

/// The open project's name (its folder's, without `.saw`), or `None` if it has never been saved.
#[tauri::command]
fn project_name(state: tauri::State<'_, AppState>) -> Result<Option<String>, String> {
    Ok(lock(&state.folder, "folder")?.as_deref().map(storage::project_name))
}

/// Ask where to save a project called `name`. `None` if the user cancels.
/// Blocks until answered, so it must not run on the main thread or with a lock held.
fn ask_where_to_save(app: &AppHandle, window: &tauri::WebviewWindow, name: &str) -> Result<Option<PathBuf>, String> {
    let mut panel = app
        .dialog()
        .file()
        .set_parent(window)
        .set_title("Save project")
        .add_filter("SAW project", &[storage::FOLDER_EXTENSION])
        .set_file_name(with_project_ending(name));
    if let Some(folder) = projects_folder(app).filter(|folder| made_if_missing(folder)) {
        panel = panel.set_directory(folder);
    }
    let Some(chosen) = panel.blocking_save_file().and_then(|chosen| chosen.into_path().ok()) else {
        return Ok(None);
    };
    match ending_given(chosen) {
        ChosenFolder::AsTyped(folder) => Ok(Some(folder)),
        ChosenFolder::EndingAdded(folder) if folder.exists() => Err(already_there_words(&folder)),
        ChosenFolder::EndingAdded(folder) => Ok(Some(folder)),
    }
}

fn made_if_missing(folder: &Path) -> bool {
    std::fs::create_dir_all(folder).is_ok()
}

fn with_project_ending(name: &str) -> String {
    format!("{name}.{}", storage::FOLDER_EXTENSION)
}

#[derive(Debug, PartialEq)]
enum ChosenFolder {
    AsTyped(PathBuf),
    EndingAdded(PathBuf),
}

fn ending_given(mut folder: PathBuf) -> ChosenFolder {
    if folder.extension().is_none_or(|e| e != storage::FOLDER_EXTENSION) {
        let mut name = folder.file_name().unwrap_or_default().to_os_string();
        name.push(format!(".{}", storage::FOLDER_EXTENSION));
        folder.set_file_name(name);
        ChosenFolder::EndingAdded(folder)
    } else {
        ChosenFolder::AsTyped(folder)
    }
}

fn already_there_words(folder: &Path) -> String {
    format!(
        "Could not save: “{}” is already there. Save again and choose it by its full name, or another name.",
        folder.file_name().unwrap_or_default().to_string_lossy()
    )
}

enum SaveTo {
    Known(PathBuf),
    Ask { name: String },
}

fn where_to_save(known: Option<PathBuf>, save_as: bool) -> SaveTo {
    match known {
        Some(folder) if !save_as => SaveTo::Known(folder),
        known => SaveTo::Ask {
            name: known.as_deref().map(storage::project_name).unwrap_or_else(|| UNTITLED.to_string()),
        },
    }
}

fn copy_to_save(session: &Session) -> (Project, SavePoint) {
    (session.project().clone(), session.save_point())
}

fn could_not_save_words(name: &str, error: &StorageError) -> String {
    format!("Could not save “{name}”: {error}")
}

/// Save the open project: where it was last saved or opened from, or, if it
/// has no such place or `save_as` is set, where the user says. Returns the
/// project (now with nothing unsaved) and its name, or `None` if the user
/// cancelled. The undo history and an open proposal are not saved.
#[tauri::command(async)]
fn save_project(
    app: AppHandle,
    window: tauri::WebviewWindow,
    state: tauri::State<'_, AppState>,
    save_as: bool,
) -> Result<Option<NamedProject>, String> {
    let known = lock(&state.folder, "folder")?.clone();
    let folder = match where_to_save(known, save_as) {
        SaveTo::Known(folder) => folder,
        SaveTo::Ask { name } => {
            let Some(folder) = ask_where_to_save(&app, &window, &name)? else {
                return Ok(None);
            };
            folder
        }
    };
    let name = storage::project_name(&folder);
    // The project as it is now, which is what the user sees. Copied, so the
    // session is not held (and every other command kept waiting) while the disk is written.
    let (project, point) = copy_to_save(&*lock(&state.session, "session")?);
    storage::save(&folder, &project).map_err(|e| could_not_save_words(&name, &e))?;
    remember_as_last(&app, &folder);
    let mut session = lock(&state.session, "session")?;
    // What was written is the project as it stood at `point`; an edit made since stays unsaved.
    session.mark_saved(point);
    *lock(&state.folder, "folder")? = Some(folder);
    Ok(Some(NamedProject {
        project: ProjectView::of(&session),
        name,
    }))
}

/// A project that was just saved or opened, and its name.
#[derive(Serialize)]
struct NamedProject {
    project: ProjectView,
    name: String,
}

/// Ask for a saved project and open it in place of the open one. `None` if
/// the user cancelled. If it cannot be read, the error says why and the
/// open project is untouched.
#[tauri::command(async)]
fn open_saved_project(
    app: AppHandle,
    window: tauri::WebviewWindow,
    state: tauri::State<'_, AppState>,
) -> Result<Option<NamedProject>, String> {
    let mut panel = app.dialog().file().set_parent(&window).set_title("Open project");
    if let Some(folder) = projects_folder(&app).filter(|folder| folder.is_dir()) {
        panel = panel.set_directory(folder);
    }
    let Some(folder) = panel.blocking_pick_folder().and_then(|chosen| chosen.into_path().ok()) else {
        return Ok(None);
    };
    let name = storage::project_name(&folder);
    let project = storage::open(&folder).map_err(|e| could_not_open_words(&name, &e))?;
    remember_as_last(&app, &folder);
    let project = replace_project(&state, project, Some(folder))?;
    Ok(Some(NamedProject { project, name }))
}

fn could_not_open_words(name: &str, error: &StorageError) -> String {
    let hint = match error {
        StorageError::NotAProject => format!(
            ". Choose a project's own folder: its name ends in .{}",
            storage::FOLDER_EXTENSION
        ),
        _ => String::new(),
    };
    format!("Could not open “{name}”: {error}{hint}")
}

/// The conversation saved with the open project, oldest first: empty if the
/// project has never been saved or has no saved conversation. A chat file
/// that cannot be read is an error; the project itself is unaffected.
///
/// Like `save_chat`, this is not an async command: it runs on the main
/// thread in the order asked, so it reads or writes the folder of the
/// project that was open when the UI asked, never one opened since.
#[tauri::command]
fn load_chat(state: tauri::State<'_, AppState>) -> Result<Vec<ChatEntry>, String> {
    let Some(folder) = lock(&state.folder, "folder")?.clone() else {
        return Ok(Vec::new());
    };
    storage::open_chat(&folder).map_err(|e| chat_not_shown_words(&e))
}

/// Save the conversation with the open project, in place of the one saved
/// before. Returns false, having written nothing, if the project has no
/// folder yet: the UI keeps the conversation and saves it with the project.
#[tauri::command]
fn save_chat(state: tauri::State<'_, AppState>, entries: Vec<ChatEntry>) -> Result<bool, String> {
    let Some(folder) = lock(&state.folder, "folder")?.clone() else {
        return Ok(false);
    };
    storage::save_chat(&folder, &entries).map_err(|e| chat_not_saved_words(&e))?;
    Ok(true)
}

fn chat_not_shown_words(error: &StorageError) -> String {
    format!("The saved conversation could not be shown: {error}")
}

fn chat_not_saved_words(error: &StorageError) -> String {
    format!("The conversation could not be saved: {error}")
}

fn why_not_reopened(error: StorageError, folder: &Path, still_there: impl FnOnce() -> bool) -> String {
    match error {
        StorageError::NotAProject if !still_there() => format!("it is no longer at {}", folder.display()),
        error => error.to_string(),
    }
}

fn not_reopened_notice(name: &str, why: &str) -> String {
    format!("Could not reopen “{name}”: {why}. A new project was started instead.")
}

/// Open the project that was open last, if one is noted. If it cannot be
/// opened the app stays on its new project, forgets the note, and keeps the
/// reason for the UI to show.
fn reopen_last_project(app: &AppHandle, state: &AppState) {
    let Some(marker) = last_project_marker(app) else {
        return;
    };
    let Some(folder) = storage::last_project(&marker) else {
        return;
    };
    let name = storage::project_name(&folder);
    let reopened = storage::open(&folder)
        .map_err(|e| why_not_reopened(e, &folder, || folder.exists()))
        .and_then(|project| replace_project(state, project, Some(folder.clone())));
    if let Err(why) = reopened {
        storage::forget_last(&marker);
        if let Ok(mut notice) = state.launch_notice.lock() {
            *notice = Some(not_reopened_notice(&name, &why));
        }
    }
}

/// Why the last project was not reopened at launch, if it was not. Given once.
#[tauri::command]
fn launch_notice(state: tauri::State<'_, AppState>) -> Result<Option<String>, String> {
    Ok(lock(&state.launch_notice, "launch notice")?.take())
}

/// Show `title` in the window's title bar: the project's name and whether it has unsaved changes.
#[tauri::command]
fn set_window_title(window: tauri::WebviewWindow, title: String) -> Result<(), String> {
    window.set_title(&title).map_err(|e| e.to_string())
}

/// The event that tells the UI an item of the File menu was chosen; its
/// payload is which (`FileMenuItem` in `ui/bridge.ts`). The UI does the
/// work, as it does for the same shortcuts, because it is the UI that knows
/// whether a dialog is up or Claude is answering.
const FILE_MENU_CHOSEN: &str = "file-menu";
/// The File menu's own items: id (also the event's payload), text, shortcut.
const FILE_MENU_ITEMS: [(&str, &str, &str); 4] = [
    ("new", "New…", "CmdOrCtrl+N"),
    ("open", "Open…", "CmdOrCtrl+O"),
    ("save", "Save", "CmdOrCtrl+S"),
    ("saveAs", "Save As…", "CmdOrCtrl+Shift+S"),
];

/// Put New, Open, Save and Save As at the top of the File menu (making the
/// menu if the stock one has none).
fn add_file_items(app: &AppHandle, menu: &Menu<tauri::Wry>) -> tauri::Result<()> {
    let [new, open, save, save_as] = FILE_MENU_ITEMS
        .map(|(id, text, shortcut)| MenuItem::with_id(app, id, text, true, Some(shortcut)));
    let (new, open, save, save_as) = (new?, open?, save?, save_as?);
    let (after_open, after_save) = (PredefinedMenuItem::separator(app)?, PredefinedMenuItem::separator(app)?);
    let items: [&dyn IsMenuItem<tauri::Wry>; 6] = [&new, &open, &after_open, &save, &save_as, &after_save];

    match stock_file_menu(menu)? {
        Some(file) => file.prepend_items(&items),
        None => menu.insert(
            &Submenu::with_items(app, FILE_MENU_TITLE, true, all_but_the_foot_separator(&items))?,
            FILE_MENU_POSITION_AFTER_THE_APP_MENU,
        ),
    }
}

const FILE_MENU_TITLE: &str = "File";
const FILE_MENU_POSITION_AFTER_THE_APP_MENU: usize = 1;

fn stock_file_menu(menu: &Menu<tauri::Wry>) -> tauri::Result<Option<Submenu<tauri::Wry>>> {
    Ok(menu.items()?.into_iter().find_map(|item| match item {
        MenuItemKind::Submenu(submenu) if submenu.text().is_ok_and(|text| text == FILE_MENU_TITLE) => Some(submenu),
        _ => None,
    }))
}

fn all_but_the_foot_separator<T>(items: &[T]) -> &[T] {
    &items[..items.len() - 1]
}

#[derive(Debug, PartialEq)]
enum MenuChoice<'a> {
    Quit,
    FileItem(&'a str),
    NotOurs,
}

fn menu_choice(id: &str) -> MenuChoice<'_> {
    if id == quit::MENU_ID {
        MenuChoice::Quit
    } else if FILE_MENU_ITEMS.iter().any(|(item, _, _)| *item == id) {
        MenuChoice::FileItem(id)
    } else {
        MenuChoice::NotOurs
    }
}

fn on_menu_event(app: &AppHandle, event: MenuEvent) {
    match menu_choice(event.id().as_ref()) {
        MenuChoice::Quit => quit::quit_or_ask(app),
        MenuChoice::FileItem(id) => {
            if let Err(error) = app.emit(FILE_MENU_CHOSEN, id) {
                eprintln!("warning: the File menu's {id} did not reach the window: {error}");
            }
        }
        MenuChoice::NotOurs => {}
    }
}

/// The stock menu, with the app menu's Quit replaced by one of our own and
/// the file commands added. The stock Quit calls macOS's `terminate:`
/// directly, which nothing can stop, so it would quit past the
/// unsaved-changes prompt.
fn app_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::default(app)?;
    add_file_items(app, &menu)?;
    quit::use_own_quit_item(app, &menu)?;
    Ok(menu)
}

/// Hand the engine what the session should sound like: the project, or the
/// proposal being auditioned over it. It takes effect from the next audio
/// block, lock-free.
fn play_session(state: &AppState, session: &Session) -> Result<(), String> {
    lock(&state.engine, "engine")?.load(Sequence::from_project(&session.audible(), state.sample_rate));
    Ok(())
}

/// Change the project through the session, let the engine hear it, and return
/// the new state with the notes the change created or changed.
fn change(
    state: &AppState,
    change: impl FnOnce(&mut Session) -> Result<Vec<NoteRef>, CommandError>,
) -> Result<EditResult, String> {
    let mut session = lock(&state.session, "session")?;
    let outcome = change(&mut session);
    // Even a refused change can alter what should sound: it closes an open
    // proposal, which may have been the side playing.
    play_session(state, &session)?;
    EditResult::after(&session, outcome)
}

impl EditResult {
    fn after(session: &Session, outcome: Result<Vec<NoteRef>, CommandError>) -> Result<EditResult, String> {
        let touched = outcome.map_err(|e| e.to_string())?;
        Ok(EditResult {
            project: ProjectView::of(session),
            notes: touched.into_iter().map(Into::into).collect(),
        })
    }
}

/// Apply one hand edit as one undo step. An open proposal is rejected first,
/// unless the edit only changes settings (a track's name among them) and the proposal still fits.
#[tauri::command]
fn apply_command(state: tauri::State<'_, AppState>, command: CommandDto) -> Result<EditResult, String> {
    let command = Command::try_from(command)?;
    change(&state, |session| session.edit(vec![command]))
}

/// The sound whose word is `id` ("synth", "bass", "drums" and the rest).
fn sound_called(id: &str) -> Result<Sound, String> {
    Sound::with_id(id).ok_or_else(|| format!("there is no sound called \"{id}\""))
}

/// Add a track that plays `sound` (its word: "synth", "bass", "drums" and the rest), named after the
/// ones there are ("Synth 2", "Drums"), as one undo step. An open proposal
/// is rejected first, as for any edit.
#[tauri::command]
fn add_track(state: tauri::State<'_, AppState>, sound: String) -> Result<EditResult, String> {
    let sound = sound_called(&sound)?;
    change(&state, |session| {
        let name = session.project().next_track_name(sound.track_name());
        session.edit(vec![Command::AddTrack { name, sound }])
    })
}

/// Copy a track, notes and all, as a new track straight after it, named
/// after the original ("Bass copy", then "Bass copy 2"), as one undo step.
/// An open proposal is rejected first, as for any edit.
#[tauri::command]
fn duplicate_track(state: tauri::State<'_, AppState>, track_id: u32) -> Result<EditResult, String> {
    change(&state, |session| {
        let track = TrackId(track_id);
        let name = copy_name(session.project(), track);
        session.edit(vec![Command::DuplicateTrack { track, name }])
    })
}

fn copy_name(project: &Project, track: TrackId) -> String {
    let original = project.tracks().iter().find(|t| t.id == track);
    original.map_or(String::new(), |t| project.next_copy_name(&t.name))
}

/// How hard a pad is struck when it is played by itself: as a new hit is.
const AUDITION_VELOCITY: u8 = 100;

/// Play the drum kit's pad whose hits are written as `pitch`, by itself and
/// at once: to hear what it is. The project and the transport are left alone.
#[tauri::command]
fn audition_pad(state: tauri::State<'_, AppState>, pitch: u8) -> Result<(), String> {
    let pad = pad_written_as(pitch)?;
    lock(&state.engine, "engine")?.audition(pad, AUDITION_VELOCITY);
    Ok(())
}

fn pad_written_as(pitch: u8) -> Result<Pad, String> {
    Pad::at_pitch(pitch).ok_or_else(|| format!("no pad of the drum kit is written as pitch {pitch}"))
}

/// Give a track a setting of how it is heard or shown: mute, solo, volume,
/// or one of its switches for other tracks' notes. It takes effect at once,
/// is saved with the project, and is not an undo step.
#[tauri::command]
fn set_track_setting(
    state: tauri::State<'_, AppState>,
    track_id: u32,
    setting: TrackSettingDto,
) -> Result<ProjectView, String> {
    let mut session = lock(&state.session, "session")?;
    session
        .set_track_setting(TrackId(track_id), setting.into())
        .map_err(|e| e.to_string())?;
    // The engine plays each track at its level.
    play_session(&state, &session)?;
    Ok(ProjectView::of(&session))
}

/// Set whether any track's notes are drawn behind another's. Saved with the
/// project; not an undo step.
#[tauri::command]
fn set_others_shown(state: tauri::State<'_, AppState>, shown: bool) -> Result<ProjectView, String> {
    let mut session = lock(&state.session, "session")?;
    session.set_others_shown(shown);
    Ok(ProjectView::of(&session))
}

/// Every scale a project can be in, in the order to offer them.
#[tauri::command]
fn scales() -> Vec<ScaleView> {
    SCALES.iter().map(|scale| ScaleView { id: scale.id, name: scale.name }).collect()
}

/// Apply several hand edits as one undo step: if any is refused, none is
/// made. An open proposal is treated as `apply_command` treats it.
#[tauri::command]
fn apply_commands(state: tauri::State<'_, AppState>, commands: Vec<CommandDto>) -> Result<EditResult, String> {
    let commands = commands.into_iter().map(Command::try_from).collect::<Result<Vec<_>, _>>()?;
    change(&state, |session| session.edit(commands))
}

/// Undo the latest edit. With nothing to undo, the project comes back unchanged.
#[tauri::command]
fn undo(state: tauri::State<'_, AppState>) -> Result<EditResult, String> {
    change(&state, |session| Ok(session.undo()?.unwrap_or_default()))
}

/// Redo the edit undone last. With nothing to redo, the project comes back unchanged.
#[tauri::command]
fn redo(state: tauri::State<'_, AppState>) -> Result<EditResult, String> {
    change(&state, |session| Ok(session.redo()?.unwrap_or_default()))
}

/// Undo step `step`, if it is still the latest one; `undone` says whether it
/// was. Otherwise nothing changes: something else has been done since.
#[tauri::command]
fn undo_step(state: tauri::State<'_, AppState>, step: u64) -> Result<StepUndoResult, String> {
    let mut undone = false;
    let edit = change(&state, |session| {
        undone = session.undo_step(step)?;
        Ok(Vec::new())
    })?;
    Ok(StepUndoResult { edit, undone })
}

#[derive(Serialize)]
struct StepUndoResult {
    #[serde(flatten)]
    edit: EditResult,
    undone: bool,
}

/// Settings from the model's `set_project` tool (see `ProjectSettings` in the core).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProjectSettingsDto {
    length_bars: Option<u32>,
    loop_start_bar: Option<u32>,
    loop_end_bar: Option<u32>,
    tempo_bpm: Option<f64>,
    /// The key to put the project in, if it is to change to one.
    key: Option<KeyDto>,
    /// Whether to put the project in no key. Not together with `key`.
    clear_key: bool,
}

/// What the model's `set_project` tool gets back: a summary for the model,
/// what changed (for the chat card), the undo step it made, and the project.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SettingsResult {
    summary: String,
    changes: Vec<String>,
    step: u64,
    project: ProjectView,
}

impl ProjectSettingsDto {
    fn into_settings(self) -> Result<ProjectSettings, String> {
        let loop_bars = loop_bars_asked(self.loop_start_bar, self.loop_end_bar)?;
        let key = key_change_asked(self.key, self.clear_key)?;
        Ok(ProjectSettings {
            length_bars: self.length_bars,
            loop_bars,
            tempo_bpm: self.tempo_bpm,
            key,
        })
    }
}

fn loop_bars_asked(loop_start_bar: Option<u32>, loop_end_bar: Option<u32>) -> Result<Option<(u32, u32)>, String> {
    match (loop_start_bar, loop_end_bar) {
        (Some(first), Some(last)) => Ok(Some((first, last))),
        (None, None) => Ok(None),
        _ => Err("nothing was changed: give both loop_start_bar and loop_end_bar, or neither".to_string()),
    }
}

fn key_change_asked(key: Option<KeyDto>, clear_key: bool) -> Result<Option<KeyChange>, String> {
    match (key, clear_key) {
        (Some(_), true) => Err("nothing was changed: give a key or ask for none, not both".to_string()),
        (Some(KeyDto { root, scale }), false) => {
            Ok(Some(KeyChange::Set(Key::named(root, &scale).map_err(|e| format!("nothing was changed: {e}"))?)))
        }
        (None, true) => Ok(Some(KeyChange::Clear)),
        (None, false) => Ok(None),
    }
}

fn done_words(changes: &[String]) -> String {
    format!(
        "Done: {}. It took effect at once; the user sees it in the chat and can undo it.",
        changes.join("; ")
    )
}

const PROPOSAL_PAST_THE_NEW_END_DISCARDED: &str =
    " The change you had proposed was discarded, because it reached beyond the project's new end; tell the user.";

fn settings_summary(change: &SettingsChange, key: Option<KeyChange>) -> String {
    let mut summary = done_words(&change.changes);
    if let Some(KeyChange::Set(key)) = key {
        summary.push_str(&format!(" The project is in {}.", key.described()));
    }
    if change.proposal_discarded {
        summary.push_str(PROPOSAL_PAST_THE_NEW_END_DISCARDED);
    }
    summary
}

impl SettingsResult {
    fn of(summary: String, change: SettingsChange, session: &Session) -> Self {
        SettingsResult {
            summary,
            changes: change.changes,
            step: change.step,
            project: ProjectView::of(session),
        }
    }
}

/// Change the project's length, loop, tempo and key together, at once, as
/// one undo step. Errors are worded for the model.
#[tauri::command]
fn set_project(state: tauri::State<'_, AppState>, settings: ProjectSettingsDto) -> Result<SettingsResult, String> {
    let settings = settings.into_settings()?;
    let mut session = lock(&state.session, "session")?;
    let change = session.set_project(settings).map_err(|e| e.to_string())?;
    play_session(&state, &session)?;
    let summary = settings_summary(&change, settings.key);
    Ok(SettingsResult::of(summary, change, &session))
}

/// What a tool of the model's that answers with the project gets back: a
/// summary for the model and the project now (carrying the proposal, for
/// `write_notes`, `copy_bars` and `transform_notes`).
#[derive(Serialize)]
struct WriteResult {
    summary: String,
    project: ProjectView,
}

impl WriteResult {
    fn of(summary: String, session: &Session) -> Self {
        WriteResult {
            summary,
            project: ProjectView::of(session),
        }
    }
}

/// A transform from the model's `transform_notes` tool: the notes (given
/// outright, or as a track and bars) and what to do to each.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NotesTransformDto {
    notes: Option<Vec<NoteRefDto>>,
    track: Option<String>,
    start_bar: Option<u32>,
    end_bar: Option<u32>,
    transform: TransformDto,
}

/// See `Transform` in the core.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum TransformDto {
    Transpose { semitones: i32 },
    Quantise { step_ticks: u64 },
    SetVelocity { velocity: u8 },
    ScaleVelocity { percent: u32 },
    Move { ticks: i64 },
    SetLength { ticks: u64 },
    ScaleLength { percent: u32 },
    ChangeLength { ticks: i64 },
}

impl TransformDto {
    /// The transform, and what it does in a few words for the summary.
    fn into_transform(self) -> (Transform, String) {
        match self {
            TransformDto::Transpose { semitones } => (
                Transform::Transpose { semitones },
                format!(
                    "transposed {} by {} semitone(s)",
                    if semitones < 0 { "down" } else { "up" },
                    semitones.unsigned_abs()
                ),
            ),
            TransformDto::Quantise { step_ticks } => (
                Transform::Quantise { step_ticks },
                "moved to the nearest step".to_string(),
            ),
            TransformDto::SetVelocity { velocity } => (
                Transform::SetVelocity { velocity },
                format!("set to velocity {velocity}"),
            ),
            TransformDto::ScaleVelocity { percent } => (
                Transform::ScaleVelocity { percent },
                format!("played {percent}% as hard"),
            ),
            TransformDto::Move { ticks } => (
                Transform::Move { ticks },
                format!(
                    "moved {} tick(s) {} (960 ticks to a quarter note)",
                    ticks.unsigned_abs(),
                    if ticks < 0 { "earlier" } else { "later" }
                ),
            ),
            TransformDto::SetLength { ticks } => (Transform::SetLength { ticks }, format!("made {ticks} tick(s) long")),
            TransformDto::ScaleLength { percent } => (
                Transform::ScaleLength { percent },
                format!("made {percent}% as long"),
            ),
            TransformDto::ChangeLength { ticks } => (
                Transform::ChangeLength { ticks },
                format!(
                    "made {} tick(s) {} (960 ticks to a quarter note)",
                    ticks.unsigned_abs(),
                    if ticks < 0 { "shorter" } else { "longer" }
                ),
            ),
        }
    }
}

enum NotesToTransform {
    Given(Vec<NoteRef>),
    Bars { track: String, start_bar: u32, end_bar: u32 },
}

impl NotesToTransform {
    fn asked(
        notes: Option<Vec<NoteRefDto>>,
        track: Option<String>,
        start_bar: Option<u32>,
        end_bar: Option<u32>,
    ) -> Result<NotesToTransform, String> {
        match (notes, track, start_bar, end_bar) {
            (Some(given), None, None, None) => Ok(NotesToTransform::Given(refs(given))),
            (None, Some(track), Some(start_bar), Some(end_bar)) => Ok(NotesToTransform::Bars {
                track,
                start_bar,
                end_bar,
            }),
            _ => Err("nothing was proposed: give the notes, or a track with a first and a last bar, not both".to_string()),
        }
    }

    fn target(&self) -> TransformTarget<'_> {
        match self {
            NotesToTransform::Given(notes) => TransformTarget::Notes(notes),
            NotesToTransform::Bars {
                track,
                start_bar,
                end_bar,
            } => TransformTarget::Bars {
                track,
                start_bar: *start_bar,
                end_bar: *end_bar,
            },
        }
    }
}

fn notes_added(variation: &Variation) -> usize {
    variation.parts.iter().map(|part| part.added.len()).sum()
}

fn notes_removed(variation: &Variation) -> usize {
    variation.parts.iter().map(|part| part.removed.len()).sum()
}

const TRANSFORM_REPLACED_THE_OPEN_PROPOSAL: &str =
    " It took the place of the proposal that was open, whatever that held: write again anything of it that \
             is still wanted (write_notes calls made after this one join it).";

fn transform_summary(notes_proposed: usize, done: &str, replaced_a_proposal: bool) -> String {
    let mut summary = format!(
        "Proposed: {} note(s) {done}; every other note is untouched. The user sees the proposal in their editor, \
         can hear it, and decides whether to accept it. The music has not changed, so another \
         transform_notes call would start again from the music as it is and replace this proposal.",
        notes_proposed,
    );
    if replaced_a_proposal {
        summary.push_str(TRANSFORM_REPLACED_THE_OPEN_PROPOSAL);
    }
    summary
}

/// Propose a transform of notes that exist: transpose, quantise or velocity,
/// over the notes given or those of a track's bars. The project is not
/// changed, but the proposal is what plays until the user flips back to the
/// original. Errors are worded for the model.
#[tauri::command]
fn transform_notes(state: tauri::State<'_, AppState>, request: NotesTransformDto) -> Result<WriteResult, String> {
    let NotesTransformDto {
        notes,
        track,
        start_bar,
        end_bar,
        transform,
    } = request;
    let chosen = NotesToTransform::asked(notes, track, start_bar, end_bar)?;
    let (transform, done) = transform.into_transform();
    let mut session = lock(&state.session, "session")?;
    let replaced = session.proposal().is_some();
    let proposal = session.transform_notes(chosen.target(), transform).map_err(|e| e.to_string())?;
    let summary = transform_summary(notes_added(proposal.chosen()), &done, replaced);
    play_session(&state, &session)?;
    Ok(WriteResult::of(summary, &session))
}

/// A change to the tracks from the model's `change_track` tool (see `TrackChange` in the core).
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum TrackChangeDto {
    /// A new track playing the sound whose word is `sound`, called `name` or named for its sound.
    Add { name: Option<String>, sound: String },
    /// A copy of the track called `track`, called `name` or named after the original.
    Duplicate { track: String, name: Option<String> },
    /// The track called `track` is to be called `name`.
    Rename { track: String, name: String },
    /// The track called `track` goes, with its notes.
    Delete { track: String },
    /// The track called `track` plays the sound whose word is `sound`.
    SetSound { track: String, sound: String },
}

impl TrackChangeDto {
    fn as_asked(&self) -> TrackChange<'_> {
        match self {
            TrackChangeDto::Add { name, sound } => TrackChange::Add {
                name: name.as_deref(),
                sound,
            },
            TrackChangeDto::Duplicate { track, name } => TrackChange::Duplicate {
                track,
                name: name.as_deref(),
            },
            TrackChangeDto::Rename { track, name } => TrackChange::Rename { track, name },
            TrackChangeDto::Delete { track } => TrackChange::Delete { track },
            TrackChangeDto::SetSound { track, sound } => TrackChange::SetSound { track, sound },
        }
    }

    fn adds_a_track(&self) -> bool {
        matches!(self, TrackChangeDto::Add { .. })
    }
}

const NEW_TRACK_HAS_NO_NOTES: &str =
    " It has no notes yet: propose some with write_notes, naming the track as it is named here.";
const PROPOSAL_DISCARDED_BY_A_TRACK_CHANGE: &str =
    " The change you had proposed was discarded, as it is by any change to the tracks; propose it again if it \
             is still wanted, and tell the user.";

fn track_change_summary(made: &SettingsChange, added_a_track: bool) -> String {
    let mut summary = done_words(&made.changes);
    if added_a_track {
        summary.push_str(NEW_TRACK_HAS_NO_NOTES);
    }
    if made.proposal_discarded {
        summary.push_str(PROPOSAL_DISCARDED_BY_A_TRACK_CHANGE);
    }
    summary
}

/// Add, rename or delete a track, or change what one plays, at once, as
/// one undo step. Answers as `set_project` does; errors are worded for the model.
#[tauri::command]
fn change_track(state: tauri::State<'_, AppState>, change: TrackChangeDto) -> Result<SettingsResult, String> {
    let mut session = lock(&state.session, "session")?;
    let made = session.change_track(change.as_asked()).map_err(|e| e.to_string())?;
    play_session(&state, &session)?;
    let summary = track_change_summary(&made, change.adds_a_track());
    Ok(SettingsResult::of(summary, made, &session))
}

/// A change to a track's mix from the model's `mix_track` tool (see `MixChange` in the core).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MixChangeDto {
    track: String,
    muted: Option<bool>,
    soloed: Option<bool>,
    /// The fader's position as a percentage: 100 is its top.
    volume_percent: Option<u8>,
}

impl MixChangeDto {
    fn as_change(&self) -> MixChange<'_> {
        MixChange {
            track: &self.track,
            muted: self.muted,
            soloed: self.soloed,
            volume_percent: self.volume_percent,
        }
    }
}

fn mix_summary(done: &[String]) -> String {
    format!(
        "Done: {}. It took effect at once and the user sees it in the track list. It is saved with the project but is \
         not an undo step: to take it back, set it back.",
        done.join("; ")
    )
}

/// Set a track's mute, solo and volume for the model: at once, saved with
/// the project, and not an undo step. Errors are worded for the model.
#[tauri::command]
fn mix_track(state: tauri::State<'_, AppState>, change: MixChangeDto) -> Result<WriteResult, String> {
    let mut session = lock(&state.session, "session")?;
    let done = session.mix_track(change.as_change()).map_err(|e| e.to_string())?;
    // The engine plays each track at its level.
    play_session(&state, &session)?;
    Ok(WriteResult::of(mix_summary(&done), &session))
}

/// A copy of bars from the model's `copy_bars` tool (see `BarsCopy` in the core).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BarsCopyDto {
    /// The track to copy on, or none for every track.
    track: Option<String>,
    from_start_bar: u32,
    from_end_bar: u32,
    to_start_bar: u32,
    times: u32,
    /// A label, when the copy belongs to one of several alternatives.
    variation: Option<String>,
    /// The proposal the copy should join, if it is still open.
    into: Option<u32>,
}

impl BarsCopyDto {
    fn as_copy(&self) -> BarsCopy<'_> {
        BarsCopy {
            track: self.track.as_deref(),
            from_start_bar: self.from_start_bar,
            from_end_bar: self.from_end_bar,
            to_start_bar: self.to_start_bar,
            times: self.times,
            variation: self.variation.as_deref(),
            into: self.into,
        }
    }
}

fn copy_summary(copied: &BarsCopied) -> String {
    let filled: Vec<String> = copied.filled.iter().map(|(track, notes)| format!("\"{track}\" ({notes} note(s))")).collect();
    let cleared: Vec<String> = copied.cleared.iter().map(|track| format!("\"{track}\"")).collect();
    let mut summary = format!("Proposed: copied to {}", copied.to);
    if !filled.is_empty() {
        summary.push_str(&format!(" on {}", filled.join(", ")));
    }
    if !cleared.is_empty() {
        summary.push_str(&format!(
            "; nothing to copy on {}, so those bars are cleared there",
            cleared.join(", ")
        ));
    }
    summary.push_str(&format!(
        ". {} note(s) that start in those bars give way. Tracks with no notes in either place are left out. It is in \
         the proposal with your other calls; the user hears the whole and decides whether to accept it. The music has \
         not changed. To vary a copy, write_notes the bars that should differ: it rewrites those bars and keeps the rest.",
        copied.replaced
    ));
    summary
}

/// Propose putting the notes of bars `from_start_bar..=from_end_bar` again
/// from `to_start_bar` on, `times` times in a row, on one track or on all.
/// The project is not changed. Errors are worded for the model.
#[tauri::command]
fn copy_bars(state: tauri::State<'_, AppState>, copy: BarsCopyDto) -> Result<WriteResult, String> {
    let mut session = lock(&state.session, "session")?;
    let copied = session.copy_bars(copy.as_copy()).map_err(|e| e.to_string())?;
    let summary = copy_summary(&copied);
    play_session(&state, &session)?;
    Ok(WriteResult::of(summary, &session))
}

/// A write from the model's `write_notes` tool (see `NotesWrite` in the core).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NotesWriteDto {
    track: String,
    start_bar: u32,
    end_bar: u32,
    notes: String,
    /// A label, when this is one of several alternatives.
    variation: Option<String>,
    /// The proposal the write should join, if it is still open.
    into: Option<u32>,
}

impl NotesWriteDto {
    fn as_write(&self) -> NotesWrite<'_> {
        NotesWrite {
            track: &self.track,
            start_bar: self.start_bar,
            end_bar: self.end_bar,
            notes: &self.notes,
            variation: self.variation.as_deref(),
            into: self.into,
        }
    }

    fn variation_label(&self) -> &str {
        self.variation.as_deref().map(str::trim).unwrap_or("")
    }
}

fn variation_written<'a>(proposal: &'a Proposal, label: &str) -> &'a Variation {
    proposal
        .variations
        .iter()
        .find(|v| v.label == label)
        .unwrap_or(proposal.chosen())
}

fn what_the_user_has(written: &Variation, variations: usize) -> String {
    if written.label.is_empty() {
        "The user sees the proposal in their editor, can hear it, and decides whether to accept it.".to_string()
    } else {
        format!(
            "It is variation \"{}\" of {variations} in the proposal so far; the user switches between the variations, \
             hears each, and decides whether to accept one.",
            written.label
        )
    }
}

fn track_name(tracks: &[Track], id: TrackId) -> &str {
    tracks.iter().find(|t| t.id == id).map_or("", |t| t.name.as_str())
}

fn with_other_tracks(written: &Variation, tracks: &[Track]) -> String {
    match written.parts.len() {
        1 => String::new(),
        _ => {
            let names: Vec<String> = written.parts.iter().map(|part| format!("\"{}\"", track_name(tracks, part.track))).collect();
            format!(" It is one with what is already proposed for other tracks: together they change {}.", names.join(", "))
        }
    }
}

fn write_summary(proposal: Option<&Proposal>, tracks: &[Track], write: &NotesWriteDto) -> Result<String, String> {
    let proposal = proposal.ok_or("the write left no proposal open")?;
    let written = variation_written(proposal, write.variation_label());
    let what_the_user_has = what_the_user_has(written, proposal.variations.len());
    let part = written
        .parts
        .iter()
        .find(|part| track_name(tracks, part.track) == write.track)
        .ok_or("the write left no part for its track")?;
    let with_others = with_other_tracks(written, tracks);
    Ok(format!(
        "Proposed on the track \"{}\": {} note(s) in place of the {} that start there now.{with_others} \
         {what_the_user_has} The music has not changed.",
        write.track,
        part.added.len(),
        part.removed.len()
    ))
}

/// Propose replacing the notes on `write.track` that start in bars
/// `start_bar..=end_bar` with `notes` (text, one note per line). The project
/// is not changed, but the proposal is what plays until the user flips back
/// to the original. Errors are worded for the model.
#[tauri::command]
fn write_notes(state: tauri::State<'_, AppState>, write: NotesWriteDto) -> Result<WriteResult, String> {
    let mut session = lock(&state.session, "session")?;
    session.write_notes(write.as_write()).map_err(|e| e.to_string())?;
    let summary = write_summary(session.proposal(), session.project().tracks(), &write)?;
    play_session(&state, &session)?;
    Ok(WriteResult::of(summary, &session))
}

/// The project after an accept, the notes it added, whether anything was
/// accepted, and which variation if the proposal offered a choice.
#[derive(Serialize)]
struct AcceptResult {
    #[serde(flatten)]
    edit: EditResult,
    accepted: bool,
    variation: Option<String>,
}

fn variation_to_be_accepted(proposal: Option<&Proposal>, id: u32) -> Option<String> {
    proposal
        .filter(|p| p.id == id && p.variations.len() > 1)
        .map(|p| p.chosen().label.clone())
}

/// Apply the open proposal as one undo step, if it is still the one with
/// this `id`. Otherwise (it was rejected, or replaced by a newer one)
/// nothing changes and `accepted` is false.
#[tauri::command]
fn accept_proposal(state: tauri::State<'_, AppState>, id: u32) -> Result<AcceptResult, String> {
    let mut accepted = false;
    let mut variation = None;
    let edit = change(&state, |session| {
        let chosen = variation_to_be_accepted(session.proposal(), id);
        let added = session.accept(id)?;
        accepted = added.is_some();
        variation = chosen.filter(|_| accepted);
        Ok(added.unwrap_or_default())
    })?;
    Ok(AcceptResult {
        edit,
        accepted,
        variation,
    })
}

/// Drop the open proposal, if any. The project is untouched.
#[tauri::command]
fn reject_proposal(state: tauri::State<'_, AppState>) -> Result<ProjectView, String> {
    let mut session = lock(&state.session, "session")?;
    session.reject();
    play_session(&state, &session)?;
    Ok(ProjectView::of(&session))
}

/// Choose which variation of proposal `id` is shown, heard and applied on
/// accept (counted from 0). The project and the undo history are untouched;
/// if that proposal is no longer open, or has no such variation, nothing
/// changes.
#[tauri::command]
fn select_variation(state: tauri::State<'_, AppState>, id: u32, index: usize) -> Result<ProjectView, String> {
    let mut session = lock(&state.session, "session")?;
    session.select_variation(id, index);
    play_session(&state, &session)?;
    Ok(ProjectView::of(&session))
}

/// Choose which side of the open proposal plays: the original (A) or the
/// proposal (B). The project and the undo history are untouched; with no
/// proposal open nothing changes.
#[tauri::command]
fn set_hearing(state: tauri::State<'_, AppState>, hearing: HearingDto) -> Result<ProjectView, String> {
    let mut session = lock(&state.session, "session")?;
    session.hear(hearing.into());
    play_session(&state, &session)?;
    Ok(ProjectView::of(&session))
}

/// The notes that start in bars `start_bar..=end_bar` as text: what the
/// model's `read_region` tool returns. A bad range comes back as an error the
/// model can read.
#[tauri::command]
fn read_region(state: tauri::State<'_, AppState>, start_bar: u32, end_bar: u32) -> Result<String, String> {
    lock(&state.session, "session")?
        .project()
        .read_region(start_bar, end_bar)
        .map_err(|e| e.to_string())
}

/// The project facts, the selected notes, the tracks (with the one `showing` in the editor named, if the app
/// says which) and any open proposal as text, sent along with each chat question.
#[tauri::command]
fn chat_context(state: tauri::State<'_, AppState>, selection: Vec<NoteRefDto>, showing: Option<u32>) -> Result<String, String> {
    Ok(lock(&state.session, "session")?.chat_context(&refs(selection), showing.map(TrackId)))
}

/// Where the Anthropic API key lives in the macOS Keychain.
const KEYCHAIN_SERVICE: &str = "com.saw.app";
const KEYCHAIN_ACCOUNT: &str = "anthropic-api-key";
/// `errSecItemNotFound`: the Keychain has no such item.
const KEYCHAIN_ERR_SEC_ITEM_NOT_FOUND: i32 = -25300;

/// The stored API key, or `None` if none has been saved yet.
#[tauri::command]
fn get_api_key() -> Result<Option<String>, String> {
    api_key_read(get_generic_password(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT))
}

fn api_key_read(read: Result<Vec<u8>, security_framework::base::Error>) -> Result<Option<String>, String> {
    match read {
        Ok(bytes) => String::from_utf8(bytes)
            .map(Some)
            .map_err(|_| "the stored API key is not text".to_string()),
        Err(e) if e.code() == KEYCHAIN_ERR_SEC_ITEM_NOT_FOUND => Ok(None),
        Err(e) => Err(format!("could not read the API key from the Keychain: {e}")),
    }
}

/// Save the API key in the Keychain, replacing any earlier one.
#[tauri::command]
fn set_api_key(key: String) -> Result<(), String> {
    let key = api_key_to_save(&key)?;
    set_generic_password(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT, key.as_bytes())
        .map_err(|e| format!("could not save the API key to the Keychain: {e}"))
}

fn api_key_to_save(key: &str) -> Result<&str, String> {
    let key = key.trim();
    if key.is_empty() {
        return Err("the API key is empty".to_string());
    }
    Ok(key)
}

/// Push the playhead (in ticks) to the UI whenever it moves.
fn spawn_playhead_emitter(app: AppHandle, engine: Arc<Mutex<EngineHandle>>) {
    thread::spawn(move || {
        let mut seen = PlayheadSeen::default();
        loop {
            thread::sleep(PLAYHEAD_INTERVAL);
            // The engine's own count of ticks: its frames may still be in an older tempo than the session's.
            let Ok(tick) = engine.lock().map(|e| e.playhead_tick()) else {
                return;
            };
            if seen.moved_to(tick) {
                let _ = app.emit(PLAYHEAD_EVENT, tick);
            }
        }
    });
}

const PLAYHEAD_EVENT: &str = "playhead";

#[derive(Default)]
struct PlayheadSeen {
    last: Option<u64>,
}

impl PlayheadSeen {
    fn moved_to(&mut self, tick: u64) -> bool {
        if self.last == Some(tick) {
            return false;
        }
        self.last = Some(tick);
        true
    }
}

fn output_words(info: &OutputInfo) -> String {
    format!(
        "audio output: {} @ {} Hz, {} ch, buffer {}",
        info.device_name, info.sample_rate, info.channels, info.buffer_size
    )
}

fn launch_project() -> Project {
    Project::empty(TimeSignature::new(4, 4))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let (mut handle, info) = start_default_output().expect("failed to start audio output");
    eprintln!("{}", output_words(&info));

    // An empty project in common time; `reopen_last_project` replaces it if there is one to reopen.
    let project = launch_project();
    handle.load(Sequence::from_project(&project, info.sample_rate));

    let state = AppState {
        engine: Arc::new(Mutex::new(handle)),
        session: Arc::new(Mutex::new(Session::new(project))),
        folder: Mutex::new(None),
        launch_notice: Mutex::new(None),
        sample_rate: info.sample_rate,
    };
    let engine = Arc::clone(&state.engine);

    tauri::Builder::default()
        // File panels, opened from Rust only: the web side is granted none of the plugin's commands.
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .menu(app_menu)
        .on_menu_event(on_menu_event)
        .on_window_event(quit::on_window_event)
        .setup(move |app| {
            reopen_last_project(app.handle(), &app.state::<AppState>());
            spawn_playhead_emitter(app.handle().clone(), engine);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            toggle_playback,
            seek,
            get_project,
            new_project,
            new_from_demo,
            project_name,
            save_project,
            open_saved_project,
            load_chat,
            save_chat,
            launch_notice,
            set_window_title,
            quit::quit,
            scales,
            set_track_setting,
            set_others_shown,
            add_track,
            duplicate_track,
            audition_pad,
            apply_command,
            apply_commands,
            undo,
            redo,
            undo_step,
            set_project,
            read_region,
            chat_context,
            change_track,
            write_notes,
            copy_bars,
            mix_track,
            transform_notes,
            accept_proposal,
            reject_proposal,
            set_hearing,
            select_variation,
            get_api_key,
            set_api_key
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;
    use saw_core::{Note, Part};

    /// A transform as the page sends it, read as the core's.
    fn transform(json: &str) -> Transform {
        serde_json::from_str::<TransformDto>(json).expect("the page's words for a transform").into_transform().0
    }

    #[test]
    fn the_pages_words_for_each_transform_are_the_ones_read_here() {
        assert_eq!(transform(r#"{"type":"transpose","semitones":-12}"#), Transform::Transpose { semitones: -12 });
        assert_eq!(transform(r#"{"type":"quantise","stepTicks":240}"#), Transform::Quantise { step_ticks: 240 });
        assert_eq!(transform(r#"{"type":"setVelocity","velocity":90}"#), Transform::SetVelocity { velocity: 90 });
        assert_eq!(transform(r#"{"type":"scaleVelocity","percent":80}"#), Transform::ScaleVelocity { percent: 80 });
        assert_eq!(transform(r#"{"type":"move","ticks":-480}"#), Transform::Move { ticks: -480 });
        assert_eq!(transform(r#"{"type":"setLength","ticks":960}"#), Transform::SetLength { ticks: 960 });
        assert_eq!(transform(r#"{"type":"scaleLength","percent":50}"#), Transform::ScaleLength { percent: 50 });
        assert_eq!(transform(r#"{"type":"changeLength","ticks":240}"#), Transform::ChangeLength { ticks: 240 });
    }

    #[test]
    fn the_pages_words_for_a_change_to_the_tracks_a_copy_and_a_mix_are_the_ones_read_here() {
        let set_sound: TrackChangeDto = serde_json::from_str(r#"{"type":"setSound","track":"Synth","sound":"bass"}"#).unwrap();
        assert!(matches!(set_sound, TrackChangeDto::SetSound { .. }));
        let duplicate: TrackChangeDto = serde_json::from_str(r#"{"type":"duplicate","track":"Bass","name":null}"#).unwrap();
        assert!(matches!(duplicate, TrackChangeDto::Duplicate { name: None, .. }));
        let copy: BarsCopyDto = serde_json::from_str(
            r#"{"track":null,"fromStartBar":1,"fromEndBar":4,"toStartBar":5,"times":3,"variation":null,"into":2}"#,
        )
        .unwrap();
        assert_eq!((copy.from_start_bar, copy.from_end_bar, copy.to_start_bar, copy.times, copy.into), (1, 4, 5, 3, Some(2)));
        let mix: MixChangeDto = serde_json::from_str(r#"{"track":"Bass","muted":true,"soloed":null,"volumePercent":60}"#).unwrap();
        assert_eq!((mix.muted, mix.soloed, mix.volume_percent), (Some(true), None, Some(60)));
    }

    fn edit(json: &str) -> Result<Command, String> {
        Command::try_from(serde_json::from_str::<CommandDto>(json).expect("the page's words for an edit"))
    }

    fn note(clip: u32, note: u32) -> NoteRef {
        NoteRef {
            clip: ClipId(clip),
            note: NoteId(note),
        }
    }

    #[test]
    fn the_pages_words_for_each_edit_are_the_ones_read_here() {
        assert_eq!(
            edit(r#"{"type":"addNote","trackId":2,"pitch":60,"startTick":480,"durationTicks":240,"velocity":100}"#),
            Ok(Command::AddNote {
                track: TrackId(2),
                pitch: 60,
                start_tick: 480,
                duration_ticks: 240,
                velocity: 100,
            })
        );
        assert_eq!(
            edit(r#"{"type":"moveNotes","notes":[{"clipId":1,"noteId":2},{"clipId":3,"noteId":4}],"deltaTicks":-120,"deltaPitch":-7}"#),
            Ok(Command::MoveNotes {
                notes: vec![note(1, 2), note(3, 4)],
                delta_ticks: -120,
                delta_pitch: -7,
            })
        );
        assert_eq!(
            edit(r#"{"type":"resizeNotes","notes":[{"clipId":1,"noteId":2}],"deltaTicks":-60}"#),
            Ok(Command::ResizeNotes {
                notes: vec![note(1, 2)],
                delta_ticks: -60,
            })
        );
        assert_eq!(
            edit(r#"{"type":"deleteNotes","notes":[{"clipId":5,"noteId":6}]}"#),
            Ok(Command::DeleteNotes { notes: vec![note(5, 6)] })
        );
        assert_eq!(
            edit(r#"{"type":"quantiseNotes","notes":[{"clipId":1,"noteId":2}],"stepTicks":240}"#),
            Ok(Command::QuantiseNotes {
                notes: vec![note(1, 2)],
                step_ticks: 240,
            })
        );
        assert_eq!(edit(r#"{"type":"setLength","bars":16}"#), Ok(Command::SetLength { bars: 16 }));
        assert_eq!(
            edit(r#"{"type":"setLoop","startTick":960,"endTick":7680}"#),
            Ok(Command::SetLoop {
                start_tick: 960,
                end_tick: 7680,
            })
        );
        assert_eq!(edit(r#"{"type":"setTempo","bpm":92.5}"#), Ok(Command::SetTempo { bpm: 92.5 }));
        assert_eq!(
            edit(r#"{"type":"renameTrack","trackId":3,"name":"Lead"}"#),
            Ok(Command::RenameTrack {
                track: TrackId(3),
                name: "Lead".to_string(),
            })
        );
        assert_eq!(edit(r#"{"type":"removeTrack","trackId":4}"#), Ok(Command::RemoveTrack { track: TrackId(4) }));
        assert_eq!(edit(r#"{"type":"setKey","key":null}"#), Ok(Command::SetKey { key: None }));
    }

    #[test]
    fn each_note_of_a_velocity_edit_comes_with_the_velocity_it_is_to_have() {
        assert_eq!(
            edit(r#"{"type":"setVelocities","notes":[{"clipId":1,"noteId":2,"velocity":90},{"clipId":1,"noteId":3,"velocity":30}]}"#),
            Ok(Command::SetVelocities {
                notes: vec![(note(1, 2), 90), (note(1, 3), 30)],
            })
        );
    }

    #[test]
    fn a_track_is_given_the_sound_whose_word_the_page_sends() {
        assert_eq!(
            edit(r#"{"type":"setTrackSound","trackId":1,"sound":"bass"}"#),
            Ok(Command::SetTrackSound {
                track: TrackId(1),
                sound: Sound::Bass,
            })
        );
        assert_eq!(
            edit(r#"{"type":"setTrackSound","trackId":2,"sound":"drums"}"#),
            Ok(Command::SetTrackSound {
                track: TrackId(2),
                sound: Sound::DrumKit,
            })
        );
    }

    #[test]
    fn an_edit_to_a_sound_there_is_no_word_for_is_refused_naming_the_word() {
        assert_eq!(
            edit(r#"{"type":"setTrackSound","trackId":1,"sound":"piano"}"#),
            Err("there is no sound called \"piano\"".to_string())
        );
    }

    #[test]
    fn a_key_from_the_page_is_a_root_from_0_for_c_to_11_for_b_and_a_scales_id() {
        assert_eq!(
            edit(r#"{"type":"setKey","key":{"root":0,"scale":"major"}}"#),
            Ok(Command::SetKey {
                key: Some(Key::named(0, "major").unwrap()),
            })
        );
        assert_eq!(
            edit(r#"{"type":"setKey","key":{"root":11,"scale":"minor-pentatonic"}}"#),
            Ok(Command::SetKey {
                key: Some(Key::named(11, "minor-pentatonic").unwrap()),
            })
        );
    }

    #[test]
    fn an_edit_to_a_key_that_does_not_exist_is_refused_in_the_cores_words() {
        assert_eq!(
            edit(r#"{"type":"setKey","key":{"root":0,"scale":"nope"}}"#),
            Err(Key::named(0, "nope").unwrap_err().to_string())
        );
        assert_eq!(
            edit(r#"{"type":"setKey","key":{"root":12,"scale":"major"}}"#),
            Err(Key::named(12, "major").unwrap_err().to_string())
        );
        assert_eq!(
            edit(r#"{"type":"setKey","key":{"root":12,"scale":"major"}}"#),
            Err("there is no note number 12: a key's root is 0 (C) to 11 (B)".to_string())
        );
    }

    #[test]
    fn a_note_reference_is_read_and_written_in_the_pages_words() {
        let read: NoteRefDto = serde_json::from_str(r#"{"clipId":7,"noteId":9}"#).unwrap();
        assert_eq!(NoteRef::from(read), note(7, 9));
        assert_eq!(serde_json::to_string(&NoteRefDto::from(note(7, 9))).unwrap(), r#"{"clipId":7,"noteId":9}"#);
    }

    fn track_setting(json: &str) -> TrackSetting {
        serde_json::from_str::<TrackSettingDto>(json).expect("the page's words for a track setting").into()
    }

    #[test]
    fn the_pages_words_for_each_track_setting_are_the_ones_read_here() {
        assert_eq!(track_setting(r#"{"type":"muted","on":true}"#), TrackSetting::Muted(true));
        assert_eq!(track_setting(r#"{"type":"soloed","on":false}"#), TrackSetting::Soloed(false));
        assert_eq!(track_setting(r#"{"type":"volume","volume":0.5}"#), TrackSetting::Volume(0.5));
        assert_eq!(track_setting(r#"{"type":"shownOnOthers","on":true}"#), TrackSetting::ShownOnOthers(true));
        assert_eq!(track_setting(r#"{"type":"showsOthers","on":false}"#), TrackSetting::ShowsOthers(false));
    }

    fn keys_of(value: &serde_json::Value) -> Vec<&str> {
        value.as_object().expect("an object").keys().map(String::as_str).collect()
    }

    fn page_json(value: impl Serialize) -> serde_json::Value {
        serde_json::to_value(value).expect("the page's words")
    }

    fn demo_session() -> Session {
        Session::new(Project::demo())
    }

    const DEMO_BAR_1_REWRITE: &str = "1.1.000 C4 1/4 v100\n1.2.000 E4 1/4 v90";

    #[test]
    fn the_pages_words_for_a_project_are_the_ones_written_here() {
        let project = page_json(ProjectView::of(&demo_session()));
        assert_eq!(
            keys_of(&project),
            [
                "doneSteps", "key", "lengthBars", "lengthTicks", "loopRange", "notes", "othersShown", "pads", "proposal",
                "redoStep", "restVolume", "sounds", "tempoBpm", "ticksPerBar", "ticksPerBeat", "timeSignature", "trackId",
                "tracks", "unsaved",
            ]
        );
        assert_eq!(keys_of(&project["timeSignature"]), ["denominator", "numerator"]);
        assert_eq!(keys_of(&project["loopRange"]), ["endTick", "startTick"]);
        assert_eq!(
            keys_of(&project["tracks"][0]),
            ["id", "muted", "name", "shownOnOthers", "showsOthers", "soloed", "sound", "volume"]
        );
        assert_eq!(keys_of(&project["sounds"][0]), ["highPitch", "id", "kit", "lowPitch", "name"]);
        assert_eq!(keys_of(&project["pads"][0]), ["name", "pitch"]);
        assert_eq!(
            keys_of(&project["notes"][0]),
            ["clipId", "durationTicks", "noteId", "pitch", "startTick", "trackId", "velocity"]
        );
        assert!(project["key"].is_null() && project["proposal"].is_null() && project["redoStep"].is_null());
    }

    #[test]
    fn the_pages_words_for_a_key_are_its_root_its_scales_id_and_its_notes() {
        let key = page_json(KeyView::from(Key::named(9, "minor").unwrap()));
        assert_eq!(key, serde_json::json!({ "root": 9, "scale": "minor", "pitchClasses": [0, 2, 4, 5, 7, 9, 11] }));
        assert_eq!(page_json(scales())[0], serde_json::json!({ "id": SCALES[0].id, "name": SCALES[0].name }));
    }

    #[test]
    fn the_pages_words_for_a_proposal_are_the_ones_written_here() {
        let mut session = demo_session();
        session.write_notes(NotesWrite::new("Synth", 1, 1, DEMO_BAR_1_REWRITE)).unwrap();
        let project = page_json(ProjectView::of(&session));
        let proposal = &project["proposal"];
        assert_eq!(keys_of(proposal), ["hearing", "id", "parts", "selected", "variations"]);
        assert_eq!(proposal["hearing"], "proposal");
        assert_eq!(keys_of(&proposal["variations"][0]), ["added", "label", "removed"]);
        assert_eq!(keys_of(&proposal["parts"][0]), ["added", "range", "removed", "trackId"]);
        assert_eq!(keys_of(&proposal["parts"][0]["added"][0]), ["durationTicks", "pitch", "startTick", "velocity"]);
        assert_eq!(keys_of(&proposal["parts"][0]["removed"][0]), ["clipId", "noteId"]);
        assert_eq!(serde_json::from_str::<HearingDto>(r#""original""#).map(Hearing::from).ok(), Some(Hearing::Original));
    }

    fn edit_result() -> EditResult {
        EditResult {
            project: ProjectView::of(&demo_session()),
            notes: vec![NoteRefDto::from(note(1, 2))],
        }
    }

    #[test]
    fn the_pages_words_for_each_answer_are_the_ones_written_here() {
        assert_eq!(keys_of(&page_json(edit_result())), ["notes", "project"]);
        assert_eq!(
            keys_of(&page_json(StepUndoResult {
                edit: edit_result(),
                undone: true,
            })),
            ["notes", "project", "undone"]
        );
        assert_eq!(
            keys_of(&page_json(AcceptResult {
                edit: edit_result(),
                accepted: true,
                variation: None,
            })),
            ["accepted", "notes", "project", "variation"]
        );
        let project = || ProjectView::of(&demo_session());
        assert_eq!(
            keys_of(&page_json(SettingsResult {
                summary: String::new(),
                changes: Vec::new(),
                step: 1,
                project: project(),
            })),
            ["changes", "project", "step", "summary"]
        );
        assert_eq!(
            keys_of(&page_json(WriteResult {
                summary: String::new(),
                project: project(),
            })),
            ["project", "summary"]
        );
        assert_eq!(
            keys_of(&page_json(NamedProject {
                project: project(),
                name: String::new(),
            })),
            ["name", "project"]
        );
    }

    #[test]
    fn the_file_menus_items_are_the_ones_the_page_listens_for() {
        assert_eq!(FILE_MENU_CHOSEN, "file-menu");
        assert_eq!(FILE_MENU_ITEMS.map(|(id, _, _)| id), ["new", "open", "save", "saveAs"]);
        assert_eq!(quit::MENU_ID, "quit");
    }

    fn settings(json: &str) -> Result<ProjectSettings, String> {
        serde_json::from_str::<ProjectSettingsDto>(json).expect("the model's words for settings").into_settings()
    }

    const NO_SETTINGS: &str = r#""lengthBars":null,"loopStartBar":null,"loopEndBar":null,"tempoBpm":null"#;

    #[test]
    fn settings_from_the_model_become_the_cores() {
        assert_eq!(
            settings(r#"{"lengthBars":8,"loopStartBar":1,"loopEndBar":4,"tempoBpm":90.0,"key":{"root":9,"scale":"minor"},"clearKey":false}"#),
            Ok(ProjectSettings {
                length_bars: Some(8),
                loop_bars: Some((1, 4)),
                tempo_bpm: Some(90.0),
                key: Some(KeyChange::Set(Key::named(9, "minor").unwrap())),
            })
        );
        assert_eq!(
            settings(&format!(r#"{{{NO_SETTINGS},"key":null,"clearKey":true}}"#)),
            Ok(ProjectSettings {
                key: Some(KeyChange::Clear),
                ..ProjectSettings::default()
            })
        );
        assert_eq!(settings(&format!(r#"{{{NO_SETTINGS},"key":null,"clearKey":false}}"#)), Ok(ProjectSettings::default()));
    }

    #[test]
    fn a_loop_needs_both_its_bars_or_neither() {
        assert_eq!(
            settings(r#"{"lengthBars":null,"loopStartBar":2,"loopEndBar":null,"tempoBpm":null,"key":null,"clearKey":false}"#),
            Err("nothing was changed: give both loop_start_bar and loop_end_bar, or neither".to_string())
        );
        assert_eq!(
            settings(r#"{"lengthBars":null,"loopStartBar":null,"loopEndBar":3,"tempoBpm":null,"key":null,"clearKey":true}"#),
            Err("nothing was changed: give both loop_start_bar and loop_end_bar, or neither".to_string()),
            "the loop is checked before the key"
        );
    }

    #[test]
    fn a_key_and_no_key_together_are_refused() {
        assert_eq!(
            settings(&format!(r#"{{{NO_SETTINGS},"key":{{"root":0,"scale":"major"}},"clearKey":true}}"#)),
            Err("nothing was changed: give a key or ask for none, not both".to_string())
        );
    }

    #[test]
    fn a_key_that_does_not_exist_is_refused_in_the_cores_words_saying_nothing_changed() {
        assert_eq!(
            settings(&format!(r#"{{{NO_SETTINGS},"key":{{"root":0,"scale":"nope"}},"clearKey":false}}"#)),
            Err(format!("nothing was changed: {}", Key::named(0, "nope").unwrap_err()))
        );
    }

    fn settings_change(changes: &[&str], proposal_discarded: bool) -> SettingsChange {
        SettingsChange {
            step: 7,
            changes: changes.iter().map(|c| c.to_string()).collect(),
            proposal_discarded,
        }
    }

    #[test]
    fn a_settings_summary_lists_the_changes_and_says_they_can_be_undone() {
        assert_eq!(
            settings_summary(&settings_change(&["Length 4 → 8 bars", "Tempo 120 → 90 bpm"], false), None),
            "Done: Length 4 → 8 bars; Tempo 120 → 90 bpm. It took effect at once; the user sees it in the chat and can undo it."
        );
        assert_eq!(
            settings_summary(&settings_change(&["No key"], false), Some(KeyChange::Clear)),
            "Done: No key. It took effect at once; the user sees it in the chat and can undo it."
        );
    }

    #[test]
    fn a_key_just_set_is_spelt_out_so_the_notes_written_next_are_written_from_it_not_from_memory() {
        let a_minor = Key::named(9, "minor").unwrap();
        assert_eq!(
            settings_summary(&settings_change(&["Key A minor"], false), Some(KeyChange::Set(a_minor))),
            "Done: Key A minor. It took effect at once; the user sees it in the chat and can undo it. \
             The project is in A minor (C D E F G A B)."
        );
    }

    #[test]
    fn a_settings_summary_tells_the_model_its_proposal_past_the_new_end_was_discarded() {
        assert_eq!(
            settings_summary(&settings_change(&["Length 8 → 4 bars"], true), None),
            "Done: Length 8 → 4 bars. It took effect at once; the user sees it in the chat and can undo it. \
             The change you had proposed was discarded, because it reached beyond the project's new end; tell the user."
        );
    }

    #[test]
    fn a_settings_answer_carries_the_changes_and_the_step() {
        let answer = SettingsResult::of("summary".to_string(), settings_change(&["Tempo 120 → 90 bpm"], false), &demo_session());
        assert_eq!((answer.summary.as_str(), answer.changes, answer.step), ("summary", vec!["Tempo 120 → 90 bpm".to_string()], 7));
    }

    fn track_change(json: &str) -> TrackChangeDto {
        serde_json::from_str(json).expect("the model's words for a change to the tracks")
    }

    #[test]
    fn a_change_to_the_tracks_from_the_model_becomes_the_cores() {
        let add = track_change(r#"{"type":"add","name":null,"sound":"bass"}"#);
        assert_eq!(add.as_asked(), TrackChange::Add { name: None, sound: "bass" });
        assert!(add.adds_a_track());
        let duplicate = track_change(r#"{"type":"duplicate","track":"Bass","name":"Bass 2"}"#);
        assert_eq!(duplicate.as_asked(), TrackChange::Duplicate { track: "Bass", name: Some("Bass 2") });
        let rename = track_change(r#"{"type":"rename","track":"Synth","name":"Lead"}"#);
        assert_eq!(rename.as_asked(), TrackChange::Rename { track: "Synth", name: "Lead" });
        let delete = track_change(r#"{"type":"delete","track":"Synth"}"#);
        assert_eq!(delete.as_asked(), TrackChange::Delete { track: "Synth" });
        let set_sound = track_change(r#"{"type":"setSound","track":"Synth","sound":"drums"}"#);
        assert_eq!(set_sound.as_asked(), TrackChange::SetSound { track: "Synth", sound: "drums" });
        assert!(![duplicate, rename, delete, set_sound].iter().any(TrackChangeDto::adds_a_track));
    }

    #[test]
    fn a_track_change_summary_says_a_new_track_has_no_notes_yet() {
        assert_eq!(
            track_change_summary(&settings_change(&["Added the track \"Bass\""], false), true),
            "Done: Added the track \"Bass\". It took effect at once; the user sees it in the chat and can undo it. \
             It has no notes yet: propose some with write_notes, naming the track as it is named here."
        );
        assert_eq!(
            track_change_summary(&settings_change(&["Renamed"], false), false),
            "Done: Renamed. It took effect at once; the user sees it in the chat and can undo it."
        );
    }

    #[test]
    fn a_track_change_summary_says_any_change_to_the_tracks_discards_the_proposal() {
        assert_eq!(
            track_change_summary(&settings_change(&["Added the track \"Bass\""], true), true),
            "Done: Added the track \"Bass\". It took effect at once; the user sees it in the chat and can undo it. \
             It has no notes yet: propose some with write_notes, naming the track as it is named here. \
             The change you had proposed was discarded, as it is by any change to the tracks; propose it again if it \
             is still wanted, and tell the user."
        );
    }

    fn notes_to_transform(json: &str) -> Result<NotesToTransform, String> {
        let NotesTransformDto {
            notes,
            track,
            start_bar,
            end_bar,
            ..
        } = serde_json::from_str(json).expect("the model's words for a transform of notes");
        NotesToTransform::asked(notes, track, start_bar, end_bar)
    }

    const QUANTISE: &str = r#""transform":{"type":"quantise","stepTicks":240}"#;

    #[test]
    fn a_transform_acts_on_the_notes_given_or_on_a_tracks_bars() {
        let given = notes_to_transform(&format!(r#"{{"notes":[{{"clipId":1,"noteId":2}}],"track":null,"startBar":null,"endBar":null,{QUANTISE}}}"#)).unwrap();
        assert_eq!(given.target(), TransformTarget::Notes(&[note(1, 2)]));
        let bars = notes_to_transform(&format!(r#"{{"notes":null,"track":"Bass","startBar":2,"endBar":3,{QUANTISE}}}"#)).unwrap();
        assert_eq!(bars.target(), TransformTarget::Bars { track: "Bass", start_bar: 2, end_bar: 3 });
    }

    #[test]
    fn a_transform_given_both_notes_and_bars_or_half_of_the_bars_is_refused() {
        let refusal = Err("nothing was proposed: give the notes, or a track with a first and a last bar, not both".to_string());
        for json in [
            format!(r#"{{"notes":[],"track":"Bass","startBar":2,"endBar":3,{QUANTISE}}}"#),
            format!(r#"{{"notes":null,"track":"Bass","startBar":2,"endBar":null,{QUANTISE}}}"#),
            format!(r#"{{"notes":null,"track":null,"startBar":null,"endBar":null,{QUANTISE}}}"#),
        ] {
            assert_eq!(notes_to_transform(&json).map(|_| ()), refusal.clone(), "{json}");
        }
    }

    #[test]
    fn a_transform_summary_says_what_was_done_and_that_another_call_starts_again() {
        let (_, done) = serde_json::from_str::<TransformDto>(r#"{"type":"transpose","semitones":-3}"#).unwrap().into_transform();
        assert_eq!(
            transform_summary(4, &done, false),
            "Proposed: 4 note(s) transposed down by 3 semitone(s); every other note is untouched. The user sees the \
             proposal in their editor, can hear it, and decides whether to accept it. The music has not changed, so \
             another transform_notes call would start again from the music as it is and replace this proposal."
        );
        assert!(transform_summary(4, &done, true).ends_with(
            " It took the place of the proposal that was open, whatever that held: write again anything of it that \
             is still wanted (write_notes calls made after this one join it)."
        ));
    }

    #[test]
    fn each_transform_is_said_in_a_few_words() {
        let done = |json: &str| serde_json::from_str::<TransformDto>(json).unwrap().into_transform().1;
        assert_eq!(done(r#"{"type":"transpose","semitones":7}"#), "transposed up by 7 semitone(s)");
        assert_eq!(done(r#"{"type":"quantise","stepTicks":240}"#), "moved to the nearest step");
        assert_eq!(done(r#"{"type":"setVelocity","velocity":90}"#), "set to velocity 90");
        assert_eq!(done(r#"{"type":"scaleVelocity","percent":80}"#), "played 80% as hard");
        assert_eq!(done(r#"{"type":"move","ticks":-480}"#), "moved 480 tick(s) earlier (960 ticks to a quarter note)");
        assert_eq!(done(r#"{"type":"move","ticks":0}"#), "moved 0 tick(s) later (960 ticks to a quarter note)");
        assert_eq!(done(r#"{"type":"setLength","ticks":960}"#), "made 960 tick(s) long");
        assert_eq!(done(r#"{"type":"scaleLength","percent":50}"#), "made 50% as long");
        assert_eq!(done(r#"{"type":"changeLength","ticks":-240}"#), "made 240 tick(s) shorter (960 ticks to a quarter note)");
        assert_eq!(done(r#"{"type":"changeLength","ticks":240}"#), "made 240 tick(s) longer (960 ticks to a quarter note)");
    }

    #[test]
    fn a_variations_notes_are_counted_over_all_its_parts() {
        let part = |added: usize, removed: usize| Part {
            track: TrackId(1),
            start_tick: 0,
            end_tick: 3840,
            removed: (0..removed as u32).map(|n| note(1, n)).collect(),
            added: (0..added as u64).map(|n| Note::new(60, n * 240, 240, 100)).collect(),
        };
        let variation = Variation {
            label: String::new(),
            parts: vec![part(2, 1), part(3, 4)],
        };
        assert_eq!((notes_added(&variation), notes_removed(&variation)), (5, 5));
    }

    #[test]
    fn a_mix_change_from_the_model_becomes_the_cores() {
        let mix: MixChangeDto = serde_json::from_str(r#"{"track":"Bass","muted":null,"soloed":true,"volumePercent":null}"#).unwrap();
        assert_eq!(
            mix.as_change(),
            MixChange {
                track: "Bass",
                muted: None,
                soloed: Some(true),
                volume_percent: None,
            }
        );
    }

    #[test]
    fn a_mix_summary_says_the_change_is_saved_but_not_an_undo_step() {
        assert_eq!(
            mix_summary(&["Muted \"Bass\"".to_string(), "Volume 60%".to_string()]),
            "Done: Muted \"Bass\"; Volume 60%. It took effect at once and the user sees it in the track list. It is \
             saved with the project but is not an undo step: to take it back, set it back."
        );
    }

    #[test]
    fn a_copy_of_bars_from_the_model_becomes_the_cores() {
        let copy: BarsCopyDto = serde_json::from_str(
            r#"{"track":"Bass","fromStartBar":1,"fromEndBar":2,"toStartBar":3,"times":2,"variation":"A","into":null}"#,
        )
        .unwrap();
        assert_eq!(
            copy.as_copy(),
            BarsCopy {
                track: Some("Bass"),
                from_start_bar: 1,
                from_end_bar: 2,
                to_start_bar: 3,
                times: 2,
                variation: Some("A"),
                into: None,
            }
        );
    }

    fn copied(filled: &[(&str, usize)], cleared: &[&str], replaced: usize) -> BarsCopied {
        BarsCopied {
            id: 1,
            to: "bars 5–8".to_string(),
            filled: filled.iter().map(|(track, notes)| (track.to_string(), *notes)).collect(),
            cleared: cleared.iter().map(|track| track.to_string()).collect(),
            replaced,
        }
    }

    const COPY_SUMMARY_END: &str = " note(s) that start in those bars give way. Tracks with no notes in either place are left out. \
         It is in the proposal with your other calls; the user hears the whole and decides whether to accept it. The \
         music has not changed. To vary a copy, write_notes the bars that should differ: it rewrites those bars and \
         keeps the rest.";

    #[test]
    fn a_copy_summary_names_each_track_so_a_copy_of_silence_is_not_taken_for_a_copy_of_notes() {
        assert_eq!(
            copy_summary(&copied(&[("Bass", 8), ("Synth", 3)], &["Drums"], 2)),
            format!(
                "Proposed: copied to bars 5–8 on \"Bass\" (8 note(s)), \"Synth\" (3 note(s)); nothing to copy on \
                 \"Drums\", so those bars are cleared there. 2{COPY_SUMMARY_END}"
            )
        );
        assert_eq!(
            copy_summary(&copied(&[], &["Drums", "Bass"], 0)),
            format!("Proposed: copied to bars 5–8; nothing to copy on \"Drums\", \"Bass\", so those bars are cleared there. 0{COPY_SUMMARY_END}")
        );
        assert_eq!(
            copy_summary(&copied(&[("Bass", 8)], &[], 1)),
            format!("Proposed: copied to bars 5–8 on \"Bass\" (8 note(s)). 1{COPY_SUMMARY_END}")
        );
    }

    fn notes_write(track: &str, bar: u32, notes: &str, variation: Option<&str>, into: Option<u32>) -> NotesWriteDto {
        NotesWriteDto {
            track: track.to_string(),
            start_bar: bar,
            end_bar: bar,
            notes: notes.to_string(),
            variation: variation.map(str::to_string),
            into,
        }
    }

    fn written(session: &mut Session, write: &NotesWriteDto) -> Result<String, String> {
        session.write_notes(write.as_write()).map_err(|e| e.to_string())?;
        write_summary(session.proposal(), session.project().tracks(), write)
    }

    #[test]
    fn the_models_words_for_a_write_are_the_ones_read_here() {
        let write: NotesWriteDto = serde_json::from_str(
            r#"{"track":"Synth","startBar":1,"endBar":2,"notes":"1.1.000 C4 1/4 v100","variation":" A ","into":3}"#,
        )
        .unwrap();
        assert_eq!(
            write.as_write(),
            NotesWrite {
                track: "Synth",
                start_bar: 1,
                end_bar: 2,
                notes: "1.1.000 C4 1/4 v100",
                variation: Some(" A "),
                into: Some(3),
            }
        );
        assert_eq!(write.variation_label(), "A");
        assert_eq!(notes_write("Synth", 1, "", None, None).variation_label(), "");
    }

    #[test]
    fn a_write_summary_counts_the_notes_written_and_those_they_replace() {
        let mut session = demo_session();
        assert_eq!(
            written(&mut session, &notes_write("Synth", 1, DEMO_BAR_1_REWRITE, None, None)),
            Ok("Proposed on the track \"Synth\": 2 note(s) in place of the 9 that start there now. The user sees the \
                proposal in their editor, can hear it, and decides whether to accept it. The music has not changed."
                .to_string())
        );
    }

    #[test]
    fn a_write_summary_names_the_variation_written_by_its_trimmed_label() {
        let mut session = demo_session();
        let first = written(&mut session, &notes_write("Synth", 1, DEMO_BAR_1_REWRITE, Some("Busy"), None)).unwrap();
        let id = session.proposal().unwrap().id;
        let second = written(&mut session, &notes_write("Synth", 1, "1.1.000 A3 1/1 v80", Some(" Sparse "), Some(id))).unwrap();
        assert_eq!(
            first,
            "Proposed on the track \"Synth\": 2 note(s) in place of the 9 that start there now. It is variation \"Busy\" of \
             1 in the proposal so far; the user switches between the variations, hears each, and decides whether to \
             accept one. The music has not changed."
        );
        assert_eq!(
            second,
            "Proposed on the track \"Synth\": 1 note(s) in place of the 9 that start there now. It is variation \"Sparse\" \
             of 2 in the proposal so far; the user switches between the variations, hears each, and decides whether to \
             accept one. The music has not changed."
        );
    }

    #[test]
    fn a_write_joining_another_tracks_proposal_names_every_track_the_variation_changes() {
        let mut session = demo_session();
        session.change_track(TrackChange::Add { name: None, sound: "bass" }).unwrap();
        written(&mut session, &notes_write("Synth", 1, DEMO_BAR_1_REWRITE, None, None)).unwrap();
        let id = session.proposal().unwrap().id;
        assert_eq!(
            written(&mut session, &notes_write("Bass", 1, "1.1.000 A1 1/1 v100", None, Some(id))),
            Ok("Proposed on the track \"Bass\": 1 note(s) in place of the 0 that start there now. It is one with what is \
                already proposed for other tracks: together they change \"Synth\", \"Bass\". The user sees the proposal \
                in their editor, can hear it, and decides whether to accept it. The music has not changed."
                .to_string())
        );
    }

    #[test]
    fn known_bug_12_a_write_summary_with_no_proposal_open_is_an_error_though_the_write_was_made() {
        let session = demo_session();
        assert_eq!(
            write_summary(session.proposal(), session.project().tracks(), &notes_write("Synth", 1, DEMO_BAR_1_REWRITE, None, None)),
            Err("the write left no proposal open".to_string())
        );
    }

    #[test]
    fn known_bug_12_a_write_summary_with_no_part_for_the_written_track_is_an_error_though_the_write_was_made() {
        let mut session = demo_session();
        session.write_notes(NotesWrite::new("Synth", 1, 1, DEMO_BAR_1_REWRITE)).unwrap();
        assert_eq!(
            write_summary(session.proposal(), session.project().tracks(), &notes_write("Bass", 1, DEMO_BAR_1_REWRITE, None, None)),
            Err("the write left no part for its track".to_string())
        );
    }

    #[test]
    fn a_track_that_is_not_there_has_no_name() {
        let session = demo_session();
        assert_eq!(track_name(session.project().tracks(), session.project().tracks()[0].id), "Synth");
        assert_eq!(track_name(session.project().tracks(), TrackId(99)), "");
    }

    #[test]
    fn an_accept_names_the_selected_variation_only_when_the_open_proposal_offers_a_choice() {
        let mut session = demo_session();
        assert_eq!(variation_to_be_accepted(session.proposal(), 1), None);
        written(&mut session, &notes_write("Synth", 1, DEMO_BAR_1_REWRITE, Some("Busy"), None)).unwrap();
        let id = session.proposal().unwrap().id;
        assert_eq!(variation_to_be_accepted(session.proposal(), id), None, "one variation is no choice");
        written(&mut session, &notes_write("Synth", 1, "1.1.000 A3 1/1 v80", Some("Sparse"), Some(id))).unwrap();
        assert_eq!(variation_to_be_accepted(session.proposal(), id), Some("Busy".to_string()));
        session.select_variation(id, 1);
        assert_eq!(variation_to_be_accepted(session.proposal(), id), Some("Sparse".to_string()));
        assert_eq!(variation_to_be_accepted(session.proposal(), id + 1), None, "a proposal no longer open");
    }

    #[test]
    fn a_new_project_is_in_the_meter_the_page_asks_for() {
        let seven_eight: TimeSignatureDto = serde_json::from_str(r#"{"numerator":7,"denominator":8}"#).unwrap();
        assert_eq!(seven_eight.asked(), Ok(TimeSignature::new(7, 8)));
        let bad = TimeSignatureDto { numerator: 4, denominator: 3 };
        assert_eq!(bad.asked(), Err(TimeSignature::try_new(4, 3).unwrap_err().to_string()));
    }

    #[test]
    fn projects_are_kept_in_a_saw_folder_inside_the_music_folder() {
        assert_eq!(projects_folder_in(Path::new("/Users/me/Music")), PathBuf::from("/Users/me/Music/SAW"));
        assert_eq!(last_project_marker_in(Path::new("/config")), PathBuf::from("/config/last-project.txt"));
    }

    #[test]
    fn a_project_saved_before_is_saved_where_it_was_unless_saved_as() {
        let known = PathBuf::from("/Music/SAW/Song.saw");
        assert!(matches!(where_to_save(Some(known.clone()), false), SaveTo::Known(folder) if folder == known));
        assert!(matches!(where_to_save(Some(known), true), SaveTo::Ask { name } if name == "Song"));
    }

    #[test]
    fn a_project_never_saved_is_offered_as_untitled() {
        assert!(matches!(where_to_save(None, false), SaveTo::Ask { name } if name == "Untitled"));
        assert!(matches!(where_to_save(None, true), SaveTo::Ask { name } if name == "Untitled"));
        assert_eq!(with_project_ending("Untitled"), "Untitled.saw");
    }

    #[test]
    fn a_folder_chosen_without_the_project_ending_is_given_it() {
        assert_eq!(ending_given(PathBuf::from("/Music/Song.saw")), ChosenFolder::AsTyped(PathBuf::from("/Music/Song.saw")));
        assert_eq!(ending_given(PathBuf::from("/Music/Song")), ChosenFolder::EndingAdded(PathBuf::from("/Music/Song.saw")));
        assert_eq!(ending_given(PathBuf::from("/Music/Song.txt")), ChosenFolder::EndingAdded(PathBuf::from("/Music/Song.txt.saw")));
    }

    #[test]
    fn a_folder_given_the_ending_that_is_already_there_is_refused_by_its_full_name() {
        assert_eq!(
            already_there_words(Path::new("/Music/Song.saw")),
            "Could not save: “Song.saw” is already there. Save again and choose it by its full name, or another name."
        );
    }

    #[test]
    fn a_save_or_an_open_that_fails_names_the_project_and_says_why() {
        assert_eq!(
            could_not_save_words("Song", &StorageError::NotWritten("the disk is full".to_string())),
            "Could not save “Song”: it could not be written: the disk is full"
        );
        assert_eq!(
            could_not_open_words("Song", &StorageError::Damaged("the project file is not JSON".to_string())),
            "Could not open “Song”: it is damaged: the project file is not JSON"
        );
    }

    #[test]
    fn opening_a_folder_that_is_not_a_project_says_how_to_choose_one() {
        assert_eq!(
            could_not_open_words("Music", &StorageError::NotAProject),
            "Could not open “Music”: it is not a SAW project. Choose a project's own folder: its name ends in .saw"
        );
    }

    #[test]
    fn a_conversation_that_cannot_be_read_or_saved_says_why() {
        let why = StorageError::NotRead("permission denied".to_string());
        assert_eq!(chat_not_shown_words(&why), "The saved conversation could not be shown: it could not be read: permission denied");
        assert_eq!(chat_not_saved_words(&why), "The conversation could not be saved: it could not be read: permission denied");
    }

    #[test]
    fn a_last_project_that_is_gone_is_said_to_be_no_longer_there() {
        let folder = Path::new("/Music/SAW/Song.saw");
        assert_eq!(why_not_reopened(StorageError::NotAProject, folder, || false), "it is no longer at /Music/SAW/Song.saw");
        assert_eq!(why_not_reopened(StorageError::NotAProject, folder, || true), "it is not a SAW project");
    }

    #[test]
    fn the_last_project_is_looked_for_only_when_it_is_not_a_project() {
        let damaged = StorageError::Damaged("the project file is not JSON".to_string());
        assert_eq!(
            why_not_reopened(damaged, Path::new("/gone"), || panic!("not looked for")),
            "it is damaged: the project file is not JSON"
        );
    }

    #[test]
    fn a_last_project_not_reopened_is_told_once_the_window_is_up() {
        assert_eq!(
            not_reopened_notice("Song", "it is no longer at /Music/SAW/Song.saw"),
            "Could not reopen “Song”: it is no longer at /Music/SAW/Song.saw. A new project was started instead."
        );
    }

    #[test]
    fn each_menu_id_is_ours_to_quit_or_a_file_item_or_not_ours() {
        assert_eq!(menu_choice("quit"), MenuChoice::Quit);
        for (id, _, _) in FILE_MENU_ITEMS {
            assert_eq!(menu_choice(id), MenuChoice::FileItem(id));
        }
        assert_eq!(menu_choice("about"), MenuChoice::NotOurs);
        assert_eq!(menu_choice(""), MenuChoice::NotOurs);
    }

    #[test]
    fn the_file_menus_items_read_and_are_reached_as_on_a_mac() {
        assert_eq!(
            FILE_MENU_ITEMS,
            [
                ("new", "New…", "CmdOrCtrl+N"),
                ("open", "Open…", "CmdOrCtrl+O"),
                ("save", "Save", "CmdOrCtrl+S"),
                ("saveAs", "Save As…", "CmdOrCtrl+Shift+S"),
            ]
        );
        assert_eq!((FILE_MENU_TITLE, FILE_MENU_POSITION_AFTER_THE_APP_MENU), ("File", 1));
    }

    #[test]
    fn a_file_menu_of_our_own_has_no_separator_at_its_foot() {
        assert_eq!(all_but_the_foot_separator(&["new", "open", "-", "save", "saveAs", "-"]), ["new", "open", "-", "save", "saveAs"]);
    }

    #[test]
    fn an_edit_answers_with_the_project_and_the_notes_it_touched() {
        let session = demo_session();
        let answer = EditResult::after(&session, Ok(vec![note(1, 2), note(1, 3)])).unwrap();
        assert_eq!(page_json(answer.notes), serde_json::json!([{ "clipId": 1, "noteId": 2 }, { "clipId": 1, "noteId": 3 }]));
    }

    #[test]
    fn a_refused_edit_answers_with_the_cores_refusal() {
        let mut session = demo_session();
        let refusal = session.edit(vec![Command::RemoveTrack { track: TrackId(99) }]).unwrap_err();
        assert_eq!(EditResult::after(&session, Err(refusal.clone())).map(|_| ()), Err(refusal.to_string()));
    }

    #[test]
    fn a_copy_of_a_track_is_named_after_the_original() {
        let session = demo_session();
        let synth = session.project().tracks()[0].id;
        assert_eq!(copy_name(session.project(), synth), session.project().next_copy_name("Synth"));
        assert_eq!(copy_name(session.project(), synth), "Synth copy");
    }

    #[test]
    fn a_track_that_is_not_there_is_copied_with_no_name_so_the_core_says_it_is_not_there() {
        let mut session = demo_session();
        let name = copy_name(session.project(), TrackId(99));
        assert_eq!(name, "");
        assert!(session.edit(vec![Command::DuplicateTrack { track: TrackId(99), name }]).is_err());
    }

    #[test]
    fn a_pad_is_played_by_the_pitch_its_hits_are_written_as() {
        let pad = PADS[0];
        assert_eq!(pad_written_as(pad.pitch()).map(|p| p.pitch()), Ok(pad.pitch()));
        let no_pad = (0..=127).find(|pitch| PADS.iter().all(|pad| pad.pitch() != *pitch)).unwrap();
        assert_eq!(
            pad_written_as(no_pad).map(|p| p.pitch()),
            Err(format!("no pad of the drum kit is written as pitch {no_pad}"))
        );
    }

    #[test]
    fn the_stored_api_key_is_the_text_the_keychain_holds() {
        assert_eq!(api_key_read(Ok(b"sk-ant-1".to_vec())), Ok(Some("sk-ant-1".to_string())));
        assert_eq!(api_key_read(Ok(vec![0xff, 0xfe])), Err("the stored API key is not text".to_string()));
    }

    #[test]
    fn no_api_key_saved_yet_is_not_an_error() {
        assert_eq!(KEYCHAIN_ERR_SEC_ITEM_NOT_FOUND, -25300);
        assert_eq!(api_key_read(Err(security_framework::base::Error::from_code(KEYCHAIN_ERR_SEC_ITEM_NOT_FOUND))), Ok(None));
    }

    #[test]
    fn a_keychain_that_cannot_be_read_says_why() {
        let denied = security_framework::base::Error::from_code(-25293);
        assert_eq!(api_key_read(Err(denied)), Err(format!("could not read the API key from the Keychain: {denied}")));
    }

    #[test]
    fn an_api_key_is_saved_trimmed_and_never_empty() {
        assert_eq!(api_key_to_save("  sk-ant-1\n"), Ok("sk-ant-1"));
        assert_eq!(api_key_to_save(" \t\n"), Err("the API key is empty".to_string()));
        assert_eq!((KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT), ("com.saw.app", "anthropic-api-key"));
    }

    #[test]
    fn the_playhead_is_sent_to_the_page_only_when_it_moves() {
        let mut seen = PlayheadSeen::default();
        assert!(seen.moved_to(0), "the first tick is news");
        assert!(!seen.moved_to(0));
        assert!(seen.moved_to(480));
        assert!(!seen.moved_to(480));
        assert!(seen.moved_to(0), "back at the loop's start");
        assert_eq!(PLAYHEAD_EVENT, "playhead");
        assert_eq!(PLAYHEAD_INTERVAL, Duration::from_millis(33));
    }

    #[test]
    fn the_output_device_is_named_in_the_log_with_what_it_gave() {
        let info = OutputInfo {
            device_name: "MacBook Pro Speakers".to_string(),
            sample_rate: 48_000,
            channels: 2,
            buffer_size: "512".to_string(),
        };
        assert_eq!(output_words(&info), "audio output: MacBook Pro Speakers @ 48000 Hz, 2 ch, buffer 512");
    }

    #[test]
    fn the_app_starts_on_an_empty_project_in_common_time_until_the_last_is_reopened() {
        assert_eq!(launch_project(), Project::empty(TimeSignature::new(4, 4)));
    }

    #[test]
    fn a_save_writes_the_project_as_the_user_sees_it() {
        let mut session = demo_session();
        session.edit(vec![Command::SetTempo { bpm: 90.0 }]).unwrap();
        let (project, point) = copy_to_save(&session);
        assert_eq!(&project, session.project());
        assert_eq!(point, session.save_point());
    }

    #[test]
    fn an_edit_made_while_the_disk_is_written_stays_unsaved() {
        let mut session = demo_session();
        session.edit(vec![Command::SetTempo { bpm: 90.0 }]).unwrap();
        let (_, point) = copy_to_save(&session);
        session.edit(vec![Command::SetTempo { bpm: 100.0 }]).unwrap();
        session.mark_saved(point);
        assert!(session.has_unsaved_changes());
        session.undo().unwrap();
        assert!(!session.has_unsaved_changes(), "undone back to what was written");
    }

    #[test]
    fn a_refused_edit_still_closes_the_open_proposal_so_what_sounds_can_change() {
        let mut session = demo_session();
        session.write_notes(NotesWrite::new("Synth", 1, 1, DEMO_BAR_1_REWRITE)).unwrap();
        let refused = session.edit(vec![Command::RemoveTrack { track: TrackId(99) }]);
        assert!(refused.is_err());
        assert!(session.proposal().is_none());
    }

    #[test]
    fn a_poisoned_lock_is_an_error_for_the_page_naming_the_lock() {
        let folder = Arc::new(Mutex::new(None::<PathBuf>));
        let poisoner = Arc::clone(&folder);
        let _ = thread::spawn(move || {
            let _held = poisoner.lock().unwrap();
            panic!("poison the folder's lock");
        })
        .join();
        assert_eq!(lock(&folder, "folder").map(|_| ()), Err("folder lock poisoned".to_string()));
        assert!(lock(&Mutex::new(1), "engine").is_ok());
    }
}
