use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub app_id: String,
    pub product: String,
}

fn text_at<'a>(key: &str, patch: Option<&'a Value>, conf: &'a Value) -> &'a str {
    patch.and_then(|patch| patch[key].as_str()).or_else(|| conf[key].as_str()).unwrap_or_default()
}

pub fn identity_of(conf: &Value, patch: Option<&Value>) -> Identity {
    Identity { app_id: text_at("identifier", patch, conf).to_string(), product: text_at("productName", patch, conf).to_string() }
}
