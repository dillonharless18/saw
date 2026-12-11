use std::path::{Path, PathBuf};
use std::process::Command;

use saw_channel::{bundle, home_folder, link_in, mcpb_in};
use saw_mcp::Listed;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use super::allowed::{self, Keeper};
use super::{NO_HOME, listening, switch_to};

const AI_APPS_CHANGED: &str = "ai-apps-changed";
const NO_HELPER: &str = "SAW's helper for AI apps is not in place yet. Quit SAW and open it again; if this stays, SAW needs reinstalling.";
const NOT_OPENED: &str = "SAW's extension did not open in Claude Desktop. Is Claude Desktop installed?";

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AiAppsView {
    on: bool,
    notice: Option<String>,
    apps: Vec<AppView>,
    helper: Option<String>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
struct AppView {
    name: String,
    connected: bool,
}

fn view_of(on: bool, notice: Option<String>, listed: &[Listed], helper: Option<&Path>) -> AiAppsView {
    AiAppsView {
        on,
        notice,
        apps: listed.iter().map(|app| AppView { name: app.name.clone(), connected: app.connected }).collect(),
        helper: helper.map(|link| link.to_string_lossy().into_owned()),
    }
}

fn helper_link() -> Option<PathBuf> {
    home_folder().map(|folder| link_in(&folder)).filter(|link| link.exists())
}

fn ai_apps_now(app: &AppHandle, notice: Option<String>) -> AiAppsView {
    let listed = app.try_state::<Keeper>().map(|keeper| keeper.listed()).unwrap_or_default();
    view_of(listening(app), notice, &listed, helper_link().as_deref())
}

pub(super) fn show_changed(app: &AppHandle) {
    if let Err(error) = app.emit(AI_APPS_CHANGED, ai_apps_now(app, None)) {
        eprintln!("warning: the AI apps allowed did not reach the window: {error}");
    }
}

#[tauri::command]
pub(crate) fn ai_apps(app: AppHandle) -> AiAppsView {
    ai_apps_now(&app, None)
}

#[tauri::command]
pub(crate) fn set_letting_ai_apps_connect(app: AppHandle, on: bool) -> AiAppsView {
    let notice = switch_to(&app, on).err();
    ai_apps_now(&app, notice)
}

#[tauri::command]
pub(crate) fn take_back_ai_app(app: AppHandle, name: String) -> AiAppsView {
    allowed::take_back(&app, &name);
    ai_apps_now(&app, None)
}

#[tauri::command]
pub(crate) fn install_in_claude_desktop() -> Result<(), String> {
    let folder = home_folder().ok_or_else(|| NO_HOME.to_string())?;
    let link = link_in(&folder);
    if !link.exists() {
        return Err(NO_HELPER.to_string());
    }
    let mcpb = mcpb_in(&folder);
    std::fs::write(&mcpb, bundle(&link)).map_err(|error| format!("SAW could not write its extension for Claude Desktop: {error}"))?;
    let opened = Command::new("open").arg(&mcpb).output().map_err(|_| NOT_OPENED.to_string())?;
    opened.status.success().then_some(()).ok_or_else(|| NOT_OPENED.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_sees_the_switch_the_reason_it_failed_each_allowed_app_and_the_helpers_link() {
        let listed = [Listed { name: "Zed".to_string(), connected: false }, Listed { name: "Cursor".to_string(), connected: true }];
        let link = Path::new("/Users/ada/Library/Application Support/com.saw.app/saw-mcp-helper");

        let view = view_of(true, Some("another SAW listens".to_string()), &listed, Some(link));

        assert_eq!(
            serde_json::to_value(view).unwrap(),
            serde_json::json!({
                "on": true,
                "notice": "another SAW listens",
                "apps": [{ "name": "Zed", "connected": false }, { "name": "Cursor", "connected": true }],
                "helper": "/Users/ada/Library/Application Support/com.saw.app/saw-mcp-helper",
            })
        );
    }

    #[test]
    fn with_no_helper_in_place_the_page_is_told_there_is_none() {
        let view = view_of(false, None, &[], None);

        assert_eq!(serde_json::to_value(view).unwrap(), serde_json::json!({ "on": false, "notice": null, "apps": [], "helper": null }));
    }

    #[test]
    fn the_page_hears_of_changes_under_the_name_it_listens_for() {
        assert_eq!(AI_APPS_CHANGED, "ai-apps-changed");
        assert_eq!(super::super::CONNECT_CHOSEN, "connect-an-ai-app");
    }
}
