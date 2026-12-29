use serde::{Deserialize, Deserializer, Serialize};

use crate::Project;
use crate::mix::set_reporting_change;
use crate::word_stresses::{LONGEST_STRESSED_WORD, MOST_KEPT_WORD_STRESSES, MOST_STRESSED_SYLLABLES, is_language, is_keepable_word, language_checked};
use crate::words_by_language::{ByLanguage, Words, holds_word, readable_by, with_word, words_count};

const SYLLABLE_MARK: char = '-';

const CLIPPING_MARK: char = '\'';

pub const MOST_SPLIT_WORDS: usize = MOST_KEPT_WORD_STRESSES;

const MOST_TYPED_SYLLABLES: usize = MOST_STRESSED_SYLLABLES;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct SyllableSplits(ByLanguage);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyllableSplit {
    language: String,
    word: String,
    syllables: Option<String>,
}

impl SyllableSplit {
    pub fn new(language: &str, word: &str, syllables: &str) -> Result<SyllableSplit, String> {
        let language = language_checked(language)?;
        let from_the_notes = syllables.is_empty();
        if !is_keepable_word(word) || !(from_the_notes || spells(word, syllables)) {
            return Err(format!(
                "\"{syllables}\" cannot be the syllables of \"{word}\": a word is one word of up to {LONGEST_STRESSED_WORD} letters, split by hyphens into up to {MOST_TYPED_SYLLABLES} syllables that spell it"
            ));
        }
        Ok(SyllableSplit { language, word: word.to_string(), syllables: (!from_the_notes).then(|| syllables.to_string()) })
    }
}

fn spells(word: &str, syllables: &str) -> bool {
    let parts: Vec<&str> = syllables.split(SYLLABLE_MARK).collect();
    parts.len() <= MOST_TYPED_SYLLABLES && parts.iter().all(|part| is_sounded(part)) && parts.concat() == word
}

fn is_sounded(syllable: &str) -> bool {
    syllable.chars().any(char::is_alphanumeric)
}

fn is_split(word: &str, syllables: &str) -> bool {
    is_keepable_word(word) && spells(word, syllables)
}

fn unclipped(text: &str) -> &str {
    text.trim_matches(CLIPPING_MARK)
}

fn split_under_its_bare_word(word: &str, syllables: &str) -> Option<(String, String)> {
    let (bare, syllables) = (unclipped(word), unclipped(syllables));
    is_split(bare, syllables).then(|| (bare.to_string(), syllables.to_string()))
}

fn with_clipped_words_moved_to_their_bare_words(words: Words) -> Words {
    let (bare, clipped): (Words, Words) = words.into_iter().partition(|(word, _)| unclipped(word) == word);
    clipped.iter().filter_map(|(word, syllables)| split_under_its_bare_word(word, syllables)).fold(bare, |mut kept, (word, syllables)| {
        kept.entry(word).or_insert(syllables);
        kept
    })
}

fn read_as_saved_today(read: ByLanguage) -> ByLanguage {
    read.into_iter().map(|(language, words)| (language, with_clipped_words_moved_to_their_bare_words(words))).filter(|(_, words)| !words.is_empty()).collect()
}

impl SyllableSplits {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn has_room_for(&self, typed: &SyllableSplit) -> bool {
        holds_word(&self.0, &typed.language, &typed.word) || typed.syllables.is_none() || words_count(&self.0) < MOST_SPLIT_WORDS
    }

    fn typed(&self, typed: SyllableSplit) -> SyllableSplits {
        SyllableSplits(with_word(&self.0, &typed.language, &typed.word, typed.syllables.as_deref()))
    }
}

impl<'de> Deserialize<'de> for SyllableSplits {
    fn deserialize<D: Deserializer<'de>>(kept: D) -> Result<SyllableSplits, D::Error> {
        Ok(SyllableSplits(read_as_saved_today(readable_by(Deserialize::deserialize(kept)?, is_language, is_split))))
    }
}

impl Project {
    pub fn syllable_splits(&self) -> &ByLanguage {
        &self.syllable_splits.0
    }

    pub fn has_room_for_syllable_split(&self, typed: &SyllableSplit) -> bool {
        self.syllable_splits.has_room_for(typed)
    }

    pub fn set_syllable_split(&mut self, typed: SyllableSplit) -> bool {
        let split = self.syllable_splits.typed(typed);
        set_reporting_change(&mut self.syllable_splits, split)
    }
}
