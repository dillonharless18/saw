use std::thread;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};

use crate::recorder::{HandedOver, emit_handed_over, take_kept};
use crate::{AppState, ProjectView, plugin_tracks};

pub(crate) const GIVE_UP_ON_THE_TAKE_AFTER: Duration = Duration::from_secs(1);
const LOOK_FOR_THE_TAKE_EVERY: Duration = Duration::from_millis(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wait {
    Again,
    GiveUp,
}

pub(crate) fn waiting_up_to(limit: Duration) -> impl FnMut() -> Wait {
    let give_up_at = Instant::now() + limit;
    move || {
        if Instant::now() >= give_up_at {
            return Wait::GiveUp;
        }
        thread::sleep(LOOK_FOR_THE_TAKE_EVERY);
        Wait::Again
    }
}

#[tauri::command]
pub(crate) async fn settle_before_leaving(app: AppHandle) -> Result<ProjectView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        settled_before_leaving(&app.state::<AppState>(), waiting_up_to(GIVE_UP_ON_THE_TAKE_AFTER), |handed_over| emit_handed_over(&app, handed_over))
    })
    .await
    .map_err(|error| format!("the project was not settled before leaving: {error}"))?
}

pub(crate) fn settled_to_leave(app: &AppHandle) -> Result<(), String> {
    let settled = settled_before_leaving(&app.state::<AppState>(), waiting_up_to(GIVE_UP_ON_THE_TAKE_AFTER), |handed_over| emit_handed_over(app, handed_over));
    settled.map(|_the_page_is_shown_the_song_if_it_is_asked_first| ())
}

pub(crate) fn settled_before_leaving(state: &AppState, wait: impl FnMut() -> Wait, show: impl FnMut(HandedOver)) -> Result<ProjectView, String> {
    match take_kept(state, wait) {
        Ok(handed_over) => handed_over.into_iter().for_each(show),
        Err(error) => eprintln!("a take running was not kept before leaving: {error}"),
    }
    plugin_tracks::settled_view(state)
}
