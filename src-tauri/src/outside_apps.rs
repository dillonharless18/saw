use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use saw_channel::{Listening, helper_beside, home_folder, link_in, listen, refresh_link, socket_in};
use saw_core::{Session, storage};
use saw_engine::KeysShowing;
use saw_mcp::{OpenSession, Opened, SawMcp, serve};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::{AppHandle, Emitter, Manager, Wry};

use crate::plugin_helpers::{PluginHelpers, the_windows_settled_into};
use crate::settings::{AppSettings, SettingChange, change_settings_in, settings_file, settings_in};
use crate::where_saved::WhereSaved;
use crate::menus::{self, EDIT_MENU_TITLE};
use crate::{AppState, PageEditor};

mod allowed;
pub(crate) mod connect;

pub(crate) const MENU_ID: &str = "connectAnAiApp";
const MENU_TEXT: &str = "Connect an AI App\u{2026}";
const CONNECT_CHOSEN: &str = "connect-an-ai-app";

pub(crate) struct OpenProject {
    session: Arc<Mutex<Session>>,
    where_saved: Arc<Mutex<WhereSaved>>,
    opened: Arc<AtomicU64>,
    plugins: Arc<Mutex<PluginHelpers>>,
    keys: KeysShowing,
}

impl OpenProject {
    fn of(state: &AppState) -> OpenProject {
        OpenProject { session: Arc::clone(&state.session), where_saved: Arc::clone(&state.where_saved), opened: Arc::clone(&state.opened), plugins: Arc::clone(&state.plugins), keys: state.keys.clone() }
    }
}

pub(crate) fn opened_as(number: u64, where_saved: &WhereSaved) -> Opened {
    Opened { number, name: where_saved.folder().map(storage::project_name) }
}

impl OpenSession for OpenProject {
    fn look<R>(&self, at: impl FnOnce(&Session) -> R) -> Result<R, String> {
        self.session.look(at)
    }

    fn change<R>(&self, at: impl FnOnce(&mut Session) -> R) -> Result<R, String> {
        self.session.change(|session| {
            the_windows_settled_into(session, &mut self.plugins.lock().unwrap_or_else(PoisonError::into_inner));
            at(session)
        })
    }

    fn opened(&self) -> Opened {
        let _no_project_half_replaced = self.session.lock().unwrap_or_else(PoisonError::into_inner);
        let where_saved = self.where_saved.lock().unwrap_or_else(PoisonError::into_inner);
        opened_as(self.opened.load(Ordering::SeqCst), &where_saved)
    }

    fn recording(&self) -> bool {
        self.keys.recording().is_some()
    }
}

const NO_HOME: &str = "SAW cannot find your home folder, where it keeps its channel for AI apps. Check that SAW was opened from your own Mac account, then try again.";

fn switch_on_disk(app: &AppHandle) -> bool {
    settings_file(app).map_or(AppSettings::default().let_ai_apps_connect, |file| settings_in(&file).let_ai_apps_connect)
}

fn keep_switch_for_the_next_launch(app: &AppHandle, on: bool) {
    let Some(file) = settings_file(app) else {
        return;
    };
    if let Err(error) = change_settings_in(&file, SettingChange::LetAiAppsConnect(on)) {
        eprintln!("warning: whether AI apps may connect was not kept for the next launch: {error}");
    }
}

pub(crate) fn add_connect_item(app: &AppHandle, menu: &Menu<Wry>) -> tauri::Result<()> {
    let item = MenuItem::with_id(app, MENU_ID, MENU_TEXT, true, None::<&str>)?;
    if let Some(edit) = menus::submenu_titled(menu, EDIT_MENU_TITLE)? {
        edit.append_items(&[&PredefinedMenuItem::separator(app)?, &item])?;
    }
    Ok(())
}

pub(crate) fn connect_chosen(app: &AppHandle) {
    if let Err(error) = app.emit(CONNECT_CHOSEN, ()) {
        eprintln!("warning: the Edit menu's {MENU_TEXT} did not reach the window: {error}");
    }
}

pub(crate) fn start_as_kept(app: &AppHandle) {
    allowed::start_asking(app);
    refresh_helper_link();
    if switch_on_disk(app) && let Err(reason) = listening_as_switched(app, true) {
        eprintln!("warning: AI apps cannot connect: {reason}");
    }
}

fn switch_to(app: &AppHandle, on: bool) -> Result<(), String> {
    keep_switch_for_the_next_launch(app, on);
    listening_as_switched(app, on)
}

fn is_listening(app: &AppHandle) -> bool {
    app.state::<AppState>().outside_apps.lock().unwrap_or_else(PoisonError::into_inner).is_some()
}

fn listening_as_switched(app: &AppHandle, on: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    let mut listening = state.outside_apps.lock().unwrap_or_else(PoisonError::into_inner);
    if !on {
        *listening = None;
        return Ok(());
    }
    if listening.is_none() {
        *listening = Some(started(app, &state)?);
    }
    Ok(())
}

fn started(app: &AppHandle, state: &AppState) -> Result<Listening, String> {
    let folder = home_folder().ok_or_else(|| NO_HOME.to_string())?;
    let open = Arc::new(OpenProject::of(state));
    let keeper = app.state::<allowed::Keeper>().inner().clone();
    let app = app.clone();
    let serve_one = move |stream| {
        let saw = SawMcp::over(Arc::clone(&open)).seeing(PageEditor::of(&app)).guarded_by(keeper.clone());
        async move {
            if let Ok(running) = serve(saw, stream).await {
                let _ = running.waiting().await;
            }
        }
    };
    tauri::async_runtime::block_on(listen(&socket_in(&folder), serve_one)).map_err(|error| error.to_string())
}

fn refresh_helper_link() {
    let (Some(folder), Some(helper)) = (home_folder(), std::env::current_exe().ok().as_deref().and_then(helper_beside)) else {
        return;
    };
    if !Path::exists(&helper) {
        eprintln!("warning: no helper for AI apps at {}; build it with: cargo build -p saw --bin saw-mcp-helper", helper.display());
        return;
    }
    if let Err(error) = refresh_link(&link_in(&folder), &helper) {
        eprintln!("warning: the helper's link for AI apps was not refreshed: {error}");
    }
}

#[cfg(test)]
mod tests;
