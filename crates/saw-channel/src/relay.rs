use serde_json::{Value, json};

use crate::unreachable::UNREACHABLE;

pub const REPLAYED: &str = "saw-helper-replayed-handshake";

pub const LOST: &str = "SAW closed the connection before answering, so whether this was done is not known. Once SAW is \
open with Let AI Apps Connect on, read the project again before asking for anything more.";

const TOOL_CALL: &str = "tools/call";
const INITIALIZE: &str = "initialize";
const INITIALIZED: &str = "notifications/initialized";
const CANCELLED: &str = "notifications/cancelled";
const SERVER_ERROR: i64 = -32000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum To {
    App(String),
    Behind(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Server {
    Saw,
    StandIn,
}

#[derive(Debug, Default)]
pub struct Relay {
    handshake: Vec<Value>,
    waiting: Vec<(Value, String)>,
}

fn method(message: &Value) -> Option<&str> {
    message.get("method").and_then(Value::as_str)
}

fn is_answer(message: &Value) -> bool {
    message.get("method").is_none()
}

impl Relay {
    pub fn from_app(&mut self, line: &str) -> To {
        if let Ok(message) = serde_json::from_str::<Value>(line) {
            self.remember(message);
        }
        To::Behind(line.to_string())
    }

    fn remember(&mut self, message: Value) {
        if let (Some(id), Some(asked)) = (message.get("id"), method(&message)) {
            self.waiting.push((id.clone(), asked.to_string()));
        }
        match method(&message) {
            Some(INITIALIZE) => self.handshake = vec![message],
            Some(INITIALIZED) => self.handshake.push(message),
            Some(CANCELLED) => self.waiting.retain(|(waiting, _)| Some(waiting) != message.pointer("/params/requestId")),
            _ => {}
        }
    }

    pub fn from_behind(&mut self, line: &str) -> Option<To> {
        let Ok(message) = serde_json::from_str::<Value>(line) else {
            return Some(To::App(line.to_string()));
        };
        if is_answer(&message) && message.get("id") == Some(&json!(REPLAYED)) {
            return None;
        }
        if let Some(id) = message.get("id").filter(|_| is_answer(&message)) {
            self.waiting.retain(|(waiting, _)| waiting != id);
        }
        Some(To::App(line.to_string()))
    }

    pub fn behind_changed(&mut self, was: Server) -> Vec<To> {
        let words = match was {
            Server::Saw => LOST,
            Server::StandIn => UNREACHABLE,
        };
        let answered = self.waiting.drain(..).map(|(id, asked)| To::App(left_unanswered(&id, &asked, words)));
        let replayed = self.handshake.iter().map(|message| To::Behind(replayed(message)));
        answered.chain(replayed).collect()
    }
}

fn replayed(message: &Value) -> String {
    let mut message = message.clone();
    if let Some(id) = message.get_mut("id") {
        *id = json!(REPLAYED);
    }
    message.to_string()
}

fn left_unanswered(id: &Value, asked: &str, words: &str) -> String {
    let answer = if asked == TOOL_CALL {
        json!({ "jsonrpc": "2.0", "id": id, "result": { "content": [{ "type": "text", "text": words }], "isError": true } })
    } else {
        json!({ "jsonrpc": "2.0", "id": id, "error": { "code": SERVER_ERROR, "message": words } })
    };
    answer.to_string()
}

#[cfg(test)]
mod tests;
