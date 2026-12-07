use super::*;

const CURSOR: &str = "Cursor";

fn listed(name: &str, connected: bool) -> Listed {
    Listed { name: name.to_string(), connected }
}

#[test]
fn a_new_apps_first_call_asks_and_its_next_calls_wait() {
    let mut permissions = Permissions::default();

    assert_eq!(permissions.knock(1, CURSOR), Entry::AskNow);
    assert_eq!(permissions.knock(1, CURSOR), Entry::Waiting);
    assert_eq!(permissions.knock(2, CURSOR), Entry::Waiting, "one question per app, however many connections");
}

#[test]
fn yes_lets_the_app_in_on_every_connection() {
    let mut permissions = Permissions::default();
    permissions.knock(1, CURSOR);

    permissions.answered(CURSOR, true);

    assert_eq!(permissions.knock(1, CURSOR), Entry::In);
    assert_eq!(permissions.knock(2, CURSOR), Entry::In);
}

#[test]
fn no_refuses_the_connections_asking_and_a_new_connection_is_asked_again() {
    let mut permissions = Permissions::default();
    permissions.knock(1, CURSOR);

    permissions.answered(CURSOR, false);

    assert_eq!(permissions.knock(1, CURSOR), Entry::Refused);
    assert_eq!(permissions.knock(2, CURSOR), Entry::AskNow);
}

#[test]
fn a_connection_said_no_to_that_leaves_and_comes_back_under_its_number_is_asked_again() {
    let mut permissions = Permissions::default();
    permissions.knock(1, CURSOR);
    permissions.answered(CURSOR, false);

    permissions.left(1);

    assert_eq!(permissions.knock(1, CURSOR), Entry::AskNow);
}

#[test]
fn an_allowed_app_comes_in_without_asking() {
    let mut permissions = Permissions::allowing([CURSOR.to_string()]);

    assert_eq!(permissions.knock(1, CURSOR), Entry::In);
    assert_eq!(permissions.knock(2, "Zed"), Entry::AskNow);
}

#[test]
fn taking_permission_back_makes_the_app_be_asked_again() {
    let mut permissions = Permissions::allowing([CURSOR.to_string()]);
    permissions.knock(1, CURSOR);

    permissions.take_back(CURSOR);

    assert_eq!(permissions.knock(1, CURSOR), Entry::AskNow);
    assert!(permissions.allowed().is_empty());
}

#[test]
fn the_list_names_the_allowed_apps_and_which_are_connected_now() {
    let mut permissions = Permissions::allowing(["Cursor".to_string(), "Claude Desktop".to_string()]);
    permissions.knock(1, CURSOR);
    permissions.knock(2, "Zed");

    assert_eq!(permissions.listed(), [listed("Claude Desktop", false), listed("Cursor", true)]);

    permissions.left(1);

    assert_eq!(permissions.listed(), [listed("Claude Desktop", false), listed("Cursor", false)]);
}

#[test]
fn the_model_is_told_to_wait_for_the_user_or_that_the_user_said_no() {
    assert_eq!(let_in(Entry::In, CURSOR), Ok(()));
    assert_eq!(let_in(Entry::AskNow, CURSOR), Err(asking_in_words(CURSOR)));
    assert_eq!(let_in(Entry::Waiting, CURSOR), Err(asking_in_words(CURSOR)));
    assert_eq!(let_in(Entry::Refused, CURSOR), Err(not_let_in_words(CURSOR)));
    assert!(asking_in_words(CURSOR).contains("\"Cursor\"") && asking_in_words(CURSOR).contains("Nothing was read, changed or proposed"));
}

#[test]
fn a_question_left_unanswered_by_every_connection_of_the_app_is_asked_again_when_it_comes_back() {
    let mut permissions = Permissions::default();
    permissions.knock(1, CURSOR);
    permissions.knock(2, CURSOR);

    permissions.left(1);
    assert_eq!(permissions.knock(2, CURSOR), Entry::Waiting, "another connection still waits on the question");
    permissions.left(2);

    assert_eq!(permissions.knock(3, CURSOR), Entry::AskNow);
}
