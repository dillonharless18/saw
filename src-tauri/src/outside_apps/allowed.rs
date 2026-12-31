use std::collections::BTreeSet;

use saw_mcp::{Answer, Doorkeeper, Listed, User};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

use crate::safe_answer::SafeAnswerFirst;

use super::connect::show_changed;
use crate::settings_window::where_ai_apps_are_let_in;
use crate::settings::{SettingChange, change_settings_in, settings_file, settings_in};

const ALLOW: &str = "Allow";
const DONT_ALLOW: &str = "Don't Allow";
const ALLOW_ALERT: SafeAnswerFirst = SafeAnswerFirst { safe: DONT_ALLOW, risky: ALLOW };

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
{}.",
            where_ai_apps_are_let_in()
        ),
    )
}

impl User for AskingInSaw {
    fn ask(&self, app: &str, answer: Answer) {
        let (title, message) = question(app);
        self.app
            .dialog()
            .message(message)
            .title(title)
            .kind(MessageDialogKind::Info)
            .buttons(ALLOW_ALERT.buttons())
            .show_with_result(move |chosen| answer(ALLOW_ALERT.risky_chosen(&chosen)));
    }

    fn keep(&self, _: &BTreeSet<String>) {
        on_the_main_thread(&self.app, |app, keeper| keep_allowed(app, &keeper.allowed()));
    }

    fn show(&self, _: &[Listed]) {
        on_the_main_thread(&self.app, |app, _| show_changed(app));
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
    if let Err(error) = change_settings_in(&file, SettingChange::AllowedAiApps(allowed.iter().cloned().collect())) {
        eprintln!("warning: the AI apps allowed were not kept for the next launch: {error}");
    }
}

pub(crate) fn start_asking(app: &AppHandle) {
    app.manage(keeper_for(app));
}

pub(crate) fn take_back(app: &AppHandle, name: &str) {
    if let Some(keeper) = app.try_state::<Keeper>() {
        keeper.take_back(name);
    }
}

#[cfg(test)]
mod tests;
