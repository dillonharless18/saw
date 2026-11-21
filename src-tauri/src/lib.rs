use std::sync::Mutex;

use saw_engine::EngineHandle;
use saw_engine::output::start_default_output;

/// UI-side engine access. Only the UI side ever takes this lock; the audio
/// thread receives commands through the engine's lock-free queue.
struct Engine(Mutex<EngineHandle>);

/// Toggle the transport; returns whether the engine is now playing.
#[tauri::command]
fn toggle_playback(engine: tauri::State<'_, Engine>) -> Result<bool, String> {
    let mut handle = engine.0.lock().map_err(|_| "engine lock poisoned")?;
    Ok(handle.toggle())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let (handle, info) = start_default_output().expect("failed to start audio output");
    eprintln!(
        "audio output: {} @ {} Hz, {} ch, buffer {}",
        info.device_name, info.sample_rate, info.channels, info.buffer_size
    );

    tauri::Builder::default()
        .manage(Engine(Mutex::new(handle)))
        .invoke_handler(tauri::generate_handler![toggle_playback])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
