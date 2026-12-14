use saw_core::{Project, Session, TimeSignature, ToolbarItem};

use crate::made_new;
use crate::testing::{app_state_on_an_engine, page_json};
use crate::toolbar::{toolbar_hidden_set, with_the_toolbar_of};

const SAMPLE_RATE: u32 = 48_000;

fn a_new_project() -> Session {
    Session::new(Project::new(120.0, TimeSignature::new(4, 4)))
}

#[test]
fn a_new_project_shows_every_control_and_showing_them_all_again_changes_nothing() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let view = page_json(toolbar_hidden_set(&state, vec![]).unwrap());

    assert_eq!(view["toolbarHidden"], serde_json::json!([]));
    assert_eq!(view["unsaved"], false);
}

#[test]
fn hiding_the_tempo_shows_and_marks_the_project_unsaved_with_no_step_to_undo() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);

    let view = page_json(toolbar_hidden_set(&state, vec![ToolbarItem::Tempo]).unwrap());

    assert_eq!(view["toolbarHidden"], serde_json::json!(["tempo"]));
    assert_eq!(view["unsaved"], true);
    let mut session = state.session.lock().unwrap();
    assert_eq!(session.undo().unwrap(), None, "no step to undo");
    assert_eq!(session.project().toolbar_hidden(), [ToolbarItem::Tempo]);
}

#[test]
fn a_new_project_starts_with_the_toolbar_of_the_project_it_replaces_and_not_edited() {
    let mut last = a_new_project();
    last.set_toolbar_hidden(vec![ToolbarItem::Metronome, ToolbarItem::Tempo]);

    let made = Session::new(with_the_toolbar_of(&last, Project::demo()));

    assert_eq!(made.project().toolbar_hidden(), [ToolbarItem::Metronome, ToolbarItem::Tempo]);
    assert!(!made.has_unsaved_changes());
}

#[test]
fn new_and_new_from_demo_keep_the_toolbar_in_the_window_and_are_not_edited() {
    let (state, _processor) = app_state_on_an_engine(a_new_project(), SAMPLE_RATE);
    toolbar_hidden_set(&state, vec![ToolbarItem::Cycle]).unwrap();

    let view = page_json(made_new(&state, Project::demo()).unwrap());

    assert_eq!(view["toolbarHidden"], serde_json::json!(["cycle"]));
    assert_eq!(view["unsaved"], false);
}
