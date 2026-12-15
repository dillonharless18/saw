use crate::common;


use common::counting::growth_while;
use saw_core::storage::{ChatEntry, PastProposal, Speaker, StorageError};
use saw_core::Project;
use serde_json::{Value, json};

fn tiny_objects(count: usize) -> Value {
    Value::Array(vec![json!({ "": 0 }); count])
}

fn with(mut file: Value, key: &str, value: Value) -> String {
    file[key] = value;
    serde_json::to_string(&file).unwrap()
}

#[test]
fn a_file_padded_with_values_saw_does_not_read_opens_without_holding_them_all_in_memory() {
    let project = common::four_four();
    let file: Value = serde_json::from_str(&project.to_file_text()).unwrap();

    let padded = with(file.clone(), "padding", tiny_objects(600_000));
    let (opened, grew) = growth_while(|| Project::from_file_text(&padded));
    assert_eq!(opened.unwrap(), project);
    assert!(grew < 4 * padded.len(), "a project file of {} bytes took {grew} bytes to open", padded.len());

    let padded_format = with(file, "format", tiny_objects(600_000));
    let (opened, grew) = growth_while(|| Project::from_file_text(&padded_format));
    assert_eq!(opened.unwrap_err(), StorageError::NotAProject);
    assert!(grew < 4 * padded_format.len(), "a project file of {} bytes took {grew} bytes to refuse", padded_format.len());
    let said = vec![ChatEntry {
        proposal: Some(PastProposal::Accepted { variation: None, added: 1, undone: false, tracks: Vec::new() }),
        ..ChatEntry::said(Speaker::Claude, "Here.")
    }];
    let text = common::save_chat(&said, &[]).unwrap();
    let mut chat: Value = serde_json::from_str(&text).unwrap();
    chat["entries"][0]["proposal"]["padding"] = tiny_objects(300_000);
    let padded_chat = with(chat, "padding", tiny_objects(300_000));
    let text = String::from(&padded_chat);
    let (opened, grew) = growth_while(|| common::open_chat_beside_no_drums(&text));
    assert_eq!(opened.unwrap().entries, said);
    assert!(grew < 4 * padded_chat.len(), "a chat file of {} bytes took {grew} bytes to open", padded_chat.len());
}
