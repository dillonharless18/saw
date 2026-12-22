use crate::common;

use common::{new_session, project_with, quarter_note, saved_json, summary, C4, G4, QUARTER};
use saw_core::{LensBlend, LensId, Project, ProjectLens, Session};
use serde_json::json;

fn jazz() -> ProjectLens {
    ProjectLens::from(LensId::new("jazz").unwrap())
}

fn parts(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

fn jazz_metal() -> ProjectLens {
    ProjectLens::Blend(LensBlend::new("Jazz harmony, Metal groove & drums", parts(&["jazz.harmony", "metal.groove"])).unwrap())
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
fn picking_a_lens_or_a_blend_changes_no_notes() {
    let (project, _) = project_with(vec![quarter_note(C4, 0), quarter_note(G4, 0), quarter_note(C4 + 2, QUARTER), quarter_note(G4 + 2, QUARTER)]);
    let mut s = Session::new(project);
    let before = summary(s.project());
    assert_eq!(before.len(), 4);

    s.set_lens(Some(jazz()));
    s.set_lens(Some(jazz_metal()));
    s.set_lens(None);

    assert_eq!(summary(s.project()), before);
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

#[test]
fn a_blend_is_kept_saved_with_its_name_and_parts_and_comes_back() {
    let mut s = new_session();
    s.set_lens(Some(jazz_metal()));

    let back = Project::from_file_text(&s.project().to_file_text()).unwrap();

    assert_eq!(saved_json(s.project())["lens"], json!({ "name": "Jazz harmony, Metal groove & drums", "parts": ["jazz.harmony", "metal.groove"] }));
    assert_eq!(back.lens(), Some(&jazz_metal()));
    assert_eq!(&back, s.project());
}

#[test]
fn picking_a_blend_after_a_lens_replaces_it_outside_undo() {
    let mut s = new_session();
    s.set_lens(Some(jazz()));

    assert!(s.set_lens(Some(jazz_metal())));

    assert_eq!(s.project().lens(), Some(&jazz_metal()));
    assert_eq!(s.undo().unwrap(), None, "no step to undo");
}

#[test]
fn a_blend_holds_one_to_seven_parts_named_lens_dot_kind_and_no_two_of_a_kind() {
    assert!(LensBlend::new("All", parts(&["jazz.harmony", "pop.melody", "metal.groove", "jazz.bass", "pop.form", "metal.sound", "pop.words"])).is_ok());
    for refused in [
        parts(&[]),
        parts(&["jazz.harmony", "rock.harmony"]),
        parts(&["jazz"]),
        parts(&["Jazz.harmony"]),
        parts(&["jazz.Harmony"]),
        parts(&["jazz."]),
        parts(&["jazz.harmony.more"]),
        parts(&["a.harmony", "a.melody", "a.groove", "a.bass", "a.form", "a.sound", "a.words", "a.eighth"]),
    ] {
        assert!(LensBlend::new("A blend", refused.clone()).is_err(), "{refused:?}");
    }
    assert!(LensBlend::new(" ", parts(&["jazz.harmony"])).is_err(), "a blank name");
    assert!(LensBlend::new(&"x".repeat(301), parts(&["jazz.harmony"])).is_err(), "a name too long");
}

#[test]
fn two_parts_of_one_kind_are_refused_saying_which_kind() {
    let refused = LensBlend::new("A blend", parts(&["jazz.harmony", "rock.harmony"])).unwrap_err();
    assert!(refused.contains("one part of each kind") && refused.contains("harmony"), "{refused}");
}

#[test]
fn a_file_whose_blend_is_not_a_blend_opens_with_no_lens() {
    for unreadable in [
        json!({ "name": "Two harmonies", "parts": ["jazz.harmony", "rock.harmony"] }),
        json!({ "name": "No parts", "parts": [] }),
        json!({ "name": "", "parts": ["jazz.harmony"] }),
        json!({ "parts": ["jazz.harmony"] }),
        json!({ "name": "Bad part", "parts": ["jazz"] }),
    ] {
        let mut file = saved_json(&Project::demo());
        file["lens"] = unreadable.clone();

        let opened = Project::from_file_text(&file.to_string()).unwrap();

        assert_eq!(opened.lens(), None, "{unreadable}");
    }
}
