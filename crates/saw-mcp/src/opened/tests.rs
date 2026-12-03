use super::*;

#[test]
fn the_first_answer_on_a_connection_says_nothing_of_the_project_opened() {
    assert_eq!(another_project_opened(None, &Opened::named(3, "Song")), None);
}

#[test]
fn the_same_project_still_open_says_nothing() {
    assert_eq!(another_project_opened(Some(3), &Opened::named(3, "Song renamed by a save")), None);
}

#[test]
fn another_project_is_named_or_said_to_be_new() {
    assert_eq!(
        another_project_opened(Some(3), &Opened::named(4, "Song B")).unwrap(),
        "The user opened another project in SAW: the project \"Song B\". Everything you read or proposed before was in \
the project open then; what follows is about this one.\n"
    );
    assert!(another_project_opened(Some(3), &Opened::unsaved(4)).unwrap().contains(": a new project, not saved yet."));
}

#[test]
fn a_read_after_another_project_opened_comes_after_the_notice() {
    let heading = heading(Some("Opened B.\n".to_string()), Asks::ToRead).unwrap();

    assert_eq!(headed(&heading, Ok("B's bars".to_string())), Ok("Opened B.\nB's bars".to_string()));
    assert_eq!(headed(&heading, Err("No such bar".to_string())), Err("Opened B.\nNo such bar".to_string()));
}

#[test]
fn a_change_after_another_project_opened_is_held() {
    assert_eq!(heading(Some("Opened B.\n".to_string()), Asks::ToChange), Err(format!("Opened B.\n{CHANGE_HELD}")));
}

#[test]
fn with_no_notice_the_answer_is_as_it_was() {
    let heading = heading(None, Asks::ToChange).unwrap();

    assert_eq!(headed(&heading, Ok("Done".to_string())), Ok("Done".to_string()));
}
