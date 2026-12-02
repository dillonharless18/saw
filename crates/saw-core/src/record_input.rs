use serde::{Deserialize, Serialize};

use crate::Project;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RecordInput {
    #[default]
    Keys,
    Voice,
}

impl Project {
    pub fn record_input(&self) -> RecordInput {
        self.record_input
    }

    pub fn set_record_input(&mut self, input: RecordInput) -> bool {
        let changed = self.record_input != input;
        self.record_input = input;
        changed
    }
}
