use serde::{Deserialize, Deserializer, Serialize};

use crate::Project;
use crate::mix::set_reporting_change;
use crate::word_stresses::{LONGEST_STRESSED_WORD, MOST_KEPT_WORD_STRESSES, MOST_STRESSED_SYLLABLES, are_stress_digits, is_keepable_word, is_language, is_stressable, language_checked};
use crate::words_by_language::{ByLanguage, holds_word, readable_by, with_word, words_count};

pub const MOST_STRESS_OVERRIDES: usize = MOST_KEPT_WORD_STRESSES;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct StressOverrides(ByLanguage);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StressOverride {
    language: String,
    word: String,
    digits: Option<String>,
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

impl StressOverrides {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn has_room_for(&self, marked: &StressOverride) -> bool {
        holds_word(&self.0, &marked.language, &marked.word) || marked.digits.is_none() || words_count(&self.0) < MOST_STRESS_OVERRIDES
    }

    fn overridden(&self, marked: StressOverride) -> StressOverrides {
        StressOverrides(with_word(&self.0, &marked.language, &marked.word, marked.digits.as_deref()))
    }
}

impl<'de> Deserialize<'de> for StressOverrides {
    fn deserialize<D: Deserializer<'de>>(kept: D) -> Result<StressOverrides, D::Error> {
        Ok(StressOverrides(readable_by(Deserialize::deserialize(kept)?, is_language, is_stressable)))
    }
}

impl Project {
    pub fn stress_overrides(&self) -> &ByLanguage {
        &self.stress_overrides.0
    }

    pub fn has_room_for_stress_override(&self, marked: &StressOverride) -> bool {
        self.stress_overrides.has_room_for(marked)
    }

    pub fn set_stress_override(&mut self, marked: StressOverride) -> bool {
        let overridden = self.stress_overrides.overridden(marked);
        set_reporting_change(&mut self.stress_overrides, overridden)
    }
}
