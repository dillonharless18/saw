use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};

pub fn read_or_default<'de, D: Deserializer<'de>, T: DeserializeOwned + Default>(kept: D) -> Result<T, D::Error> {
    Ok(T::deserialize(serde_json::Value::deserialize(kept)?).unwrap_or_default())
}
