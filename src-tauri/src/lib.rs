use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use saw_core::Project;
use saw_engine::output::start_default_output;
use saw_engine::{EngineHandle, Sequence};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

/// How often the playhead position is pushed to the UI.
const PLAYHEAD_INTERVAL: Duration = Duration::from_millis(33);

/// App state. Only UI-side threads take these locks; the audio thread
/// receives everything through the engine's lock-free queue.
struct AppState {
    engine: Arc<Mutex<EngineHandle>>,
    project: Arc<Mutex<Project>>,
}

/// What the UI needs to draw the piano roll.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProjectView {
    tempo_bpm: f64,
    ticks_per_beat: u64,
    ticks_per_bar: u64,
    loop_range: TickRange,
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
            notes: project
                .timeline_notes()
                .iter()
                .map(|n| NoteView {
                    pitch: n.pitch,
                    start_tick: n.start_tick,
                    duration_ticks: n.duration_ticks,
                    velocity: n.velocity,
                })
                .collect(),
        }
    }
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
    };
    let (engine, project) = (Arc::clone(&state.engine), Arc::clone(&state.project));

    tauri::Builder::default()
        .manage(state)
        .setup(move |app| {
            spawn_playhead_emitter(app.handle().clone(), engine, project, info.sample_rate);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![toggle_playback, get_project])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
