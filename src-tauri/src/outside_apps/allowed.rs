use std::collections::BTreeSet;

use saw_mcp::{Answer, Doorkeeper, Listed, User};
use tauri::menu::{CheckMenuItem, MenuItem, Submenu};
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use crate::menus;
use crate::settings::{change_settings_in, settings_file, settings_in};

const ALLOWED_MENU_ID: &str = "aiAppsAllowed";
const ALLOWED_MENU_TEXT: &str = "AI Apps Allowed";
const TAKE_BACK_PREFIX: &str = "takeBackAiApp:";
const NONE_ALLOWED: &str = "No Apps Yet";
const ALLOW: &str = "Allow";
const DONT_ALLOW: &str = "Don't Allow";

pub(crate) type Keeper = Doorkeeper<AskingInSaw>;

pub(crate) struct AskingInSaw {
    app: AppHandle,
}

fn keeper_for(app: &AppHandle) -> Keeper {
    let allowed = settings_file(app).map(|file| settings_in(&file).allowed_ai_apps).unwrap_or_default();
    Doorkeeper::allowing(allowed, AskingInSaw { app: app.clone() })
}

fn question(app: &str) -> (String, String) {
    (
        format!("Allow \u{201c}{app}\u{201d} to work in your project?"),
        format!(
            "An AI app that calls itself \u{201c}{app}\u{201d} wants to read the project open in SAW and change it. Its note \
changes come to you as proposals to accept. The name is the one the app gives itself. You can take this back in \
Edit \u{25b8} {ALLOWED_MENU_TEXT}."
        ),
    )
}

fn item_text(listed: &Listed) -> String {
    if listed.connected { format!("{} (connected now)", listed.name) } else { listed.name.clone() }
}

fn take_back_id(app: &str) -> String {
    format!("{TAKE_BACK_PREFIX}{app}")
}

pub(crate) fn taken_back(id: &str) -> Option<&str> {
    id.strip_prefix(TAKE_BACK_PREFIX)
}

impl User for AskingInSaw {
    fn ask(&self, app: &str, answer: Answer) {
        let (title, message) = question(app);
        self.app
            .dialog()
            .message(message)
            .title(title)
            .kind(MessageDialogKind::Info)
            .buttons(MessageDialogButtons::OkCancelCustom(ALLOW.to_string(), DONT_ALLOW.to_string()))
            .show(answer);
    }

    fn keep(&self, _: &BTreeSet<String>) {
        on_the_main_thread(&self.app, |app, keeper| keep_allowed(app, &keeper.allowed()));
    }

    fn show(&self, _: &[Listed]) {
        on_the_main_thread(&self.app, |app, keeper| show_listed(app, &keeper.listed()));
    }
}

fn on_the_main_thread(app: &AppHandle, tell: impl FnOnce(&AppHandle, &Keeper) + Send + 'static) {
    let on_main = app.clone();
    let sent = app.run_on_main_thread(move || {
        if let Some(keeper) = on_main.try_state::<Keeper>() {
            tell(&on_main, &keeper);
        }
    });
    if let Err(error) = sent {
        eprintln!("warning: the AI apps allowed were not brought up to date: {error}");
    }
}

fn keep_allowed(app: &AppHandle, allowed: &BTreeSet<String>) {
    let Some(file) = settings_file(app) else {
        return;
    };
    if let Err(error) = change_settings_in(&file, |settings| settings.allowed_ai_apps = allowed.iter().cloned().collect()) {
        eprintln!("warning: the AI apps allowed were not kept for the next launch: {error}");
    }
}

fn show_listed(app: &AppHandle, listed: &[Listed]) {
    if let Err(error) = show_in_menu(app, listed) {
        eprintln!("warning: the Edit menu's {ALLOWED_MENU_TEXT} was not brought up to date: {error}");
    }
}

pub(crate) fn allowed_submenu(app: &AppHandle) -> tauri::Result<Submenu<Wry>> {
    Submenu::with_id(app, ALLOWED_MENU_ID, ALLOWED_MENU_TEXT, true)
}

#[cfg_attr(test, derive(Debug, PartialEq))]
enum AllowedItem {
    NoneYet,
    App { id: String, text: String },
}

fn allowed_items(listed: &[Listed]) -> Vec<AllowedItem> {
    if listed.is_empty() {
        return vec![AllowedItem::NoneYet];
    }
    listed.iter().map(|allowed| AllowedItem::App { id: take_back_id(&allowed.name), text: item_text(allowed) }).collect()
}

fn show_in_menu(app: &AppHandle, listed: &[Listed]) -> tauri::Result<()> {
    let Some(submenu) = allowed_submenu_in(app)? else {
        return Ok(());
    };
    while submenu.remove_at(0)?.is_some() {}
    for item in allowed_items(listed) {
        match item {
            AllowedItem::NoneYet => submenu.append(&MenuItem::new(app, NONE_ALLOWED, false, None::<&str>)?)?,
            AllowedItem::App { id, text } => submenu.append(&CheckMenuItem::with_id(app, id, text, true, true, None::<&str>)?)?,
        }
    }
    Ok(())
}

fn allowed_submenu_in(app: &AppHandle) -> tauri::Result<Option<Submenu<Wry>>> {
    let Some(menu) = app.menu() else {
        return Ok(None);
    };
    let Some(edit) = menus::submenu_titled(&menu, super::EDIT_MENU_TITLE)? else {
        return Ok(None);
    };
    Ok(edit.get(ALLOWED_MENU_ID).and_then(|item| item.as_submenu().cloned()))
}

pub(crate) fn start_asking(app: &AppHandle) {
    let keeper = keeper_for(app);
    show_listed(app, &keeper.listed());
    app.manage(keeper);
}

pub(crate) fn take_back(app: &AppHandle, name: &str) {
    if let Some(keeper) = app.try_state::<Keeper>() {
        keeper.take_back(name);
    }
}

#[cfg(test)]
mod tests;
