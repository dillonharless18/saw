use super::*;

const INITIALIZE_1: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25"}}"#;
const INITIALIZED_NOTE: &str = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
const OVERVIEW_2: &str = r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"project_overview"}}"#;
const LIST_3: &str = r#"{"jsonrpc":"2.0","id":"three","method":"tools/list"}"#;

fn json(line: &str) -> Value {
    serde_json::from_str(line).unwrap()
}

fn app_lines(sent: &[To]) -> Vec<Value> {
    sent.iter().filter_map(|to| if let To::App(line) = to { Some(json(line)) } else { None }).collect()
}

fn behind_lines(sent: &[To]) -> Vec<Value> {
    sent.iter().filter_map(|to| if let To::Behind(line) = to { Some(json(line)) } else { None }).collect()
}

#[test]
fn what_the_app_sends_goes_behind_unchanged_and_what_comes_back_goes_to_the_app() {
    let mut relay = Relay::default();

    assert_eq!(relay.from_app(OVERVIEW_2), To::Behind(OVERVIEW_2.to_string()));
    assert_eq!(relay.from_app("not json"), To::Behind("not json".to_string()));
    let answer = r#"{"jsonrpc":"2.0","id":2,"result":{}}"#;
    assert_eq!(relay.from_behind(answer), Some(To::App(answer.to_string())));
}

#[test]
fn after_a_change_behind_the_handshake_is_replayed_under_the_helpers_own_id() {
    let mut relay = Relay::default();
    relay.from_app(INITIALIZE_1);
    relay.from_behind(r#"{"jsonrpc":"2.0","id":1,"result":{}}"#);
    relay.from_app(INITIALIZED_NOTE);

    let sent = relay.behind_changed(Server::StandIn);

    let mut initialize = json(INITIALIZE_1);
    initialize["id"] = json!(REPLAYED);
    assert_eq!(behind_lines(&sent), [initialize, json(INITIALIZED_NOTE)]);
    assert_eq!(app_lines(&sent), Vec::<Value>::new());
}

#[test]
fn the_answer_to_the_replayed_handshake_never_reaches_the_app() {
    let mut relay = Relay::default();

    assert_eq!(relay.from_behind(&json!({ "jsonrpc": "2.0", "id": REPLAYED, "result": {} }).to_string()), None);
}

#[test]
fn with_no_handshake_nothing_is_replayed() {
    assert_eq!(Relay::default().behind_changed(Server::Saw), []);
}

#[test]
fn requests_left_waiting_when_saw_goes_away_are_answered_as_lost() {
    let mut relay = Relay::default();
    relay.from_app(OVERVIEW_2);
    relay.from_app(LIST_3);

    let sent = relay.behind_changed(Server::Saw);

    assert_eq!(app_lines(&sent), [
        json!({ "jsonrpc": "2.0", "id": 2, "result": { "content": [{ "type": "text", "text": LOST }], "isError": true } }),
        json!({ "jsonrpc": "2.0", "id": "three", "error": { "code": -32000, "message": LOST } }),
    ]);
    assert_eq!(relay.behind_changed(Server::Saw), [], "answered once");
}

#[test]
fn requests_left_with_the_stand_in_are_answered_as_unreachable() {
    let mut relay = Relay::default();
    relay.from_app(OVERVIEW_2);

    let sent = relay.behind_changed(Server::StandIn);

    assert_eq!(app_lines(&sent)[0]["result"]["content"][0]["text"], json!(UNREACHABLE));
}

#[test]
fn an_answered_request_is_no_longer_waiting() {
    let mut relay = Relay::default();
    relay.from_app(OVERVIEW_2);
    relay.from_app(LIST_3);
    relay.from_behind(r#"{"jsonrpc":"2.0","id":2,"result":{}}"#);

    let sent = relay.behind_changed(Server::Saw);

    assert_eq!(app_lines(&sent).iter().map(|answer| answer["id"].clone()).collect::<Vec<_>>(), [json!("three")]);
}

#[test]
fn a_request_from_saw_with_the_same_id_does_not_count_as_an_answer() {
    let mut relay = Relay::default();
    relay.from_app(OVERVIEW_2);
    relay.from_behind(r#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#);

    assert_eq!(app_lines(&relay.behind_changed(Server::Saw)).len(), 1);
}

#[test]
fn a_second_initialize_starts_the_handshake_afresh() {
    let mut relay = Relay::default();
    relay.from_app(INITIALIZE_1);
    relay.from_app(INITIALIZED_NOTE);
    relay.from_app(r#"{"jsonrpc":"2.0","id":9,"method":"initialize","params":{"protocolVersion":"2026-07-28"}}"#);
    relay.from_behind(r#"{"jsonrpc":"2.0","id":1,"result":{}}"#);
    relay.from_behind(r#"{"jsonrpc":"2.0","id":9,"result":{}}"#);

    let sent = relay.behind_changed(Server::Saw);

    assert_eq!(behind_lines(&sent).len(), 1);
    assert_eq!(behind_lines(&sent)[0]["params"]["protocolVersion"], json!("2026-07-28"));
}

#[test]
fn a_request_the_app_cancelled_is_no_longer_waiting() {
    let mut relay = Relay::default();
    relay.from_app(OVERVIEW_2);
    relay.from_app(LIST_3);
    relay.from_app(r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":2}}"#);

    let sent = relay.behind_changed(Server::Saw);

    assert_eq!(app_lines(&sent).iter().map(|answer| answer["id"].clone()).collect::<Vec<_>>(), [json!("three")]);
}
