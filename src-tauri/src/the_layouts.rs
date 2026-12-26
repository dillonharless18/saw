use saw_core::{Arrangement, Layout, PaneWidths, Project, SavedLayout, Session, TimeSignature, ToolbarItem, TrackHeads};

use crate::layouts::{arranged, layout_applied, saved_from_the_window, updated_from_the_window, with_the_layout_of};
use crate::made_new;
use crate::testing::{app_state_on_an_engine, page_json};
use crate::track_heads::track_heads_set;

const SAMPLE_RATE: u32 = 48_000;

fn a_new_project() -> Session {
    Session::new(Project::new(120.0, TimeSignature::new(4, 4)))
}

fn mixing() -> Layout {
    Layout {
        toolbar_hidden: vec![ToolbarItem::Pencil],
        track_heads: TrackHeads { pan: false, ..TrackHeads::ALL_SHOWN },
        others_shown: false,
        clips_shown: true,
        sound_menus: true,
        pane_widths: PaneWidths { track_list: 320, chat: 300 },
        song_map_height: 200,
    }
}

fn saved() -> Vec<SavedLayout> {
    vec![
        SavedLayout { name: "Writing".to_string(), layout: Layout::DEFAULT, arrangement: Arrangement::Write },
        SavedLayout { name: "Mixing".to_string(), layout: mixing(), arrangement: Arrangement::Mix },
    ]
}

#[test]
fn applying_a_saved_layout_shows_it_and_marks_the_project_unsaved_with_no_step_to_undo() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let view = page_json(layout_applied(&state, &saved(), "mixing").unwrap());

    assert_eq!(view["toolbarHidden"], serde_json::json!(["pencil"]));
    assert_eq!(view["trackHeads"], serde_json::json!({ "pan": false, "notesBehind": true }));
    assert_eq!((view["othersShown"].clone(), view["clipsShown"].clone(), view["soundMenus"].clone()), (false.into(), true.into(), true.into()));
    assert_eq!(view["unsaved"], true);
    assert_eq!(view["arrangement"], "mix", "a saved layout shows Write or Mix as it was saved");
    let mut session = state.session.lock().unwrap();
    assert_eq!(session.undo().unwrap(), None, "no step to undo");
    assert_eq!(session.project().layout(), mixing());
}

#[test]
fn a_layout_not_saved_is_refused_with_the_names_saved_and_changes_nothing() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let refused = layout_applied(&state, &saved(), "mixes").err().unwrap();

    assert_eq!(refused, "nothing was changed: no layout is named \"mixes\". SAW\u{2019}s own are \"Write\" and \"Mix\"; the saved layouts are: \"Writing\", \"Mixing\".");
    assert_eq!(state.session.lock().unwrap().project().layout(), Layout::DEFAULT);
}

#[test]
fn saving_takes_the_layout_in_the_window_and_a_name_used_already_is_refused() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);
    state.session.lock().unwrap().set_layout(mixing());

    state.session.lock().unwrap().set_arrangement(Arrangement::Mix);

    let list = saved_from_the_window(&state, &[], "Mixing").unwrap();

    assert_eq!(list, [SavedLayout { name: "Mixing".to_string(), layout: mixing(), arrangement: Arrangement::Mix }]);
    assert!(saved_from_the_window(&state, &list, "MIXING").err().unwrap().starts_with("nothing was changed: a layout is already named"));
    assert!(saved_from_the_window(&state, &list, "mix").err().unwrap().starts_with("nothing was changed: \"mix\" is one of SAW\u{2019}s own layouts"));
}

#[test]
fn updating_takes_the_layout_in_the_window_under_the_same_name() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);
    state.session.lock().unwrap().set_layout(mixing());

    let list = updated_from_the_window(&state, &saved(), "Writing").unwrap();

    assert_eq!(list[0], SavedLayout { name: "Writing".to_string(), layout: mixing(), arrangement: Arrangement::Write });
    assert_eq!(list[1], saved()[1]);
}

#[test]
fn a_new_project_starts_with_the_layout_of_the_project_it_replaces_and_not_edited() {
    let mut last = a_new_project();
    last.set_layout(mixing());

    let made = Session::new(with_the_layout_of(&last, Project::demo()));

    assert_eq!(made.project().layout(), mixing());
    assert!(!made.has_unsaved_changes());
}

#[test]
fn new_and_new_from_demo_keep_the_layout_in_the_window_and_are_not_edited() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);
    state.session.lock().unwrap().set_layout(mixing());

    let view = page_json(made_new(&state, Project::demo(), crate::testing::whatever_stands).unwrap().view);

    assert_eq!(view["trackHeads"]["pan"], false);
    assert_eq!(view["clipsShown"], true);
    assert_eq!(view["paneWidths"], serde_json::json!({ "trackList": 320, "chat": 300 }));
    assert_eq!(view["songMapHeight"], 200);
    assert_eq!(view["unsaved"], false);
}

#[test]
fn hiding_a_track_head_part_is_kept_with_the_project_and_is_no_step_to_undo() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);
    let bare = TrackHeads { pan: false, notes_behind: false };

    let view = page_json(track_heads_set(&state, bare).unwrap());

    assert_eq!(view["trackHeads"], serde_json::json!({ "pan": false, "notesBehind": false }));
    assert_eq!(view["unsaved"], true);
    let mut session = state.session.lock().unwrap();
    assert_eq!(session.undo().unwrap(), None);
    assert_eq!(session.project().track_heads(), bare);
}

#[test]
fn mix_by_name_switches_the_window_to_the_strips_and_changes_nothing_else_nor_marks_the_project_unsaved() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);
    state.session.lock().unwrap().set_layout(mixing());
    let saved_point = state.session.lock().unwrap().save_point();
    state.session.lock().unwrap().mark_saved(saved_point);

    let view = page_json(layout_applied(&state, &saved(), "Mix").unwrap());

    assert_eq!(view["arrangement"], "mix");
    assert_eq!(view["clipsShown"], true);
    assert_eq!(view["unsaved"], false);
    assert_eq!(state.session.lock().unwrap().project().layout(), mixing());
    assert_eq!(page_json(layout_applied(&state, &[], "write").unwrap())["arrangement"], "write");
}

#[test]
fn write_or_mix_stays_as_it_is_when_a_new_project_is_made() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);
    arranged(&state, Arrangement::Mix).unwrap();

    let view = page_json(made_new(&state, Project::demo(), crate::testing::whatever_stands).unwrap().view);

    assert_eq!(view["arrangement"], "mix");
    assert_eq!(view["unsaved"], false);
}
