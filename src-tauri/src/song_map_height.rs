use tauri::AppHandle;

use crate::layouts::kept_as_last_used;
use crate::{AppState, ProjectView, lock};

pub(crate) fn song_map_height_set(state: &AppState, height: u16) -> Result<ProjectView, String> {
    let mut session = lock(&state.session, "session")?;
    session.set_song_map_height(height);
    Ok(ProjectView::of(&session))
}

#[tauri::command]
pub(crate) fn set_song_map_height(app: AppHandle, state: tauri::State<'_, AppState>, height: u16) -> Result<ProjectView, String> {
    kept_as_last_used(&app, &state, song_map_height_set(&state, height))
}
