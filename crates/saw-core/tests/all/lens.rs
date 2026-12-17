use crate::common;

use common::{new_session, saved_json};
use saw_core::{LensId, Project};
use serde_json::json;

fn jazz() -> LensId {
    LensId::new("jazz").unwrap()
}

#[test]
fn a_new_project_has_no_lens() {
    assert_eq!(new_session().project().lens(), None);
}

#[test]
fn picking_a_lens_is_saved_but_is_not_a_step_to_undo() {
    let mut s = new_session();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert!(s.set_lens(Some(jazz())));

    assert_eq!(s.project().lens(), Some(&jazz()));
    assert!(s.has_unsaved_changes());
    assert_eq!(s.undo().unwrap(), None, "no step to undo");
    assert_eq!(s.project().lens(), Some(&jazz()));
}

#[test]
fn picking_the_lens_already_picked_is_no_change() {
    let mut s = new_session();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert!(!s.set_lens(None));

    assert!(!s.has_unsaved_changes());
}

#[test]
fn the_lens_is_saved_with_the_project_and_comes_back() {
    let mut s = new_session();
    s.set_lens(Some(jazz()));

    let back = Project::from_file_text(&s.project().to_file_text()).unwrap();

    assert_eq!(saved_json(s.project())["lens"], json!("jazz"));
    assert_eq!(back.lens(), Some(&jazz()));
    assert_eq!(&back, s.project());
}

#[test]
fn no_lens_is_left_out_of_the_file_so_a_file_without_one_opens_with_none() {
    let demo = Project::demo();
    let file = saved_json(&demo);
    assert_eq!(file.get("lens"), None);

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert_eq!(opened.lens(), None);
    assert_eq!(opened, demo);
}

#[test]
fn a_file_whose_lens_is_not_a_lens_id_opens_with_no_lens() {
    for unreadable in [json!("Not A Lens!"), json!(""), json!(7), json!("x".repeat(41))] {
        let mut file = saved_json(&Project::demo());
        file["lens"] = unreadable.clone();

        let opened = Project::from_file_text(&file.to_string()).unwrap();

        assert_eq!(opened.lens(), None, "{unreadable}");
    }
}

#[test]
fn a_lens_id_is_a_short_word_of_lowercase_letters_and_dashes() {
    assert!(LensId::new("jazz").is_ok());
    assert!(LensId::new("rhythm-and-blues").is_ok());
    assert_eq!(LensId::new("jazz").unwrap().as_str(), "jazz");
    for refused in ["", "Jazz", "jazz!", "-jazz", "a b", &"x".repeat(41)] {
        assert!(LensId::new(refused).is_err(), "{refused:?}");
    }
}
