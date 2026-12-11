use crate::common;

use common::{new_session, saved_json};
use saw_core::Project;
use serde_json::json;

#[test]
fn a_new_project_picks_sounds_by_name_not_by_menu() {
    assert!(!new_session().project().sound_menus());
}

#[test]
fn showing_the_sound_menus_is_saved_but_is_not_a_step_to_undo() {
    let mut s = new_session();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert!(s.set_sound_menus(true));

    assert!(s.project().sound_menus());
    assert!(s.has_unsaved_changes());
    assert_eq!(s.undo().unwrap(), None, "no step to undo");
    assert!(s.project().sound_menus());
    assert!(!s.set_sound_menus(true), "already shown: no change");
}

#[test]
fn shown_sound_menus_are_saved_with_the_project_and_come_back() {
    let mut s = new_session();
    s.set_sound_menus(true);

    let back = Project::from_file_text(&s.project().to_file_text()).unwrap();

    assert_eq!(saved_json(s.project())["sound_menus"], json!(true));
    assert!(back.sound_menus());
    assert_eq!(&back, s.project());
}

#[test]
fn hidden_sound_menus_are_left_out_of_the_file_so_an_old_file_opens_with_name_buttons() {
    let demo = Project::demo();
    let file = saved_json(&demo);
    assert_eq!(file.get("sound_menus"), None);

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert!(!opened.sound_menus());
    assert_eq!(opened, demo);
}
