mod common;

use common::saved_json;
use saw_core::{Project, RecordInput, Session, TimeSignature};
use serde_json::json;

fn new_session() -> Session {
    Session::new(Project::empty(TimeSignature::new(4, 4)))
}

#[test]
fn a_new_project_records_keys() {
    assert_eq!(new_session().project().record_input(), RecordInput::Keys);
}

#[test]
fn picking_voice_is_saved_but_is_not_a_step_to_undo() {
    let mut s = new_session();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert!(s.set_record_input(RecordInput::Voice));

    assert_eq!(s.project().record_input(), RecordInput::Voice);
    assert!(s.has_unsaved_changes());
    assert_eq!(s.undo().unwrap(), None, "no step to undo");
    assert_eq!(s.project().record_input(), RecordInput::Voice);
}

#[test]
fn picking_what_is_already_picked_is_no_change() {
    let mut s = new_session();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert!(!s.set_record_input(RecordInput::Keys));

    assert!(!s.has_unsaved_changes());
}

#[test]
fn voice_is_saved_with_the_project_and_comes_back() {
    let mut s = new_session();
    s.set_record_input(RecordInput::Voice);

    let back = Project::from_file_text(&s.project().to_file_text()).unwrap();

    assert_eq!(saved_json(s.project())["record_input"], json!("voice"));
    assert_eq!(back.record_input(), RecordInput::Voice);
    assert_eq!(&back, s.project());
}

#[test]
fn keys_is_left_out_of_the_file_so_a_file_without_the_switch_opens_on_keys() {
    let demo = Project::demo();
    let file = saved_json(&demo);
    assert_eq!(file.get("record_input"), None);

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert_eq!(opened.record_input(), RecordInput::Keys);
    assert_eq!(opened, demo);
}

#[test]
fn a_file_with_an_unknown_input_does_not_open() {
    let mut file = saved_json(&Project::demo());
    file["record_input"] = json!("kazoo");

    assert!(Project::from_file_text(&file.to_string()).is_err());
}
