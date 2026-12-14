use crate::common;

use common::{new_session, saved_json};
use saw_core::{Grid, Project};
use serde_json::json;

#[test]
fn a_new_project_starts_at_a_sixteenth_grid() {
    assert_eq!(new_session().project().grid(), Grid::Sixteenth);
}

#[test]
fn each_grid_step_is_found_by_its_ticks_and_nothing_else_is() {
    for grid in Grid::ALL {
        assert_eq!(Grid::of_ticks(grid.ticks()), Some(grid));
        assert_eq!(Grid::named(grid.name()), Some(grid));
        assert_eq!(serde_json::to_value(grid).unwrap(), json!(grid.name()), "the file names a Grid as set_view does");
    }
    assert_eq!(Grid::ALL.map(Grid::ticks), [960, 480, 240, 120]);
    assert_eq!(Grid::of_ticks(300), None);
    assert_eq!(Grid::named("1/12"), None);
}

#[test]
fn changing_the_grid_marks_the_project_unsaved_but_is_not_a_step_to_undo() {
    let mut s = new_session();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert!(s.set_grid(Grid::Eighth));

    assert_eq!(s.project().grid(), Grid::Eighth);
    assert!(s.has_unsaved_changes());
    assert_eq!(s.undo().unwrap(), None, "no step to undo");
    assert_eq!(s.project().grid(), Grid::Eighth);
    assert!(!s.set_grid(Grid::Eighth), "already 1/8: no change");
}

#[test]
fn a_project_saved_at_an_eighth_grid_opens_at_an_eighth_grid() {
    let mut s = new_session();
    s.set_grid(Grid::Eighth);

    let back = Project::from_file_text(&s.project().to_file_text()).unwrap();

    assert_eq!(saved_json(s.project())["grid"], json!("1/8"));
    assert_eq!(back.grid(), Grid::Eighth);
    assert_eq!(&back, s.project());
}

#[test]
fn a_sixteenth_grid_is_left_out_of_the_file_so_an_older_file_opens_at_a_sixteenth() {
    let demo = Project::demo();
    let file = saved_json(&demo);
    assert_eq!(file.get("grid"), None);

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert_eq!(opened.grid(), Grid::Sixteenth);
    assert_eq!(opened, demo);
}

#[test]
fn a_file_with_an_unknown_grid_does_not_open() {
    let mut file = saved_json(&Project::demo());
    file["grid"] = json!("1/12");

    assert!(Project::from_file_text(&file.to_string()).is_err());
}
