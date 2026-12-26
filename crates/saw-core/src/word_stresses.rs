use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

use crate::Project;
use crate::words_by_language::{ReadByLanguage, holds_word, readable_by, with_word, words_count};

pub const MOST_KEPT_WORD_STRESSES: usize = 5_000;
pub const LONGEST_STRESSED_WORD: usize = 48;
pub const MOST_STRESSED_SYLLABLES: usize = 16;

type Stresses = BTreeMap<String, String>;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct WordStresses(BTreeMap<String, Stresses>);

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum WordStressChange {
    Set { word: String, stresses: String },
    Remove { word: String },
    Clear,
}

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

pub(crate) fn is_stressable(word: &str, digits: &str) -> bool {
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

    pub fn with_word_set(&self, language: &str, word: &str, digits: &str) -> Result<WordStresses, String> {
        let language = language_checked(language)?;
        word_typed(word)?;
        stress_typed(digits)?;
        if !holds_word(&self.0, &language, word) && self.count() >= MOST_KEPT_WORD_STRESSES {
            return Err(format!("the list already holds {}, the most it keeps: remove some first", most_kept_shown()));
        }
        Ok(WordStresses(with_word(&self.0, &language, word, Some(digits))))
    }

    pub fn without_word(&self, language: &str, word: &str) -> Result<WordStresses, String> {
        let language = language_checked(language)?;
        Ok(WordStresses(with_word(&self.0, &language, word, None)))
    }

    pub fn changed(&self, language: &str, change: &WordStressChange) -> Result<WordStresses, String> {
        match change {
            WordStressChange::Set { word, stresses } => self.with_word_set(language, word, stresses),
            WordStressChange::Remove { word } => self.without_word(language, word),
            WordStressChange::Clear => self.without_language(language),
        }
    }

    pub fn without_language(&self, language: &str) -> Result<WordStresses, String> {
        let language = language_checked(language)?;
        let mut cleared = self.clone();
        cleared.0.remove(&language);
        Ok(cleared)
    }

    fn readable(read: ReadByLanguage) -> WordStresses {
        WordStresses(readable_by(read, is_language, is_stressable))
    }
}

fn most_kept_shown() -> String {
    let digits = MOST_KEPT_WORD_STRESSES.to_string();
    let (thousands, rest) = digits.split_at(digits.len().saturating_sub(3));
    if thousands.is_empty() { format!("{rest} words") } else { format!("{thousands},{rest} words") }
}

fn word_typed(word: &str) -> Result<(), String> {
    if word.is_empty() {
        return Err("type a word".to_string());
    }
    if word.chars().any(char::is_whitespace) {
        return Err(format!("\"{word}\" is more than one word: type one word"));
    }
    if word.chars().count() > LONGEST_STRESSED_WORD {
        return Err(format!("\"{word}\" is longer than {LONGEST_STRESSED_WORD} letters, the longest word the list keeps"));
    }
    if !is_keepable_word(word) {
        return Err(format!("\"{word}\" has a character a word cannot have: use letters, digits and apostrophes"));
    }
    if word.chars().any(char::is_uppercase) {
        return Err(format!("\"{word}\" has capitals: the list keeps words in lowercase"));
    }
    Ok(())
}

const STRESS_KEY: &str = "a digit per syllable, 1 strong, 2 a bit hard, 0 weak";

fn stress_typed(digits: &str) -> Result<(), String> {
    if digits.is_empty() {
        return Err(format!("type its stress: {STRESS_KEY}"));
    }
    if digits.len() > MOST_STRESSED_SYLLABLES {
        return Err(format!("\"{digits}\" is more than {MOST_STRESSED_SYLLABLES} syllables, the most a word's stress has"));
    }
    if !are_stress_digits(digits) {
        return Err(format!("\"{digits}\" is not a stress: type {STRESS_KEY}"));
    }
    Ok(())
}

impl<'de> Deserialize<'de> for WordStresses {
    fn deserialize<D: Deserializer<'de>>(kept: D) -> Result<WordStresses, D::Error> {
        Ok(WordStresses::readable(BTreeMap::deserialize(kept)?))
    }
}

impl Project {
    pub fn song_stresses(&self) -> &WordStresses {
        &self.song_stresses
    }
}
