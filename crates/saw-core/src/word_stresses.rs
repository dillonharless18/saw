use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

use crate::Project;
use crate::lenient_read::ReadOrNot;
use crate::mix::set_reporting_change;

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
        if !is_stressable_word(word) || !(clears || are_stress_digits(digits)) {
            return Err(format!(
                "\"{word}\" stressed \"{digits}\" cannot be marked: a word is one word of up to {LONGEST_STRESSED_WORD} letters, its stresses up to {MOST_STRESSED_SYLLABLES} digits of 1, 2 or 0"
            ));
        }
        Ok(StressOverride { language, word: word.to_string(), digits: (!clears).then(|| digits.to_string()) })
    }
}

fn language_checked(language: &str) -> Result<String, String> {
    if is_language(language) {
        Ok(language.to_string())
    } else {
        Err(format!("\"{language}\" is not a language: a language is named by two or three lowercase letters"))
    }
}

fn is_language(language: &str) -> bool {
    (2..=3).contains(&language.len()) && language.chars().all(|c| c.is_ascii_lowercase())
}

fn is_stressable(word: &str, digits: &str) -> bool {
    is_stressable_word(word) && are_stress_digits(digits)
}

fn is_stressable_word(word: &str) -> bool {
    (1..=LONGEST_STRESSED_WORD).contains(&word.chars().count()) && word.chars().all(|c| c.is_alphanumeric() || c == '\'')
}

fn are_stress_digits(digits: &str) -> bool {
    (1..=MOST_STRESSED_SYLLABLES).contains(&digits.len()) && digits.chars().all(|c| matches!(c, '0' | '1' | '2'))
}

impl WordStresses {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn count(&self) -> usize {
        self.0.values().map(BTreeMap::len).sum()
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

    fn has_room_for(&self, marked: &StressOverride) -> bool {
        let already = self.0.get(&marked.language).is_some_and(|words| words.contains_key(&marked.word));
        already || marked.digits.is_none() || self.count() < MOST_KEPT_WORD_STRESSES
    }

    fn overridden(&self, marked: StressOverride) -> WordStresses {
        let mut overridden = self.clone();
        let words = overridden.0.entry(marked.language).or_default();
        match marked.digits {
            Some(digits) => words.insert(marked.word, digits),
            None => words.remove(&marked.word),
        };
        overridden.0.retain(|_, words| !words.is_empty());
        overridden
    }

    fn readable(read: BTreeMap<String, ReadOrNot<BTreeMap<String, ReadOrNot<String>>>>) -> WordStresses {
        let readable = read
            .into_iter()
            .filter(|(language, _)| is_language(language))
            .filter_map(|(language, words)| words.read().map(|words| (language, words)))
            .map(|(language, words)| {
                let words: Stresses = words
                    .into_iter()
                    .filter_map(|(word, digits)| digits.read().filter(|digits| is_stressable(&word, digits)).map(|digits| (word, digits)))
                    .collect();
                (language, words)
            })
            .filter(|(_, words)| !words.is_empty())
            .collect();
        WordStresses(readable)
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
