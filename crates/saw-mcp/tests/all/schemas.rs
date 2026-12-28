use saw_core::tool_input::{PLUGIN_OPERATIONS, fields_of, fields_of_each, operations_of};
use serde_json::Value;

const NOT_OFFERED_BESIDES_THE_PLUGIN_OPERATIONS: [(&str, &str); 7] = [
    ("change_clip", "import"),
    ("change_track", "plugin"),
    ("write_notes", "extend"),
    ("transform_notes", "extend"),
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

fn offered_tool(tool: &str) -> rmcp::model::Tool {
    saw_mcp::tools().into_iter().find(|offered| offered.name == tool).unwrap_or_else(|| panic!("saw-mcp offers {tool}"))
}

fn schema_of(tool: &str) -> Value {
    Value::Object((*offered_tool(tool).input_schema).clone())
}

fn not_offered_to_outside_apps(core_tool: &str, name: &str) -> bool {
    NOT_OFFERED_BESIDES_THE_PLUGIN_OPERATIONS.contains(&(core_tool, name)) || (core_tool == "change_track" && PLUGIN_OPERATIONS.contains(&name))
}

fn offered(core_tool: &str, listed: &[String]) -> Vec<String> {
    sorted(listed.iter().filter(|name| !not_offered_to_outside_apps(core_tool, name)).cloned())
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
        let operation = if tool == "transform_notes" { &schema["properties"]["operations"]["items"]["properties"]["operation"] } else { &schema["properties"]["operation"] };
        let enumerated = operation["enum"].as_array().expect("an operation enum").iter().map(|name| name.as_str().unwrap().to_string());
        assert_eq!(sorted(enumerated), offered(tool, operations_of(tool)), "{tool}'s operations");
    }
}

#[test]
fn each_transform_operation_offers_every_field_the_core_lists_for_one() {
    let each = &schema_of("transform_notes")["properties"]["operations"]["items"];
    let properties = each["properties"].as_object().expect("an operation lists its properties");
    assert_eq!(sorted(properties.keys().cloned()), sorted(fields_of_each("transform_notes", "operations").iter().cloned()));
    assert_eq!(each["additionalProperties"], false);
}

#[test]
fn a_transform_offers_at_most_as_many_operations_as_the_core_takes_in_one_call() {
    let operations = &schema_of("transform_notes")["properties"]["operations"];

    assert_eq!(operations["maxItems"], saw_core::MAX_TRANSFORM_OPERATIONS);
}

#[test]
fn every_field_a_tool_requires_is_one_it_offers() {
    for (tool, _) in READ_BY_THE_CORE_AS {
        let schema = schema_of(tool);
        let required = schema.get("required").and_then(Value::as_array).cloned().unwrap_or_default();
        assert!(required.iter().all(|field| schema["properties"].get(field.as_str().unwrap()).is_some()), "{tool} requires {required:?}");
    }
}

fn description_of(tool: &str) -> String {
    offered_tool(tool).description.unwrap_or_else(|| panic!("{tool} has a description")).to_string()
}

fn field_description(tool: &str, field: &str) -> String {
    schema_of(tool)["properties"][field]["description"].as_str().unwrap_or_default().to_string()
}

#[test]
fn outside_apps_are_told_that_track_empty_names_the_master_for_plugin_controls() {
    let told = [
        ("plugin_controls", description_of("plugin_controls")),
        ("plugin_controls's track", field_description("plugin_controls", "track")),
        ("plugin_controls's place", field_description("plugin_controls", "place")),
        ("change_track", description_of("change_track")),
        ("change_track's track", field_description("change_track", "track")),
        ("change_track's amount", field_description("change_track", "amount")),
    ];
    for (what, says) in told {
        let names_the_master = says.contains("with track \"\"") || says.contains("\"\" for an effect on the master");
        assert!(names_the_master, "{what} does not say track \"\" is the master: {says}");
    }
}
