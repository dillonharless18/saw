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

pub const CHECK_COPY: &str = "com.saw.app.check";

pub fn built_as_its_identity_says(identity: &Identity, check_feature_on: bool) -> Result<(), String> {
    match (identity.app_id == CHECK_COPY, check_feature_on) {
        (true, false) => Err(format!("{CHECK_COPY} is built only with the check-copy feature: give tauri.check.conf.json to the Tauri CLI")),
        (false, true) => Err(format!("the check-copy feature goes only into {CHECK_COPY}, not into {}", identity.app_id)),
        _ => Ok(()),
    }
}
