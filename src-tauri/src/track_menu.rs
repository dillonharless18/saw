use serde::{Deserialize, Serialize};
use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter, Wry};

use crate::menus::{self, VIEW_MENU_POSITION_AFTER_EDIT, VIEW_MENU_TITLE};

const MENU_ID: &str = "track";
const MENU_TITLE: &str = "Track";
const NEW_TRACK_TEXT: &str = "New Track";
const NEW_TRACK_PREFIX: &str = "trackNew:";
const NEW_BUS_ID: &str = "trackNewBus";
const NEW_BUS_TEXT: &str = "New Bus";
const BUS_SELECTED_ID: &str = "trackBusSelected";
const BUS_SELECTED_TEXT: &str = "Bus Selected Tracks";
const DUPLICATE_ID: &str = "trackDuplicate";
const DUPLICATE_TEXT: &str = "Duplicate";
const DELETE_ID: &str = "trackDelete";
const DELETE_TEXT: &str = "Delete";
const SHOWN_ON_OTHERS_ID: &str = "trackShownOnOthers";
const SHOWS_OTHERS_ID: &str = "trackShowsOthers";
const TRACK_MENU_CHOSEN: &str = "track-menu-chosen";

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(crate) enum TrackChoice<'a> {
    NewTrack { sound: &'a str },
    NewBus,
    BusSelected,
    Duplicate,
    Delete,
    ShownOnOthers,
    ShowsOthers,
}

pub(crate) fn track_choice_by(id: &str) -> Option<TrackChoice<'_>> {
    match id {
        NEW_BUS_ID => Some(TrackChoice::NewBus),
        BUS_SELECTED_ID => Some(TrackChoice::BusSelected),
        DUPLICATE_ID => Some(TrackChoice::Duplicate),
        DELETE_ID => Some(TrackChoice::Delete),
        SHOWN_ON_OTHERS_ID => Some(TrackChoice::ShownOnOthers),
        SHOWS_OTHERS_ID => Some(TrackChoice::ShowsOthers),
        _ => id.strip_prefix(NEW_TRACK_PREFIX).map(|sound| TrackChoice::NewTrack { sound }),
    }
}

#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
pub(crate) struct MenuSound {
    id: String,
    name: String,
}

#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
pub(crate) struct MenuCheck {
    words: String,
    ticked: bool,
    enabled: bool,
}

