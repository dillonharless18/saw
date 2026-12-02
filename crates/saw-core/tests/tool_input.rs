use saw_core::tool_input::tool_request;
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
    let cases: Vec<Case> = serde_json::from_str(include_str!("tool_input_cases.json")).expect("the shared cases");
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
