mod common;

use common::saved_json;
use saw_core::{Project, Session, TimeSignature};
use serde_json::json;

fn new_session() -> Session {
    Session::new(Project::empty(TimeSignature::new(4, 4)))
}

#[test]
fn a_new_project_does_not_snap_a_hum_to_the_key() {
    assert!(!new_session().project().key_snap());
}

#[test]
fn turning_key_snap_on_is_saved_but_is_not_a_step_to_undo() {
    let mut s = new_session();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert!(s.set_key_snap(true));

    assert!(s.project().key_snap());
    assert!(s.has_unsaved_changes());
    assert_eq!(s.undo().unwrap(), None, "no step to undo");
    assert!(s.project().key_snap());
}

#[test]
fn setting_key_snap_to_what_it_is_already_is_no_change() {
    let mut s = new_session();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert!(!s.set_key_snap(false));

    assert!(!s.has_unsaved_changes());
}

#[test]
fn key_snap_on_is_saved_with_the_project_and_comes_back() {
    let mut s = new_session();
    s.set_key_snap(true);

    let back = Project::from_file_text(&s.project().to_file_text()).unwrap();

    assert_eq!(saved_json(s.project())["key_snap"], json!(true));
    assert!(back.key_snap());
    assert_eq!(&back, s.project());
}

#[test]
fn key_snap_off_is_left_out_of_the_file_so_a_file_without_it_opens_off() {
    let demo = Project::demo();
    let file = saved_json(&demo);
    assert_eq!(file.get("key_snap"), None);

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert!(!opened.key_snap());
    assert_eq!(opened, demo);
}

#[test]
fn a_file_whose_key_snap_is_not_on_or_off_does_not_open() {
    let mut file = saved_json(&Project::demo());
    file["key_snap"] = json!("sometimes");

    assert!(Project::from_file_text(&file.to_string()).is_err());
}