#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Look {
    sounds: Vec<MenuSound>,
    bus_selected: bool,
    duplicate: bool,
    delete: bool,
    shown_on_others: MenuCheck,
    shows_others: MenuCheck,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Entry {
    NewTrack(Vec<(String, String)>),
    Item { id: &'static str, text: &'static str, enabled: bool },
    Check { id: &'static str, text: String, ticked: bool, enabled: bool },
    Separator,
}

fn new_track(sounds: &[MenuSound]) -> Entry {
    Entry::NewTrack(sounds.iter().map(|sound| (format!("{NEW_TRACK_PREFIX}{}", sound.id), sound.name.clone())).collect())
}

fn check(id: &'static str, check: &MenuCheck) -> Entry {
    Entry::Check { id, text: check.words.clone(), ticked: check.ticked, enabled: check.enabled }
}

fn entries(look: Option<&Look>) -> Vec<Entry> {
    let mut entries = vec![
        new_track(look.map_or(&[][..], |look| &look.sounds)),
        Entry::Item { id: NEW_BUS_ID, text: NEW_BUS_TEXT, enabled: look.is_some() },
        Entry::Item { id: BUS_SELECTED_ID, text: BUS_SELECTED_TEXT, enabled: look.is_some_and(|look| look.bus_selected) },
        Entry::Separator,
        Entry::Item { id: DUPLICATE_ID, text: DUPLICATE_TEXT, enabled: look.is_some_and(|look| look.duplicate) },
        Entry::Item { id: DELETE_ID, text: DELETE_TEXT, enabled: look.is_some_and(|look| look.delete) },
    ];
    if let Some(look) = look {
        entries.extend([Entry::Separator, check(SHOWN_ON_OTHERS_ID, &look.shown_on_others), check(SHOWS_OTHERS_ID, &look.shows_others)]);
    }
    entries
}

type MenuItems = Vec<Box<dyn IsMenuItem<Wry>>>;

fn as_refs(items: &MenuItems) -> Vec<&dyn IsMenuItem<Wry>> {
    items.iter().map(|item| item.as_ref()).collect()
}

fn built(app: &AppHandle, entry: &Entry) -> tauri::Result<Box<dyn IsMenuItem<Wry>>> {
    Ok(match entry {
        Entry::NewTrack(sounds) => {
            let items = sounds
                .iter()
                .map(|(id, name)| Ok(Box::new(MenuItem::with_id(app, id, name, true, None::<&str>)?) as Box<dyn IsMenuItem<Wry>>))
                .collect::<tauri::Result<MenuItems>>()?;
            Box::new(Submenu::with_items(app, NEW_TRACK_TEXT, !items.is_empty(), &as_refs(&items))?)
        }
        Entry::Item { id, text, enabled } => Box::new(MenuItem::with_id(app, *id, *text, *enabled, None::<&str>)?),
        Entry::Check { id, text, ticked, enabled } => Box::new(CheckMenuItem::with_id(app, *id, text, *enabled, *ticked, None::<&str>)?),
        Entry::Separator => Box::new(PredefinedMenuItem::separator(app)?),
    })
}

fn items_of(app: &AppHandle, look: Option<&Look>) -> tauri::Result<MenuItems> {
    entries(look).iter().map(|entry| built(app, entry)).collect()
}

pub(crate) fn add_track_menu(app: &AppHandle, menu: &Menu<Wry>) -> tauri::Result<()> {
    let items = items_of(app, None)?;
    let track = Submenu::with_id_and_items(app, MENU_ID, MENU_TITLE, true, &as_refs(&items))?;
    menu.insert(&track, menus::position_after(menu, VIEW_MENU_TITLE, VIEW_MENU_POSITION_AFTER_EDIT + 1)?)
}

fn track_menu(app: &AppHandle) -> Result<Submenu<Wry>, String> {
    menus::submenu_titled(&app.menu().ok_or("the app has no menu")?, MENU_TITLE).map_err(|error| error.to_string())?.ok_or_else(|| "the menu is not there".to_string())
}

fn shown_as(app: &AppHandle, look: &Look) -> Result<(), String> {
    let track = track_menu(app)?;
    let fresh = items_of(app, Some(look)).map_err(|error| error.to_string())?;
    while track.remove_at(0).map_err(|error| error.to_string())?.is_some() {}
    track.append_items(&as_refs(&fresh)).map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) fn show_track_menu(app: AppHandle, look: Look) -> Result<(), String> {
    shown_as(&app, &look)
}

fn switch_id(choice: &TrackChoice<'_>) -> Option<&'static str> {
    match choice {
        TrackChoice::ShownOnOthers => Some(SHOWN_ON_OTHERS_ID),
        TrackChoice::ShowsOthers => Some(SHOWS_OTHERS_ID),
        TrackChoice::NewTrack { .. } | TrackChoice::NewBus | TrackChoice::BusSelected | TrackChoice::Duplicate | TrackChoice::Delete => None,
    }
}

fn ticked_back(app: &AppHandle, id: &str) -> Result<(), String> {
    let item = track_menu(app)?.get(id).and_then(|item| item.as_check_menuitem().cloned()).ok_or("the switch is not there")?;
    let ticked = item.is_checked().map_err(|error| error.to_string())?;
    item.set_checked(!ticked).map_err(|error| error.to_string())
}

pub(crate) fn track_chosen(app: &AppHandle, choice: TrackChoice<'_>) {
    let switch = switch_id(&choice);
    if let Err(error) = app.emit(TRACK_MENU_CHOSEN, choice) {
        eprintln!("warning: the {MENU_TITLE} menu's choice did not reach the window: {error}");
        if let Some(Err(error)) = switch.map(|id| ticked_back(app, id)) {
            eprintln!("warning: the {MENU_TITLE} menu's switch could not be ticked back: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(id: &str, name: &str) -> MenuSound {
        MenuSound { id: id.to_string(), name: name.to_string() }
    }

    fn switch(words: &str, ticked: bool, enabled: bool) -> MenuCheck {
        MenuCheck { words: words.to_string(), ticked, enabled }
    }

    fn look() -> Look {
        Look {
            sounds: vec![sound("synth", "Synth"), sound("audio", "Audio")],
            bus_selected: true,
            duplicate: true,
            delete: false,
            shown_on_others: switch("On others", true, false),
            shows_others: switch("Others here", false, false),
        }
    }

    #[test]
    fn the_menu_is_track_with_new_track_new_bus_bus_selected_tracks_duplicate_and_delete() {
        assert_eq!(
            (MENU_TITLE, NEW_TRACK_TEXT, NEW_BUS_TEXT, BUS_SELECTED_TEXT, DUPLICATE_TEXT, DELETE_TEXT),
            ("Track", "New Track", "New Bus", "Bus Selected Tracks", "Duplicate", "Delete")
        );
    }

    #[test]
    fn before_the_page_says_how_it_looks_everything_is_greyed_out_and_new_track_is_empty() {
        assert_eq!(
            entries(None),
            [
                Entry::NewTrack(vec![]),
                Entry::Item { id: NEW_BUS_ID, text: NEW_BUS_TEXT, enabled: false },
                Entry::Item { id: BUS_SELECTED_ID, text: BUS_SELECTED_TEXT, enabled: false },
                Entry::Separator,
                Entry::Item { id: DUPLICATE_ID, text: DUPLICATE_TEXT, enabled: false },
                Entry::Item { id: DELETE_ID, text: DELETE_TEXT, enabled: false },
            ]
        );
    }

    #[test]
    fn it_shows_the_sounds_greyed_items_words_and_ticks_the_page_sends() {
        assert_eq!(
            entries(Some(&look())),
            [
                Entry::NewTrack(vec![("trackNew:synth".to_string(), "Synth".to_string()), ("trackNew:audio".to_string(), "Audio".to_string())]),
                Entry::Item { id: NEW_BUS_ID, text: NEW_BUS_TEXT, enabled: true },
                Entry::Item { id: BUS_SELECTED_ID, text: BUS_SELECTED_TEXT, enabled: true },
                Entry::Separator,
                Entry::Item { id: DUPLICATE_ID, text: DUPLICATE_TEXT, enabled: true },
                Entry::Item { id: DELETE_ID, text: DELETE_TEXT, enabled: false },
                Entry::Separator,
                Entry::Check { id: SHOWN_ON_OTHERS_ID, text: "On others".to_string(), ticked: true, enabled: false },
                Entry::Check { id: SHOWS_OTHERS_ID, text: "Others here".to_string(), ticked: false, enabled: false },
            ]
        );
    }

    #[test]
    fn each_items_id_names_its_choice_and_no_other_id_does() {
        assert_eq!(track_choice_by("trackNew:bass"), Some(TrackChoice::NewTrack { sound: "bass" }));
        assert_eq!(track_choice_by(NEW_BUS_ID), Some(TrackChoice::NewBus));
        assert_eq!(track_choice_by(BUS_SELECTED_ID), Some(TrackChoice::BusSelected));
        assert_eq!(track_choice_by(DUPLICATE_ID), Some(TrackChoice::Duplicate));
        assert_eq!(track_choice_by(DELETE_ID), Some(TrackChoice::Delete));
        assert_eq!(track_choice_by(SHOWN_ON_OTHERS_ID), Some(TrackChoice::ShownOnOthers));
        assert_eq!(track_choice_by(SHOWS_OTHERS_ID), Some(TrackChoice::ShowsOthers));
        assert_eq!(track_choice_by(MENU_ID), None);
        assert_eq!(track_choice_by("layoutDelete:Mix"), None);
    }

    #[test]
    fn only_the_switches_are_ticked_back_when_the_window_does_not_hear_them() {
        assert_eq!(switch_id(&TrackChoice::ShownOnOthers), Some(SHOWN_ON_OTHERS_ID));
        assert_eq!(switch_id(&TrackChoice::ShowsOthers), Some(SHOWS_OTHERS_ID));
        assert_eq!(
            [TrackChoice::NewTrack { sound: "bass" }, TrackChoice::NewBus, TrackChoice::BusSelected, TrackChoice::Duplicate, TrackChoice::Delete].map(|choice| switch_id(&choice)),
            [None, None, None, None, None]
        );
    }

    #[test]
    fn the_page_hears_a_choice_under_the_names_it_listens_for() {
        assert_eq!(TRACK_MENU_CHOSEN, "track-menu-chosen");
        assert_eq!(serde_json::to_value(TrackChoice::NewTrack { sound: "bass" }).unwrap(), serde_json::json!({ "type": "newTrack", "sound": "bass" }));
        assert_eq!(
            [TrackChoice::NewBus, TrackChoice::BusSelected, TrackChoice::Duplicate, TrackChoice::Delete, TrackChoice::ShownOnOthers, TrackChoice::ShowsOthers].map(|choice| serde_json::to_value(choice).unwrap()),
            [serde_json::json!({ "type": "newBus" }), serde_json::json!({ "type": "busSelected" }), serde_json::json!({ "type": "duplicate" }), serde_json::json!({ "type": "delete" }), serde_json::json!({ "type": "shownOnOthers" }), serde_json::json!({ "type": "showsOthers" })]
        );
    }

    #[test]
    fn the_look_is_read_by_the_names_the_page_sends() {
        let sent = serde_json::json!({
            "sounds": [{ "id": "synth", "name": "Synth" }, { "id": "audio", "name": "Audio" }],
            "busSelected": true,
            "duplicate": true,
            "delete": false,
            "shownOnOthers": { "words": "On others", "ticked": true, "enabled": false },
            "showsOthers": { "words": "Others here", "ticked": false, "enabled": false },
        });

        assert_eq!(serde_json::from_value::<Look>(sent).unwrap(), look());
    }
}
