use saw_core::tool_input::{fields_of, fields_read_for, operations_of, tool_request};
use saw_core::SOUNDS;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Case {
    tool: String,
    fields: Value,
    said: String,
    request: Option<Value>,
    refusal: Option<String>,
}

#[derive(Deserialize)]
struct PlaceholderCase {
    tool: String,
    sent: Value,
    fields: Value,
}

fn as_the_page_reads_it(value: Value) -> Value {
    match value {
        Value::Number(number) => match number.as_f64() {
            Some(whole) if whole.fract() == 0.0 => json!(whole as i64),
            _ => Value::Number(number),
        },
        Value::Array(items) => Value::Array(items.into_iter().map(as_the_page_reads_it).collect()),
        Value::Object(fields) => Value::Object(fields.into_iter().map(|(name, value)| (name, as_the_page_reads_it(value))).collect()),
        other => other,
    }
}

#[test]
fn every_tool_call_the_page_tests_send_gets_the_request_or_the_refusal_the_page_gave_before_the_checks_moved() {
    let cases: Vec<Case> = serde_json::from_str(include_str!("../tool_input_cases.json")).expect("the shared cases");
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|case| {
            let expected = match (&case.request, &case.refusal) {
                (Some(request), None) => Ok(as_the_page_reads_it(request.clone())),
                (None, Some(refusal)) => Err(refusal.clone()),
                _ => panic!("a case gives a request or a refusal: {} {}", case.tool, case.said),
            };
            let got = tool_request(&case.tool, &case.fields, &case.said).map(as_the_page_reads_it);
            (got != expected).then(|| format!("{} {}\n  expected {expected:?}\n  got      {got:?}", case.tool, case.said))
        })
        .collect();
    assert!(wrong.is_empty(), "{} of {} cases differ:\n{}", wrong.len(), cases.len(), wrong.join("\n"));
}

#[test]
fn a_tool_there_is_not_is_refused() {
    assert_eq!(tool_request("play", &json!({}), "{}"), Err("INVALID_INPUT: there is no tool \"play\".".to_string()));
}

#[test]
fn every_placeholder_the_table_names_is_read_as_the_page_reads_it() {
    let cases: Vec<PlaceholderCase> = serde_json::from_str(include_str!("../placeholder_cases.json")).expect("the shared placeholder cases");
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|case| {
            let got = fields_read_for(&case.tool, &case.sent);
            (got != case.fields).then(|| format!("{} {}\n  expected {}\n  got      {got}", case.tool, case.sent, case.fields))
        })
        .collect();
    assert!(wrong.is_empty(), "{} of {} cases differ:\n{}", wrong.len(), cases.len(), wrong.join("\n"));
}

#[test]
fn what_a_refusal_tells_the_caller_to_send_is_not_refused_once_read() {
    let clear_the_key = json!({ "key_root": "none", "key_scale": "unchanged" });
    let mute_and_leave_the_rest = json!({ "track": "Synth", "muted": "on", "soloed": "unchanged", "volume": -1 });

    let settings = tool_request("set_project", &fields_read_for("set_project", &clear_the_key), "{}");
    let mix = tool_request("mix_track", &fields_read_for("mix_track", &mute_and_leave_the_rest), "{}");

    assert_eq!(settings.map(|asked| asked["clearKey"].clone()), Ok(json!(true)));
    assert_eq!(mix, Ok(json!({ "track": "Synth", "muted": true, "soloed": null, "volumePercent": null })));
}

#[test]
fn a_tool_there_is_not_has_its_fields_read_as_given() {
    let fields = json!({ "track": "", "volume": -1 });

    assert_eq!(fields_read_for("play", &fields), fields);
}

const TOOLS_THE_CORE_READS: [&str; 13] = [
    "read_region",
    "write_notes",
    "copy_bars",
    "transform_notes",
    "set_project",
    "change_track",
    "change_clip",
    "mix_track",
    "set_view",
    "set_notes_behind",
    "set_aside_proposals",
    "pick_variation",
    "plugin_controls",
];

fn every_field_an_operation_could_take(tool: &str, operation: &str) -> Value {
    match tool {
        "set_aside_proposals" if operation == "list" => json!({ "proposal": null }),
        "change_track" => json!({ "track": "Bass", "name": "Bass 2", "sound": SOUNDS[0].id(), "amount": 1, "setting": "volume", "points": [], "plugin": "au:aumu:Smpl:ACME", "sound_settings": "breath 0.3", "controls": "Cutoff 800" }),
        "change_clip" => json!({ "track": "Bass", "bar": 2, "name": "Fill", "to_bar": 3, "start_bar": 2, "end_bar": 4, "to_track": "Lead", "seconds": 1.5 }),
        "transform_notes" => json!({ "target": "bars", "track": "Bass", "start_bar": 1, "end_bar": 2, "operations": [{ "operation": operation, "semitones": 1, "step": "1/8", "count": 1, "velocity": 10, "percent": 50 }], "extend": false, "summary": "Changed." }),
        "set_aside_proposals" => json!({ "proposal": 1 }),
        other => panic!("{other} has no operations to try"),
    }
}

fn read_as(tool: &str, operation: &str) -> Result<Value, String> {
    let mut fields = every_field_an_operation_could_take(tool, operation);
    if fields.get("operations").is_none() {
        fields["operation"] = json!(operation);
    }
    tool_request(tool, &fields, &fields.to_string())
}

#[test]
fn every_tool_the_core_reads_lists_its_fields() {
    let unlisted: Vec<&str> = TOOLS_THE_CORE_READS.into_iter().filter(|tool| fields_of(tool).is_empty()).collect();
    assert!(unlisted.is_empty(), "no fields listed for {unlisted:?}");
    assert!(fields_of("play").is_empty());
}

#[test]
fn every_operation_listed_is_one_the_core_reads_and_one_not_listed_is_refused() {
    let with_operations: Vec<&str> = TOOLS_THE_CORE_READS.into_iter().filter(|tool| !operations_of(tool).is_empty()).collect();
    assert_eq!(with_operations, ["transform_notes", "change_track", "change_clip", "set_aside_proposals"]);
    for tool in with_operations {
        for operation in operations_of(tool) {
            assert!(read_as(tool, operation).is_ok(), "{tool} {operation} was refused: {:?}", read_as(tool, operation));
        }
        assert!(read_as(tool, "tidy_up").is_err(), "{tool} read an operation it does not list");
    }
}

#[test]
fn every_field_sent_in_a_shared_case_the_core_reads_is_listed_for_its_tool() {
    let cases: Vec<Case> = serde_json::from_str(include_str!("../tool_input_cases.json")).expect("the shared cases");
    let unlisted: Vec<String> = cases
        .iter()
        .filter(|case| case.request.is_some())
        .flat_map(|case| case.fields.as_object().into_iter().flat_map(|fields| fields.keys()).map(move |field| (case.tool.as_str(), field.as_str())))
        .filter(|(tool, field)| !fields_of(tool).iter().any(|listed| listed == field))
        .map(|(tool, field)| format!("{tool}.{field}"))
        .collect();
    assert!(unlisted.is_empty(), "sent but not listed: {unlisted:?}");
}
