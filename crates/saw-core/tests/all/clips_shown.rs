use crate::common;

use common::{new_session, saved_json};
use saw_core::Project;
use serde_json::json;

#[test]
fn a_new_project_starts_with_the_clips_strips_hidden() {
    assert!(!new_session().project().clips_shown());
}

#[test]
fn showing_the_clips_strips_is_saved_but_is_not_a_step_to_undo() {
    let mut s = new_session();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert!(s.set_clips_shown(true));

    assert!(s.project().clips_shown());
    assert!(s.has_unsaved_changes());
    assert_eq!(s.undo().unwrap(), None, "no step to undo");
    assert!(s.project().clips_shown());
    assert!(!s.set_clips_shown(true), "already shown: no change");
}

#[test]
fn shown_clips_strips_are_saved_with_the_project_and_come_back() {
    let mut s = new_session();
    s.set_clips_shown(true);

    let back = Project::from_file_text(&s.project().to_file_text()).unwrap();

    assert_eq!(saved_json(s.project())["clips_shown"], json!(true));
    assert!(back.clips_shown());
    assert_eq!(&back, s.project());
}

#[test]
fn hidden_clips_strips_are_left_out_of_the_file_so_an_old_file_opens_with_them_hidden() {
    let demo = Project::demo();
    let file = saved_json(&demo);
    assert_eq!(file.get("clips_shown"), None);

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert!(!opened.clips_shown());
    assert_eq!(opened, demo);
}
