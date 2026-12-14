use crate::common;

use common::{new_session, saved_json};
use saw_core::{Project, ToolbarItem};
use serde_json::json;

#[test]
fn a_new_project_hides_no_toolbar_control() {
    assert!(new_session().project().toolbar_hidden().is_empty());
}

#[test]
fn hiding_controls_marks_the_project_unsaved_but_is_not_a_step_to_undo() {
    let mut s = new_session();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert!(s.set_toolbar_hidden(vec![ToolbarItem::Tempo]));

    assert_eq!(s.project().toolbar_hidden(), [ToolbarItem::Tempo]);
    assert!(s.has_unsaved_changes());
    assert_eq!(s.undo().unwrap(), None, "no step to undo");
    assert_eq!(s.project().toolbar_hidden(), [ToolbarItem::Tempo]);
    assert!(!s.set_toolbar_hidden(vec![ToolbarItem::Tempo]), "already hidden: no change");
}

#[test]
fn the_hidden_controls_are_kept_in_the_toolbars_order_once_each() {
    let mut project = Project::demo();

    project.set_toolbar_hidden(vec![ToolbarItem::Tempo, ToolbarItem::Cycle, ToolbarItem::Tempo]);

    assert_eq!(project.toolbar_hidden(), [ToolbarItem::Cycle, ToolbarItem::Tempo]);
}

#[test]
fn every_control_that_may_be_hidden_has_its_own_name() {
    let names: Vec<_> = ToolbarItem::ALL.iter().map(|item| serde_json::to_value(item).unwrap()).collect();

    assert_eq!(
        names,
        json!([
            "cycle", "metronome", "count_in", "record_input", "key_snap", "record_snap", "pencil", "fit", "grid", "key", "meter", "bars", "tempo", "selection",
            "midi_keyboard"
        ])
        .as_array()
        .unwrap()
        .clone()
    );
}

#[test]
fn a_project_saved_with_hidden_controls_opens_with_them_hidden() {
    let mut s = new_session();
    s.set_toolbar_hidden(vec![ToolbarItem::Metronome, ToolbarItem::Tempo]);

    let back = Project::from_file_text(&s.project().to_file_text()).unwrap();

    assert_eq!(saved_json(s.project())["toolbar_hidden"], json!(["metronome", "tempo"]));
    assert_eq!(back.toolbar_hidden(), [ToolbarItem::Metronome, ToolbarItem::Tempo]);
    assert_eq!(&back, s.project());
}

#[test]
fn hiding_none_is_left_out_of_the_file_so_an_older_file_opens_hiding_none() {
    let demo = Project::demo();
    let file = saved_json(&demo);
    assert_eq!(file.get("toolbar_hidden"), None);

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert!(opened.toolbar_hidden().is_empty());
    assert_eq!(opened, demo);
}

#[test]
fn a_control_a_newer_saw_may_name_is_passed_over_and_the_rest_stay_hidden() {
    let mut file = saved_json(&Project::demo());
    file["toolbar_hidden"] = json!(["tempo", "loudness_meter", 7, "cycle"]);

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert_eq!(opened.toolbar_hidden(), [ToolbarItem::Cycle, ToolbarItem::Tempo]);
}

#[test]
fn a_hidden_list_that_is_not_a_list_hides_nothing_and_the_song_still_opens() {
    let mut file = saved_json(&Project::demo());
    file["toolbar_hidden"] = json!("tempo");

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert!(opened.toolbar_hidden().is_empty());
}

#[test]
fn the_project_facts_name_the_hidden_controls_as_set_view_takes_them() {
    let mut s = new_session();
    assert!(!s.project().overview().contains("toolbar"), "nothing said while none is hidden");

    s.set_toolbar_hidden(vec![ToolbarItem::Tempo, ToolbarItem::CountIn]);

    let text = s.project().overview();
    assert!(text.contains(" The toolbar leaves out: count_in, tempo.\n"), "{text}");
}
