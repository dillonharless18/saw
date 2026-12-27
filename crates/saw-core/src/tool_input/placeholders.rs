use serde_json::Value;

use super::table::{ToolTable, table_of, table_of_each};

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
    table_of(tool).map_or_else(|| sent.clone(), |table| read_by(table, sent))
}

pub fn each_read_for(tool: &str, list: &str, sent: &Value) -> Value {
    table_of_each(tool, list).map_or_else(|| sent.clone(), |table| read_by(table, sent))
}

fn read_by(ToolTable { unused, switches, .. }: &ToolTable, sent: &Value) -> Value {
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

pub fn fields_read_for_an_outside_app(tool: &str, sent: &Value) -> Value {
    let Some(ToolTable { unused, switches, .. }) = table_of(tool) else {
        return sent.clone();
    };
    let can_be_left = |name: &String| unused.contains_key(name) || switches.contains(name);
    let mut fields = sent.as_object().cloned().unwrap_or_default();
    fields.retain(|name, value| !(is_blank(value) && can_be_left(name)));
    fields_read_for(tool, &Value::Object(fields))
}
