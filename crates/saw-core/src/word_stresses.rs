use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

use crate::Project;
use crate::stress_overrides::StressOverride;
use crate::words_by_language::{ReadByLanguage, holds_word, readable_by, with_word, words_count};

pub const MOST_KEPT_WORD_STRESSES: usize = 5_000;
pub const LONGEST_STRESSED_WORD: usize = 48;
pub const MOST_STRESSED_SYLLABLES: usize = 16;

type Stresses = BTreeMap<String, String>;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct WordStresses(BTreeMap<String, Stresses>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StressesToKeep {
    language: String,
    stresses: Stresses,
}

impl StressesToKeep {
    pub fn new(language: &str, stresses: Stresses) -> Result<StressesToKeep, String> {
        let language = language_checked(language)?;
        let stresses = stresses.into_iter().filter(|(word, digits)| is_stressable(word, digits)).collect();
        Ok(StressesToKeep { language, stresses })
    }
}

pub(crate) fn language_checked(language: &str) -> Result<String, String> {
    if is_language(language) {
        Ok(language.to_string())
    } else {
        Err(format!("\"{language}\" is not a language: a language is named by two or three lowercase letters"))
    }
}

pub(crate) fn is_language(language: &str) -> bool {
    (2..=3).contains(&language.len()) && language.chars().all(|c| c.is_ascii_lowercase())
}

fn is_stressable(word: &str, digits: &str) -> bool {
    is_keepable_word(word) && are_stress_digits(digits)
}

pub(crate) fn is_keepable_word(word: &str) -> bool {
    (1..=LONGEST_STRESSED_WORD).contains(&word.chars().count()) && word.chars().all(|c| c.is_alphanumeric() || c == '\'')
}

pub(crate) fn are_stress_digits(digits: &str) -> bool {
    (1..=MOST_STRESSED_SYLLABLES).contains(&digits.len()) && digits.chars().all(|c| matches!(c, '0' | '1' | '2'))
}

impl WordStresses {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn count(&self) -> usize {
        words_count(&self.0)
    }

    pub fn in_language(&self, language: &str) -> Stresses {
        self.0.get(language).cloned().unwrap_or_default()
    }

    pub fn kept(&self, keep: StressesToKeep) -> WordStresses {
        let room = MOST_KEPT_WORD_STRESSES.saturating_sub(self.count());
        let mut kept = self.clone();
        let words = kept.0.entry(keep.language).or_default();
        let new: Vec<(String, String)> = keep.stresses.into_iter().filter(|(word, _)| !words.contains_key(word)).take(room).collect();
        words.extend(new);
        kept.0.retain(|_, words| !words.is_empty());
        kept
    }

    pub fn joined(&self, other: &WordStresses) -> WordStresses {
        other.0.iter().fold(self.clone(), |joined, (language, stresses)| {
            joined.kept(StressesToKeep { language: language.clone(), stresses: stresses.clone() })
        })
    }

    pub fn holds_every_word_of(&self, other: &WordStresses) -> bool {
        other.0.iter().all(|(language, words)| self.0.get(language).is_some_and(|held| words.keys().all(|word| held.contains_key(word))))
    }

    pub(crate) fn by_language(&self) -> &BTreeMap<String, Stresses> {
        &self.0
    }

    pub(crate) fn has_room_for(&self, marked: &StressOverride) -> bool {
        holds_word(&self.0, &marked.language, &marked.word) || marked.digits.is_none() || self.count() < MOST_KEPT_WORD_STRESSES
    }

    pub(crate) fn overridden(&self, marked: StressOverride) -> WordStresses {
        WordStresses(with_word(&self.0, &marked.language, &marked.word, marked.digits.as_deref()))
    }

    fn readable(read: ReadByLanguage) -> WordStresses {
        WordStresses(readable_by(read, is_language, is_stressable))
    }
}

impl<'de> Deserialize<'de> for WordStresses {
    fn deserialize<D: Deserializer<'de>>(kept: D) -> Result<WordStresses, D::Error> {
        Ok(WordStresses::readable(BTreeMap::deserialize(kept)?))
    }
}

impl Project {
    pub fn word_stresses_to_move(&self) -> &WordStresses {
        &self.word_stresses_to_move
    }

    pub(crate) fn word_stresses_moved_out(&mut self) {
        self.word_stresses_to_move = WordStresses::default();
    }
}
