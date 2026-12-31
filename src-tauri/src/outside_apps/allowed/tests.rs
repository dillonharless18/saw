use super::*;
use tauri_plugin_dialog::MessageDialogButtons;

#[test]
fn the_question_has_dont_allow_as_the_return_key_and_only_allow_lets_the_app_in() {
    assert!(matches!(ALLOW_ALERT.buttons(), MessageDialogButtons::OkCancelCustom(first, second) if first == "Don't Allow" && second == "Allow"));
}

#[test]
fn the_question_names_the_app_as_it_announces_itself_and_says_where_to_take_it_back() {
    let (title, message) = question("Cursor");

    assert_eq!(title, "Allow \u{201c}Cursor\u{201d} to work in your project?");
    assert!(message.contains("The name is the one the app gives itself"), "{message}");
    assert!(message.ends_with("You can take this back in SAW \u{25b8} Settings\u{2026} \u{25b8} AI Apps."), "{message}");
}
