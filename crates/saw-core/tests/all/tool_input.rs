use saw_core::tool_input::{fields_read_for, tool_request};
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
