use tauri::AppHandle;

use crate::recorder::{GIVE_UP_ON_THE_TAKE_AFTER, HandedOver, Wait, emit_handed_over, take_kept, waiting_up_to};
use crate::{AppState, ProjectView, plugin_tracks};

#[tauri::command]
pub(crate) fn settle_before_leaving(app: AppHandle, state: tauri::State<'_, AppState>) -> Result<ProjectView, String> {
    settled_before_leaving(&state, waiting_up_to(GIVE_UP_ON_THE_TAKE_AFTER), |handed_over| emit_handed_over(&app, handed_over))
}

pub(crate) fn settled_before_leaving(state: &AppState, wait: impl FnMut() -> Wait, show: impl FnMut(HandedOver)) -> Result<ProjectView, String> {
    take_kept(state, wait)?.into_iter().for_each(show);
    plugin_tracks::settled_view(state)
}
