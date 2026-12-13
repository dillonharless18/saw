use std::path::PathBuf;

use saw_channel::APP_ID;
use saw_mcp::OpenSession;

use crate::testing::{app_state_on_an_engine, demo_session};

use super::*;

#[test]
fn the_channel_lives_in_the_folder_tauri_gives_this_app() {
    let config: serde_json::Value = serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();

    assert_eq!(config["identifier"], serde_json::json!(APP_ID));
}

#[test]
fn the_page_is_where_the_helper_tells_the_model_the_switch_is() {
    assert_eq!((MENU_ID, MENU_TEXT, EDIT_MENU_TITLE), ("connectAnAiApp", "Connect an AI App\u{2026}", "Edit"));
    assert!(saw_channel::UNREACHABLE.contains("\"Let AI Apps Connect\" is off in SAW's Edit \u{25b8} Connect an AI App\u{2026}"));
}

#[test]
fn a_project_is_named_by_its_folder_or_not_at_all_before_its_first_save() {
    let saved = WhereSaved::from(Some(PathBuf::from("/Music/Song B.saw")));

    assert_eq!(opened_as(2, &WhereSaved::NotYet), Opened::unsaved(2));
    assert_eq!(opened_as(3, &saved), Opened::named(3, &storage::project_name(Path::new("/Music/Song B.saw"))));
}

#[test]
fn outside_apps_are_told_the_user_is_recording_from_the_same_flag_as_saws_assistant() {
    let (state, _processor) = app_state_on_an_engine(demo_session(), 48_000);
    let open = OpenProject::of(&state);
    let first = state.session.look(|session| session.project().tracks()[0].id).unwrap();

    let before = open.recording();
    state.keys.record_onto(first);
    let during = open.recording();
    state.keys.take_ended();

    assert_eq!((before, during, open.recording()), (false, true, false));
}
