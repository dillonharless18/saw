use saw_core::tool_input::{fields_of, operations_of};
use serde_json::Value;

const NOT_OFFERED_TO_OUTSIDE_APPS: [(&str, &str); 13] = [
    ("change_clip", "import"),
    ("change_track", "set_plugin"),
    ("change_track", "clear_plugin"),
    ("change_track", "add_effect"),
    ("change_track", "remove_effect"),
    ("change_track", "move_effect"),
    ("change_track", "effect_off"),
    ("change_track", "effect_on"),
    ("change_track", "plugin"),
    ("write_notes", "extend"),
    ("copy_bars", "extend"),
    ("copy_bars", "source"),
    ("copy_bars", "to_track"),
];

const READ_BY_THE_CORE_AS: [(&str, &str); 11] = [
    ("read_bars", "read_region"),
    ("write_notes", "write_notes"),
    ("copy_bars", "copy_bars"),
    ("transform_notes", "transform_notes"),
    ("set_project", "set_project"),
    ("change_track", "change_track"),
    ("change_clip", "change_clip"),
    ("mix_track", "mix_track"),
    ("set_view", "set_view"),
    ("set_notes_behind", "set_notes_behind"),
    ("plugin_controls", "plugin_controls"),
];

fn schema_of(tool: &str) -> Value {
    let found = saw_mcp::tools().into_iter().find(|offered| offered.name == tool).unwrap_or_else(|| panic!("saw-mcp offers {tool}"));
    Value::Object((*found.input_schema).clone())
}

fn offered(core_tool: &str, listed: &[String]) -> Vec<String> {
    sorted(listed.iter().filter(|name| !NOT_OFFERED_TO_OUTSIDE_APPS.contains(&(core_tool, name.as_str()))).cloned())
}

fn sorted(names: impl Iterator<Item = String>) -> Vec<String> {
    let mut names: Vec<String> = names.collect();
    names.sort();
    names
}

#[test]
fn every_field_the_core_lists_is_offered_to_outside_apps_but_the_ones_named_as_not() {
    for (tool, core_tool) in READ_BY_THE_CORE_AS {
        let schema = schema_of(tool);
        let properties = schema["properties"].as_object().expect("a schema lists its properties");
        assert_eq!(sorted(properties.keys().cloned()), offered(core_tool, fields_of(core_tool)), "{tool}'s fields");
        assert_eq!(schema["additionalProperties"], false, "{tool}");
    }
}

#[test]
fn every_operation_the_core_lists_is_offered_to_outside_apps_but_import_and_the_plugin_ones() {
    for tool in ["transform_notes", "change_track", "change_clip"] {
        let schema = schema_of(tool);
        let enumerated = schema["properties"]["operation"]["enum"].as_array().expect("an operation enum").iter().map(|name| name.as_str().unwrap().to_string());
        assert_eq!(sorted(enumerated), offered(tool, operations_of(tool)), "{tool}'s operations");
    }
}

#[test]
fn every_field_a_tool_requires_is_one_it_offers() {
    for (tool, _) in READ_BY_THE_CORE_AS {
        let schema = schema_of(tool);
        let required = schema.get("required").and_then(Value::as_array).cloned().unwrap_or_default();
        assert!(required.iter().all(|field| schema["properties"].get(field.as_str().unwrap()).is_some()), "{tool} requires {required:?}");
    }
}
