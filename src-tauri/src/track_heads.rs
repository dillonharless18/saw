use saw_core::TrackHeads;
use serde::Serialize;
use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter, Manager, Wry};

use crate::layouts::kept_as_last_used;
use crate::{AppState, ProjectView, lock, menus};

const TRACK_HEAD_CHOSEN: &str = "track-head-chosen";
const VIEW_MENU_TITLE: &str = "View";
const VIEW_MENU_POSITION_AFTER_EDIT: usize = 3;
const SUBMENU_ID: &str = "trackHeads";
const SUBMENU_TEXT: &str = "Track Heads";

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Part {
    Pan,
    Send,
    NotesBehind,
}

const PARTS: [(Part, &str, &str); 3] = [
    (Part::Pan, "trackHeadPan", "Pan"),
    (Part::Send, "trackHeadSend", "Send"),
    (Part::NotesBehind, "trackHeadNotesBehind", "Notes Behind Switches"),
];

pub(crate) fn part_chosen_by(id: &str) -> Option<Part> {
    PARTS.iter().find(|(_, part_id, _)| *part_id == id).map(|(part, _, _)| *part)
}

pub(crate) fn shows(heads: TrackHeads, part: Part) -> bool {
    match part {
        Part::Pan => heads.pan,
        Part::Send => heads.send,
        Part::NotesBehind => heads.notes_behind,
    }
}

fn shown_in_the_window(app: &AppHandle) -> TrackHeads {
    lock(&app.state::<AppState>().session, "session").map_or(TrackHeads::ALL_SHOWN, |session| session.project().track_heads())
}

pub(crate) fn add_track_heads_menu(app: &AppHandle, menu: &Menu<Wry>) -> tauri::Result<()> {
    let heads = shown_in_the_window(app);
    let items = PARTS
        .iter()
        .map(|(part, id, text)| CheckMenuItem::with_id(app, *id, *text, true, shows(heads, *part), None::<&str>))
        .collect::<tauri::Result<Vec<_>>>()?;
    let as_items: Vec<&dyn IsMenuItem<Wry>> = items.iter().map(|item| item as &dyn IsMenuItem<Wry>).collect();
    let track_heads = Submenu::with_id_and_items(app, SUBMENU_ID, SUBMENU_TEXT, true, &as_items)?;
    match menus::submenu_titled(menu, VIEW_MENU_TITLE)? {
        Some(view) => view.prepend_items(&[&track_heads, &PredefinedMenuItem::separator(app)?]),
        None => menus::insert_own_submenu(app, menu, VIEW_MENU_TITLE, VIEW_MENU_POSITION_AFTER_EDIT, &[&track_heads]),
    }
}

fn check_item(app: &AppHandle, part_id: &str) -> Option<CheckMenuItem<Wry>> {
    let view = menus::submenu_titled(&app.menu()?, VIEW_MENU_TITLE).ok()??;
    let track_heads = view.get(SUBMENU_ID)?.as_submenu()?.clone();
    track_heads.get(part_id)?.as_check_menuitem().cloned()
}

fn ticked_as(app: &AppHandle, heads: TrackHeads) {
    for (part, id, text) in PARTS {
        let ticked = check_item(app, id).map(|item| item.set_checked(shows(heads, part)));
        if let Some(Err(error)) = ticked {
            eprintln!("warning: {VIEW_MENU_TITLE} \u{25b8} {SUBMENU_TEXT} \u{25b8} {text} could not be ticked: {error}");
        }
    }
}

pub(crate) fn part_chosen(app: &AppHandle, part: Part) {
    if let Err(error) = app.emit(TRACK_HEAD_CHOSEN, part) {
        ticked_as(app, shown_in_the_window(app));
        eprintln!("warning: {VIEW_MENU_TITLE} \u{25b8} {SUBMENU_TEXT} did not reach the window: {error}");
    }
}

pub(crate) fn track_heads_set(state: &AppState, heads: TrackHeads) -> Result<ProjectView, String> {
    let mut session = lock(&state.session, "session")?;
    session.set_track_heads(heads);
    Ok(ProjectView::of(&session))
}

#[tauri::command]
pub(crate) fn set_track_heads(app: AppHandle, state: tauri::State<'_, AppState>, heads: TrackHeads) -> Result<ProjectView, String> {
    kept_as_last_used(&app, &state, track_heads_set(&state, heads))
}

#[tauri::command]
pub(crate) fn tick_track_heads(app: AppHandle, heads: TrackHeads) {
    ticked_as(&app, heads);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_hears_a_part_chosen_under_the_names_it_listens_for() {
        assert_eq!(TRACK_HEAD_CHOSEN, "track-head-chosen");
        assert_eq!(PARTS.map(|(part, _, _)| serde_json::to_value(part).unwrap()), [serde_json::json!("pan"), serde_json::json!("send"), serde_json::json!("notesBehind")]);
    }

    #[test]
    fn the_menu_is_view_track_heads_with_one_check_item_for_each_part() {
        assert_eq!((VIEW_MENU_TITLE, SUBMENU_TEXT), ("View", "Track Heads"));
        assert_eq!(PARTS.map(|(_, _, text)| text), ["Pan", "Send", "Notes Behind Switches"]);
    }

    #[test]
    fn each_items_id_names_its_part_and_no_other_id_does() {
        for (part, id, _) in PARTS {
            assert_eq!(part_chosen_by(id), Some(part));
        }
        assert_eq!(part_chosen_by("settings"), None);
        assert_eq!(part_chosen_by(SUBMENU_ID), None);
    }

    #[test]
    fn the_page_reads_the_parts_by_the_names_it_knows() {
        let json = serde_json::to_value(TrackHeads { pan: false, send: true, notes_behind: false }).unwrap();

        assert_eq!(json, serde_json::json!({ "pan": false, "send": true, "notesBehind": false }));
    }
}
