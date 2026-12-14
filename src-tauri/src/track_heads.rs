use serde::{Deserialize, Serialize};
use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter, Wry};

use crate::menus;
use crate::settings::{SettingChange, keep_setting, settings_file, settings_in};

const TRACK_HEADS_CHANGED: &str = "track-heads";
const VIEW_MENU_TITLE: &str = "View";
const VIEW_MENU_POSITION_AFTER_EDIT: usize = 3;
const SUBMENU_ID: &str = "trackHeads";
const SUBMENU_TEXT: &str = "Track Heads";

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TrackHeads {
    #[serde(default = "shown")]
    pub(crate) pan: bool,
    #[serde(default = "shown")]
    pub(crate) send: bool,
    #[serde(default = "shown")]
    pub(crate) notes_behind: bool,
}

const fn shown() -> bool {
    true
}

impl TrackHeads {
    pub(crate) const ALL_SHOWN: TrackHeads = TrackHeads { pan: true, send: true, notes_behind: true };
}

impl Default for TrackHeads {
    fn default() -> Self {
        TrackHeads::ALL_SHOWN
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

pub(crate) fn flipped(heads: TrackHeads, part: Part) -> TrackHeads {
    match part {
        Part::Pan => TrackHeads { pan: !heads.pan, ..heads },
        Part::Send => TrackHeads { send: !heads.send, ..heads },
        Part::NotesBehind => TrackHeads { notes_behind: !heads.notes_behind, ..heads },
    }
}

fn kept_on_disk(app: &AppHandle) -> TrackHeads {
    settings_file(app).map_or(TrackHeads::ALL_SHOWN, |file| settings_in(&file).track_heads)
}

pub(crate) fn add_track_heads_menu(app: &AppHandle, menu: &Menu<Wry>) -> tauri::Result<()> {
    let heads = kept_on_disk(app);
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

fn shown_as(app: &AppHandle, heads: TrackHeads) -> Result<(), String> {
    ticked_as(app, heads);
    app.emit(TRACK_HEADS_CHANGED, heads).map_err(|error| error.to_string())
}

pub(crate) fn part_chosen(app: &AppHandle, part: Part) {
    let now = flipped(kept_on_disk(app), part);
    let shown = keep_setting(app, SettingChange::TrackHeads(now)).and_then(|()| shown_as(app, now));
    if let Err(error) = shown {
        ticked_as(app, kept_on_disk(app));
        eprintln!("warning: {VIEW_MENU_TITLE} \u{25b8} {SUBMENU_TEXT} did not change the track heads: {error}");
    }
}

#[tauri::command]
pub(crate) fn track_heads(app: AppHandle) -> TrackHeads {
    kept_on_disk(&app)
}

#[tauri::command]
pub(crate) fn set_track_heads(app: AppHandle, heads: TrackHeads) -> Result<(), String> {
    keep_setting(&app, SettingChange::TrackHeads(heads))?;
    shown_as(&app, heads)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_hears_of_a_change_under_the_name_it_listens_for() {
        assert_eq!(TRACK_HEADS_CHANGED, "track-heads");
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
    fn choosing_a_part_flips_it_alone() {
        let all = TrackHeads::ALL_SHOWN;

        assert_eq!(flipped(all, Part::Pan), TrackHeads { pan: false, ..all });
        assert_eq!(flipped(all, Part::Send), TrackHeads { send: false, ..all });
        assert_eq!(flipped(all, Part::NotesBehind), TrackHeads { notes_behind: false, ..all });
        assert_eq!(flipped(flipped(all, Part::Pan), Part::Pan), all);
    }

    #[test]
    fn the_page_reads_the_parts_by_the_names_it_knows() {
        let json = serde_json::to_value(TrackHeads { pan: false, send: true, notes_behind: false }).unwrap();

        assert_eq!(json, serde_json::json!({ "pan": false, "send": true, "notesBehind": false }));
    }
}
