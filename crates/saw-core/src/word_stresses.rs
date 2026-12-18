use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

use crate::Project;
use crate::lenient_read::ReadOrNot;

pub const MOST_KEPT_WORD_STRESSES: usize = 5_000;
pub const LONGEST_STRESSED_WORD: usize = 48;
pub const MOST_STRESSED_SYLLABLES: usize = 16;

type Stresses = BTreeMap<String, String>;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub(crate) struct WordStresses(BTreeMap<String, Stresses>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StressesToKeep {
    language: String,
    stresses: Stresses,
}

impl StressesToKeep {
    pub fn new(language: &str, stresses: Stresses) -> Result<StressesToKeep, String> {
        if !is_language(language) {
            return Err(format!("\"{language}\" is not a language: a language is named by two or three lowercase letters"));
        }
        if let Some((word, digits)) = stresses.iter().find(|(word, digits)| !is_stressable(word, digits)) {
            return Err(format!(
                "\"{word}\": \"{digits}\" is not a word's stresses: a word of up to {LONGEST_STRESSED_WORD} letters, numbers and apostrophes, \
                 and up to {MOST_STRESSED_SYLLABLES} digits, 1 stressed, 2 half stressed, 0 unstressed"
            ));
        }
        Ok(StressesToKeep { language: language.to_string(), stresses })
    }
}

fn is_language(language: &str) -> bool {
    (2..=3).contains(&language.len()) && language.chars().all(|c| c.is_ascii_lowercase())
}

fn is_stressable(word: &str, digits: &str) -> bool {
    let letters = word.chars().count();
    (1..=LONGEST_STRESSED_WORD).contains(&letters)
        && word.chars().all(|c| c.is_alphanumeric() || c == '\'')
        && (1..=MOST_STRESSED_SYLLABLES).contains(&digits.len())
        && digits.chars().all(|c| matches!(c, '0' | '1' | '2'))
}

impl WordStresses {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn count(&self) -> usize {
        self.0.values().map(BTreeMap::len).sum()
    }

    fn in_language(&self, language: &str) -> Stresses {
        self.0.get(language).cloned().unwrap_or_default()
    }

    fn kept(&self, keep: StressesToKeep) -> WordStresses {
        let room = MOST_KEPT_WORD_STRESSES.saturating_sub(self.count());
        let mut kept = self.clone();
        let words = kept.0.entry(keep.language).or_default();
        let new: Vec<(String, String)> = keep.stresses.into_iter().filter(|(word, _)| !words.contains_key(word)).take(room).collect();
        words.extend(new);
        kept.0.retain(|_, words| !words.is_empty());
        kept
    }

    fn readable(read: BTreeMap<String, BTreeMap<String, ReadOrNot<String>>>) -> WordStresses {
        let readable = read
            .into_iter()
            .filter(|(language, _)| is_language(language))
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
    pub fn word_stresses(&self, language: &str) -> BTreeMap<String, String> {
        self.word_stresses.in_language(language)
    }

    pub fn keep_word_stresses(&mut self, keep: StressesToKeep) -> bool {
        let kept = self.word_stresses.kept(keep);
        let changed = kept != self.word_stresses;
        self.word_stresses = kept;
        changed
    }
}
