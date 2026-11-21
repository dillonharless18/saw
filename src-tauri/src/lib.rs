use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use saw_core::{ClipId, Command, CommandError, History, NoteId, NoteRef, Project, TrackId};
use saw_engine::output::start_default_output;
use saw_engine::{EngineHandle, Sequence};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

/// How often the playhead position is pushed to the UI.
const PLAYHEAD_INTERVAL: Duration = Duration::from_millis(33);

/// App state. Only UI-side threads take these locks; the audio thread
/// receives everything through the engine's lock-free queue.
struct AppState {
    engine: Arc<Mutex<EngineHandle>>,
    project: Arc<Mutex<Project>>,
    /// Undo/redo for `project`. Locked after it, always in that order.
    history: Mutex<History>,
    /// The output device's rate, for building sequences after each edit.
    sample_rate: u32,
}

/// What the UI needs to draw the piano roll.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProjectView {
    tempo_bpm: f64,
    ticks_per_beat: u64,
    ticks_per_bar: u64,
    loop_range: TickRange,
    /// The track the piano roll edits (the first one), if any.
    track_id: Option<u32>,
    notes: Vec<NoteView>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TickRange {
    start_tick: u64,
    end_tick: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NoteView {
    clip_id: u32,
    note_id: u32,
    pitch: u8,
    start_tick: u64,
    duration_ticks: u64,
    velocity: u8,
}

impl ProjectView {
    fn of(project: &Project) -> Self {
        let ts = project.time_signature();
        let (start_tick, end_tick) = project.loop_range();
        Self {
            tempo_bpm: project.tempo_bpm(),
            ticks_per_beat: ts.ticks_per_beat(),
            ticks_per_bar: ts.ticks_per_bar(),
            loop_range: TickRange {
                start_tick,
                end_tick,
            },
            track_id: project.tracks().first().map(|t| t.id.0),
            notes: project
                .timeline_notes()
                .iter()
                .map(|n| NoteView {
                    clip_id: n.id.clip.0,
                    note_id: n.id.note.0,
                    pitch: n.pitch,
                    start_tick: n.start_tick,
                    duration_ticks: n.duration_ticks,
                    velocity: n.velocity,
                })
                .collect(),
        }
    }
}

/// A note reference as the UI sends and receives it.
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

/// An edit from the UI, mirroring `saw_core::Command` (see `EditCommand` in `ui/transport.ts`).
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
}

fn refs(notes: Vec<NoteRefDto>) -> Vec<NoteRef> {
    notes.into_iter().map(Into::into).collect()
}

impl From<CommandDto> for Command {
    fn from(dto: CommandDto) -> Self {
        match dto {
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
        }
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

/// Toggle the transport; returns whether the engine is now playing.
#[tauri::command]
fn toggle_playback(state: tauri::State<'_, AppState>) -> Result<bool, String> {
    Ok(lock(&state.engine, "engine")?.toggle())
}

#[tauri::command]
fn get_project(state: tauri::State<'_, AppState>) -> Result<ProjectView, String> {
    Ok(ProjectView::of(&*lock(&state.project, "project")?))
}

/// Change the project through its undo history, hand the engine the new
/// sequence (it takes effect from the next audio block, lock-free), and
/// return the new state with the notes the change created or changed.
fn change(
    state: &AppState,
    change: impl FnOnce(&mut History, &mut Project) -> Result<Vec<NoteRef>, CommandError>,
) -> Result<EditResult, String> {
    let mut project = lock(&state.project, "project")?;
    let mut history = lock(&state.history, "history")?;
    let touched = change(&mut history, &mut project).map_err(|e| e.to_string())?;
    lock(&state.engine, "engine")?.load(Sequence::from_project(&project, state.sample_rate));
    Ok(EditResult {
        project: ProjectView::of(&project),
        notes: touched.into_iter().map(Into::into).collect(),
    })
}

/// Apply one edit as one undo step.
#[tauri::command]
fn apply_command(state: tauri::State<'_, AppState>, command: CommandDto) -> Result<EditResult, String> {
    change(&state, |history, project| history.apply(project, vec![command.into()]))
}

/// Undo the latest edit. With nothing to undo, the project comes back unchanged.
#[tauri::command]
fn undo(state: tauri::State<'_, AppState>) -> Result<EditResult, String> {
    change(&state, |history, project| Ok(history.undo(project)?.unwrap_or_default()))
}

/// Redo the edit undone last. With nothing to redo, the project comes back unchanged.
#[tauri::command]
fn redo(state: tauri::State<'_, AppState>) -> Result<EditResult, String> {
    change(&state, |history, project| Ok(history.redo(project)?.unwrap_or_default()))
}

/// Push the playhead (in ticks) to the UI whenever it moves.
fn spawn_playhead_emitter(
    app: AppHandle,
    engine: Arc<Mutex<EngineHandle>>,
    project: Arc<Mutex<Project>>,
    sample_rate: u32,
) {
    thread::spawn(move || {
        let mut last = None;
        loop {
            thread::sleep(PLAYHEAD_INTERVAL);
            let Ok(frame) = engine.lock().map(|e| e.playhead_frame()) else {
                return;
            };
            let Ok(tick) = project.lock().map(|p| p.tick_at_frame(frame, sample_rate)) else {
                return;
            };
            if last != Some(tick) {
                last = Some(tick);
                let _ = app.emit("playhead", tick);
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let (mut handle, info) = start_default_output().expect("failed to start audio output");
    eprintln!(
        "audio output: {} @ {} Hz, {} ch, buffer {}",
        info.device_name, info.sample_rate, info.channels, info.buffer_size
    );

    let project = Project::demo();
    handle.load(Sequence::from_project(&project, info.sample_rate));

    let state = AppState {
        engine: Arc::new(Mutex::new(handle)),
        project: Arc::new(Mutex::new(project)),
        history: Mutex::new(History::new()),
        sample_rate: info.sample_rate,
    };
    let (engine, project) = (Arc::clone(&state.engine), Arc::clone(&state.project));

    tauri::Builder::default()
        .manage(state)
        .setup(move |app| {
            spawn_playhead_emitter(app.handle().clone(), engine, project, info.sample_rate);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![toggle_playback, get_project, apply_command, undo, redo])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
