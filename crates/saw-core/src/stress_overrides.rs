use std::collections::BTreeMap;

use crate::Project;
use crate::mix::set_reporting_change;
use crate::word_stresses::{LONGEST_STRESSED_WORD, MOST_STRESSED_SYLLABLES, are_stress_digits, is_keepable_word, language_checked};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StressOverride {
    pub(crate) language: String,
    pub(crate) word: String,
    pub(crate) digits: Option<String>,
}

impl StressOverride {
    pub fn new(language: &str, word: &str, digits: &str) -> Result<StressOverride, String> {
        let language = language_checked(language)?;
        let clears = digits.is_empty();
        if !is_keepable_word(word) || !(clears || are_stress_digits(digits)) {
            return Err(format!(
                "\"{word}\" stressed \"{digits}\" cannot be marked: a word is one word of up to {LONGEST_STRESSED_WORD} letters, its stresses up to {MOST_STRESSED_SYLLABLES} digits of 1, 2 or 0"
            ));
        }
        Ok(StressOverride { language, word: word.to_string(), digits: (!clears).then(|| digits.to_string()) })
    }
}

impl Project {
    pub fn stress_overrides(&self) -> &BTreeMap<String, BTreeMap<String, String>> {
        self.stress_overrides.by_language()
    }

    pub fn has_room_for_stress_override(&self, marked: &StressOverride) -> bool {
        self.stress_overrides.has_room_for(marked)
    }

    pub fn set_stress_override(&mut self, marked: StressOverride) -> bool {
        let overridden = self.stress_overrides.overridden(marked);
        set_reporting_change(&mut self.stress_overrides, overridden)
    }
}
