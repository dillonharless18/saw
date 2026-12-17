use serde::{Deserialize, Serialize};

use crate::Project;
use crate::mix::set_reporting_change;

pub const LONGEST_LENS_ID: usize = 40;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct LensId(String);

impl LensId {
    pub fn new(id: &str) -> Result<LensId, String> {
        if is_lens_word(id) {
            Ok(LensId(id.to_string()))
        } else {
            Err(format!("\"{id}\" is not a lens: a lens is named by up to {LONGEST_LENS_ID} lowercase letters and dashes"))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_lens_word(id: &str) -> bool {
    id.len() <= LONGEST_LENS_ID
        && id.starts_with(|c: char| c.is_ascii_lowercase())
        && id.chars().all(|c| c.is_ascii_lowercase() || c == '-')
}

impl TryFrom<String> for LensId {
    type Error = String;

    fn try_from(id: String) -> Result<LensId, String> {
        LensId::new(&id)
    }
}

impl From<LensId> for String {
    fn from(lens: LensId) -> String {
        lens.0
    }
}

impl Project {
    pub fn lens(&self) -> Option<&LensId> {
        self.lens.as_ref()
    }

    pub fn set_lens(&mut self, lens: Option<LensId>) -> bool {
        set_reporting_change(&mut self.lens, lens)
    }
}
