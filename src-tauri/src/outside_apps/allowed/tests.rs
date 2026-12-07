use super::*;

#[test]
fn the_question_names_the_app_as_it_announces_itself_and_says_the_name_is_only_its_own() {
    let (title, message) = question("Cursor");

    assert_eq!(title, "Allow \u{201c}Cursor\u{201d} to work in your project?");
    assert!(message.contains("The name is the one the app gives itself"), "{message}");
    assert!(message.contains("Edit \u{25b8} AI Apps Allowed"), "{message}");
}

#[test]
fn an_allowed_app_is_listed_by_name_and_marked_when_connected_now() {
    assert_eq!(item_text(&Listed { name: "Cursor".to_string(), connected: true }), "Cursor (connected now)");
    assert_eq!(item_text(&Listed { name: "Zed".to_string(), connected: false }), "Zed");
}

#[test]
fn choosing_an_allowed_app_takes_its_permission_back_by_its_name() {
    assert_eq!(taken_back(&take_back_id("Claude Desktop")), Some("Claude Desktop"));
    assert_eq!(taken_back(&take_back_id("an: odd name")), Some("an: odd name"));
    assert_eq!(taken_back("letAiAppsConnect"), None);
}
