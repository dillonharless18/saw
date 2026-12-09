use crate::common;

use common::{new_session, saved_json};
use saw_core::{CountInSwitch, Project};
use serde_json::json;

#[test]
fn a_new_project_starts_with_the_count_in_on() {
    assert_eq!(new_session().project().count_in(), CountInSwitch::On);
}

#[test]
fn turning_the_count_in_off_is_saved_but_is_not_a_step_to_undo() {
    let mut s = new_session();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert!(s.set_count_in(CountInSwitch::Off));

    assert_eq!(s.project().count_in(), CountInSwitch::Off);
    assert!(s.has_unsaved_changes());
    assert_eq!(s.undo().unwrap(), None, "no step to undo");
    assert_eq!(s.project().count_in(), CountInSwitch::Off);
}

#[test]
fn setting_the_count_in_to_what_it_is_already_is_no_change() {
    let mut s = new_session();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert!(!s.set_count_in(CountInSwitch::On));

    assert!(!s.has_unsaved_changes());
}

#[test]
fn the_count_in_off_is_saved_with_the_project_and_comes_back() {
    let mut s = new_session();
    s.set_count_in(CountInSwitch::Off);

    let back = Project::from_file_text(&s.project().to_file_text()).unwrap();

    assert_eq!(saved_json(s.project())["count_in_off"], json!(true));
    assert_eq!(back.count_in(), CountInSwitch::Off);
    assert_eq!(&back, s.project());
}

#[test]
fn the_count_in_on_is_left_out_of_the_file_so_an_old_file_opens_with_it_on() {
    let demo = Project::demo();
    let file = saved_json(&demo);
    assert_eq!(file.get("count_in_off"), None);

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert_eq!(opened.count_in(), CountInSwitch::On);
    assert_eq!(opened, demo);
}

#[test]
fn a_file_whose_count_in_is_not_on_or_off_does_not_open() {
    let mut file = saved_json(&Project::demo());
    file["count_in_off"] = json!("sometimes");

    assert!(Project::from_file_text(&file.to_string()).is_err());
}

#[test]
fn the_project_facts_say_when_the_count_in_is_off() {
    let mut s = new_session();
    assert!(!s.project().overview().contains("count-in"), "nothing said while it is on");

    s.set_count_in(CountInSwitch::Off);

    let text = s.project().overview();
    assert!(text.contains(" The count-in is off: a recording started from stopped begins at once.\n"), "{text}");
}
