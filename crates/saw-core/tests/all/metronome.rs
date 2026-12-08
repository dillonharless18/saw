use crate::common;

use common::{new_session, saved_json};
use saw_core::{Metronome, Project};
use serde_json::json;

#[test]
fn a_new_project_starts_with_the_metronome_off() {
    assert_eq!(new_session().project().metronome(), Metronome::Off);
}

#[test]
fn turning_the_metronome_on_is_saved_but_is_not_a_step_to_undo() {
    let mut s = new_session();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert!(s.set_metronome(Metronome::On));

    assert_eq!(s.project().metronome(), Metronome::On);
    assert!(s.has_unsaved_changes());
    assert_eq!(s.undo().unwrap(), None, "no step to undo");
    assert_eq!(s.project().metronome(), Metronome::On);
}

#[test]
fn setting_the_metronome_to_what_it_is_already_is_no_change() {
    let mut s = new_session();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert!(!s.set_metronome(Metronome::Off));

    assert!(!s.has_unsaved_changes());
}

#[test]
fn the_metronome_on_is_saved_with_the_project_and_comes_back() {
    let mut s = new_session();
    s.set_metronome(Metronome::On);

    let back = Project::from_file_text(&s.project().to_file_text()).unwrap();

    assert_eq!(saved_json(s.project())["metronome_on"], json!(true));
    assert_eq!(back.metronome(), Metronome::On);
    assert_eq!(&back, s.project());
}

#[test]
fn the_metronome_off_is_left_out_of_the_file_so_a_file_without_it_opens_off() {
    let demo = Project::demo();
    let file = saved_json(&demo);
    assert_eq!(file.get("metronome_on"), None);

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert_eq!(opened.metronome(), Metronome::Off);
    assert_eq!(opened, demo);
}

#[test]
fn a_file_whose_metronome_is_not_on_or_off_does_not_open() {
    let mut file = saved_json(&Project::demo());
    file["metronome_on"] = json!("sometimes");

    assert!(Project::from_file_text(&file.to_string()).is_err());
}

#[test]
fn the_project_facts_say_when_the_metronome_is_on() {
    let mut s = new_session();
    assert!(!s.project().overview().contains("metronome"), "nothing said while it is off");

    s.set_metronome(Metronome::On);

    let text = s.project().overview();
    assert!(text.contains(" The metronome is on: it clicks while the transport runs.\n"), "{text}");
}
