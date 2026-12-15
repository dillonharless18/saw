use saw_core::PaneWidths;
use tauri::AppHandle;

use crate::layouts::kept_as_last_used;
use crate::{AppState, ProjectView, session_taken_now};

pub(crate) fn pane_widths_set(state: &AppState, widths: PaneWidths) -> Result<ProjectView, String> {
    let mut session = session_taken_now(&state.session)?;
    session.set_pane_widths(widths);
    Ok(ProjectView::of(&session))
}

#[tauri::command]
pub(crate) fn set_pane_widths(app: AppHandle, state: tauri::State<'_, AppState>, widths: PaneWidths) -> Result<ProjectView, String> {
    kept_as_last_used(&app, &state, pane_widths_set(&state, widths))
}
