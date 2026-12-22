use serde_json::{Map, Value, json};

pub(crate) fn every_placeholder_of(tool: &str) -> Map<String, Value> {
    let tables: Value = serde_json::from_str(include_str!("../../saw-core/src/tool_input/tools.json")).unwrap();
    let table = &tables[tool];
    let mut fields = table["unused"].as_object().cloned().unwrap_or_default();
    for switch in table["switches"].as_array().into_iter().flatten() {
        fields.insert(switch.as_str().unwrap().to_string(), json!("unchanged"));
    }
    fields
}

pub(crate) fn every_placeholder_of_with(tool: &str, given: Value) -> Value {
    let mut fields = every_placeholder_of(tool);
    fields.extend(given.as_object().cloned().unwrap_or_default());
    Value::Object(fields)
}
