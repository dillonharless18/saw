use serde::de::{DeserializeOwned, IgnoredAny};
use serde::{Deserialize, Deserializer};

#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum ReadOrNot<T> {
    Read(T),
    NotRead(IgnoredAny),
}

impl<T> ReadOrNot<T> {
    pub(crate) fn read(self) -> Option<T> {
        match self {
            ReadOrNot::Read(read) => Some(read),
            ReadOrNot::NotRead(_) => None,
        }
    }
}

pub fn read_or_default<'de, D: Deserializer<'de>, T: DeserializeOwned + Default>(kept: D) -> Result<T, D::Error> {
    Ok(ReadOrNot::<T>::deserialize(kept)?.read().unwrap_or_default())
}
