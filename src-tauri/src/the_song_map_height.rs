use saw_core::{Arrangement, Layout, Project, SavedLayout, Session, TimeSignature};
use serde_json::json;

use crate::layouts::{layout_applied, saved_from_the_window};
use crate::song_map_height::song_map_height_set;
use crate::testing::{app_state_on_an_engine, page_json};

const SAMPLE_RATE: u32 = 48_000;

fn a_new_project() -> Session {
    Session::new(Project::new(120.0, TimeSignature::new(4, 4)))
}

#[test]
fn setting_the_height_as_built_on_a_new_project_leaves_it_unedited() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let view = page_json(song_map_height_set(&state, 132).unwrap());

    assert_eq!(view["songMapHeight"], json!(132));
    assert_eq!(view["unsaved"], false, "as built already: no change");
}

#[test]
fn a_taller_song_map_shows_within_its_limits_and_unsaved_with_no_step_to_undo() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let view = page_json(song_map_height_set(&state, 900).unwrap());

    assert_eq!(view["songMapHeight"], json!(360));
    assert_eq!(view["unsaved"], true);
    let mut session = state.session.lock().unwrap();
    assert_eq!(session.undo().unwrap(), None, "no step to undo");
    assert_eq!(session.project().song_map_height(), 360);
}

#[test]
fn a_layout_saved_from_the_window_keeps_the_song_map_height_and_applying_it_brings_it_back() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);
    song_map_height_set(&state, 240).unwrap();
    let list = saved_from_the_window(&state, &[], "Tall map").unwrap();
    assert_eq!(list, [SavedLayout { name: "Tall map".to_string(), layout: Layout { song_map_height: 240, ..Layout::DEFAULT }, arrangement: Arrangement::Write }]);
    song_map_height_set(&state, 132).unwrap();

    let view = page_json(layout_applied(&state, &list, "Tall map").unwrap());

    assert_eq!(view["songMapHeight"], json!(240));
}
