use std::thread;

use tauri::{AppHandle, Emitter, Manager};

use crate::dictation::{Dictated, DictationAnswer, hints_for};
use crate::reporter::REPORT_INTERVAL;
use crate::{AppState, lock, session_taken_now};

const DICTATION_HEARD_EVENT: &str = "dictation-heard";
const DICTATION_ENDED_EVENT: &str = "dictation-ended";

#[tauri::command]
pub(crate) async fn start_dictation(app: AppHandle) -> Result<DictationAnswer, String> {
    tauri::async_runtime::spawn_blocking(move || begin_dictation(&app.state::<AppState>())).await.map_err(|error| format!("dictation did not start: {error}"))?
}

#[tauri::command]
pub(crate) fn stop_dictation(state: tauri::State<'_, AppState>) -> Result<(), String> {
    lock(&state.dictation, "dictation")?.stop();
    Ok(())
}

fn a_take_is_underway(state: &AppState) -> Result<bool, String> {
    Ok(state.keys.recording().is_some() || lock(&state.engine, "engine")?.is_recording() || lock(&state.voice, "voice")?.is_taking())
}

pub(crate) fn begin_dictation(state: &AppState) -> Result<DictationAnswer, String> {
    let hints = hints_for(session_taken_now(&state.session)?.project());
    let recording = a_take_is_underway(state)?;
    let answer = lock(&state.dictation, "dictation")?.start(recording, &hints)?;
    if answer == DictationAnswer::Listening && a_take_is_underway(state)? {
        lock(&state.dictation, "dictation")?.stop();
        return Ok(DictationAnswer::Recording);
    }
    Ok(answer)
}

pub(crate) fn spawn_dictation_listener(app: AppHandle) {
    thread::spawn(move || {
        loop {
            thread::sleep(REPORT_INTERVAL);
            match lock(&app.state::<AppState>().dictation, "dictation").map(|mut dictation| dictation.listen()) {
                Ok(Some(dictated)) => emit_dictated(&app, dictated),
                Ok(None) => {}
                Err(error) => {
                    eprintln!("dictation is no longer heard: {error}");
                    return;
                }
            }
        }
    });
}

fn emit_dictated(app: &AppHandle, dictated: Dictated) {
    let _ = match dictated {
        Dictated::Words(words) => app.emit(DICTATION_HEARD_EVENT, words),
        Dictated::Ended(why) => app.emit(DICTATION_ENDED_EVENT, why),
    };
}
