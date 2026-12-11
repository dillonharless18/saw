use std::path::{Path, PathBuf};
use std::process::Command;

use saw_channel::{MCPB, bundle, home_folder, link_in};
use saw_mcp::Listed;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use super::allowed::{self, Keeper};
use super::{is_listening, switch_to};

const AI_APPS_CHANGED: &str = "ai-apps-changed";
const NO_HELPER: &str = "SAW's helper for AI apps is not in place yet. Quit SAW and open it again; if this stays, SAW needs reinstalling.";
const NOT_OPENED: &str = "SAW's extension did not open in Claude Desktop. Install Claude Desktop, or open SAW.mcpb from SAW's folder in your Library's Application Support with it, then try again.";

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AiAppsView {
    on: bool,
    notice: Option<String>,
    apps: Vec<AppView>,
    helper: HelperView,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
enum HelperView {
    Path(String),
    Missing(String),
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
        helper: helper.map_or_else(|| HelperView::Missing(NO_HELPER.to_string()), |link| HelperView::Path(link.to_string_lossy().into_owned())),
    }
}

fn helper_link() -> Option<PathBuf> {
    home_folder().map(|folder| link_in(&folder)).filter(|link| link.exists())
}

fn ai_apps_now(app: &AppHandle, notice: Option<String>) -> AiAppsView {
    let listed = app.try_state::<Keeper>().map(|keeper| keeper.listed()).unwrap_or_default();
    view_of(is_listening(app), notice, &listed, helper_link().as_deref())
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
pub(crate) async fn install_in_claude_desktop() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(install).await.map_err(|_| NOT_OPENED.to_string())?
}

fn install() -> Result<(), String> {
    let link = helper_link().ok_or_else(|| NO_HELPER.to_string())?;
    let mcpb = link.with_file_name(MCPB);
    std::fs::write(&mcpb, bundle(&link, env!("CARGO_PKG_VERSION"))).map_err(|error| format!("SAW could not write its extension for Claude Desktop ({error}). Check there is room on your Mac, then try again."))?;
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
                "helper": { "path": "/Users/ada/Library/Application Support/com.saw.app/saw-mcp-helper" },
            })
        );
    }

    #[test]
    fn with_no_helper_in_place_the_page_is_told_there_is_none() {
        let view = view_of(false, None, &[], None);

        assert_eq!(serde_json::to_value(view).unwrap(), serde_json::json!({ "on": false, "notice": null, "apps": [], "helper": { "missing": NO_HELPER } }));
    }

    #[test]
    fn the_page_hears_of_changes_under_the_name_it_listens_for() {
        assert_eq!(AI_APPS_CHANGED, "ai-apps-changed");
        assert_eq!(super::super::CONNECT_CHOSEN, "connect-an-ai-app");
    }
}
