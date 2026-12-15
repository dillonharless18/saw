use saw_core::{Arrangement, Layout, PaneWidths, Project, SavedLayout, Session, TimeSignature};
use serde_json::json;

use crate::layouts::{layout_applied, saved_from_the_window};
use crate::pane_widths::pane_widths_set;
use crate::testing::{app_state_on_an_engine, page_json};

const SAMPLE_RATE: u32 = 48_000;

fn a_new_project() -> Session {
    Session::new(Project::new(120.0, TimeSignature::new(4, 4)))
}

#[test]
fn a_new_project_shows_each_pane_at_its_default_width() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let view = page_json(pane_widths_set(&state, PaneWidths::DEFAULT).unwrap());

    assert_eq!(view["paneWidths"], json!({ "trackList": 280, "chat": 340 }));
    assert_eq!(view["unsaved"], false, "at the defaults already: no change");
}

#[test]
fn widening_a_pane_shows_it_within_its_limits_and_unsaved_with_no_step_to_undo() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let view = page_json(pane_widths_set(&state, PaneWidths { track_list: 900, chat: 400 }).unwrap());

    assert_eq!(view["paneWidths"], json!({ "trackList": 480, "chat": 400 }));
    assert_eq!(view["unsaved"], true);
    let mut session = state.session.lock().unwrap();
    assert_eq!(session.undo().unwrap(), None, "no step to undo");
    assert_eq!(session.project().pane_widths(), PaneWidths { track_list: 480, chat: 400 });
}

#[test]
fn a_layout_saved_from_the_window_keeps_its_pane_widths_and_applying_it_brings_them_back() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);
    pane_widths_set(&state, PaneWidths { track_list: 360, chat: 300 }).unwrap();
    let list = saved_from_the_window(&state, &[], "Wide tracks").unwrap();
    assert_eq!(list, [SavedLayout { name: "Wide tracks".to_string(), layout: Layout { pane_widths: PaneWidths { track_list: 360, chat: 300 }, ..Layout::DEFAULT }, arrangement: Arrangement::Write }]);
    pane_widths_set(&state, PaneWidths::DEFAULT).unwrap();

    let view = page_json(layout_applied(&state, &list, "Wide tracks").unwrap());

    assert_eq!(view["paneWidths"], json!({ "trackList": 360, "chat": 300 }));
}
