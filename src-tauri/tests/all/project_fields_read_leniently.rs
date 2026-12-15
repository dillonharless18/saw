use saw_core::storage::StorageError;
use saw_core::{Project, TrackHeads};
use serde_json::Value;

const LAYERS: usize = 400;
const BRACKETS_A_LAYER: usize = 120;
const MAIN_THREAD_STACK: usize = 8 * 1024 * 1024;
const PLACEHOLDER: &str = "kept in place of the value";

fn as_text_with_quotes_and_backslashes_escaped(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\u005c").replace('"', "\\u0022"))
}

fn kept_as_raw_text_nested_layer_on_layer() -> String {
    (0..LAYERS).fold("1".to_string(), |inner, _| {
        let nested = format!("{}{inner}{}", "[".repeat(BRACKETS_A_LAYER), "]".repeat(BRACKETS_A_LAYER));
        format!("{{\"$serde_json::private::RawValue\":{}}}", as_text_with_quotes_and_backslashes_escaped(&nested))
    })
}

fn project_file_with(field: &str, value_text: &str) -> String {
    let mut file: Value = serde_json::from_str(&Project::demo().to_file_text()).unwrap();
    file[field] = Value::from(PLACEHOLDER);
    file.to_string().replace(&format!("\"{PLACEHOLDER}\""), value_text)
}

fn opened_on_a_main_sized_stack(text: String) -> Result<Project, StorageError> {
    std::thread::Builder::new()
        .stack_size(MAIN_THREAD_STACK)
        .spawn(move || Project::from_file_text(&text))
        .unwrap()
        .join()
        .unwrap()
}

#[test]
fn track_heads_kept_as_deeply_nested_raw_text_open_with_every_part_shown() {
    let opened = opened_on_a_main_sized_stack(project_file_with("track_heads", &kept_as_raw_text_nested_layer_on_layer()));

    assert_eq!(opened.unwrap().track_heads(), TrackHeads::ALL_SHOWN);
}

#[test]
fn toolbar_hidden_kept_as_deeply_nested_raw_text_opens_with_every_control_shown() {
    let opened = opened_on_a_main_sized_stack(project_file_with("toolbar_hidden", &kept_as_raw_text_nested_layer_on_layer()));

    assert_eq!(opened.unwrap().toolbar_hidden(), []);
}
