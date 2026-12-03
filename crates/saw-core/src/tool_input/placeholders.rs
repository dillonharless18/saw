use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Deserialize;
use serde_json::{Map, Value};

#[derive(Deserialize)]
struct Reading {
    unused: Map<String, Value>,
    #[serde(default)]
    switches: Vec<String>,
}

static READING: LazyLock<BTreeMap<String, Reading>> =
    LazyLock::new(|| serde_json::from_str(include_str!("placeholders.json")).expect("the placeholder table is plain data"));

fn is_the_same(value: &Value, placeholder: &Value) -> bool {
    match (value.as_f64(), placeholder.as_f64()) {
        (Some(value), Some(placeholder)) => value == placeholder,
        _ => value == placeholder,
    }
}

const NEXT_LINE: char = '\u{85}';
const BYTE_ORDER_MARK: char = '\u{feff}';

fn is_space_as_the_page_trims_it(c: char) -> bool {
    (c.is_whitespace() && c != NEXT_LINE) || c == BYTE_ORDER_MARK
}

fn is_blank(value: &Value) -> bool {
    value.as_str().is_some_and(|text| text.chars().all(is_space_as_the_page_trims_it))
}

fn says_not_in_use(value: Option<&Value>, placeholder: &Value) -> bool {
    value.is_none_or(|value| is_the_same(value, placeholder) || (placeholder == "" && is_blank(value)))
}

fn switch_says(word: Option<&Value>) -> Value {
    match word.and_then(Value::as_str) {
        Some("on") => Value::Bool(true),
        Some("off") => Value::Bool(false),
        Some("unchanged") => Value::Null,
        _ => word.cloned().unwrap_or(Value::Null),
    }
}

pub fn fields_read_for(tool: &str, sent: &Value) -> Value {
    let Some(Reading { unused, switches }) = READING.get(tool) else {
        return sent.clone();
    };
    let mut fields = sent.as_object().cloned().unwrap_or_default();
    for (name, placeholder) in unused {
        if says_not_in_use(fields.get(name), placeholder) {
            fields.insert(name.clone(), Value::Null);
        }
    }
    for name in switches {
        let read = switch_says(fields.get(name));
        fields.insert(name.clone(), read);
    }
    Value::Object(fields)
}
