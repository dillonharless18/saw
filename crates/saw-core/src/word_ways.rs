use serde::{Deserialize, Deserializer, Serialize};

use crate::Project;
use crate::mix::set_reporting_change;
use crate::word_stresses::{LONGEST_STRESSED_WORD, MOST_KEPT_WORD_STRESSES, MOST_STRESSED_SYLLABLES, is_keepable_word, is_language, language_checked};
use crate::words_by_language::{ByLanguage, holds_word, readable_by, with_word, words_count};

pub const MOST_CHOSEN_WAYS: usize = MOST_KEPT_WORD_STRESSES;

const MOST_SOUNDS: usize = 64;

const CONSONANTS: [&str; 24] = ["B", "CH", "D", "DH", "F", "G", "HH", "JH", "K", "L", "M", "N", "NG", "P", "R", "S", "SH", "T", "TH", "V", "W", "Y", "Z", "ZH"];

const VOWELS: [&str; 15] = ["AA", "AE", "AH", "AO", "AW", "AY", "EH", "ER", "EY", "IH", "IY", "OW", "OY", "UH", "UW"];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct WordWays(ByLanguage);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordWay {
    language: String,
    word: String,
    sounds: Option<String>,
}

impl WordWay {
    pub fn new(language: &str, word: &str, sounds: &str) -> Result<WordWay, String> {
        let language = language_checked(language)?;
        let forgets = sounds.is_empty();
        if !is_keepable_word(word) || !(forgets || are_sounds(sounds)) {
            return Err(format!(
                "\"{word}\" said \"{sounds}\" cannot be chosen: a word is one word of up to {LONGEST_STRESSED_WORD} letters, its way the dictionary's sounds, up to {MOST_SOUNDS} of them and {MOST_STRESSED_SYLLABLES} vowels, each vowel with a stress digit of 0, 1 or 2"
            ));
        }
        Ok(WordWay { language, word: word.to_string(), sounds: (!forgets).then(|| sounds.to_string()) })
    }
}

fn is_vowel(sound: &str) -> bool {
    sound.split_at_checked(sound.len().saturating_sub(1)).is_some_and(|(vowel, digit)| VOWELS.contains(&vowel) && matches!(digit, "0" | "1" | "2"))
}

fn are_sounds(sounds: &str) -> bool {
    let all: Vec<&str> = sounds.split(' ').collect();
    let vowels = all.iter().filter(|sound| is_vowel(sound)).count();
    all.len() <= MOST_SOUNDS && (1..=MOST_STRESSED_SYLLABLES).contains(&vowels) && all.iter().all(|sound| is_vowel(sound) || CONSONANTS.contains(sound))
}

fn is_way(word: &str, sounds: &str) -> bool {
    is_keepable_word(word) && are_sounds(sounds)
}

impl WordWays {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn has_room_for(&self, chosen: &WordWay) -> bool {
        holds_word(&self.0, &chosen.language, &chosen.word) || chosen.sounds.is_none() || words_count(&self.0) < MOST_CHOSEN_WAYS
    }

    fn chosen(&self, chosen: WordWay) -> WordWays {
        WordWays(with_word(&self.0, &chosen.language, &chosen.word, chosen.sounds.as_deref()))
    }
}

impl<'de> Deserialize<'de> for WordWays {
    fn deserialize<D: Deserializer<'de>>(kept: D) -> Result<WordWays, D::Error> {
        Ok(WordWays(readable_by(Deserialize::deserialize(kept)?, is_language, is_way)))
    }
}

impl Project {
    pub fn word_ways(&self) -> &ByLanguage {
        &self.word_ways.0
    }

    pub fn has_room_for_word_way(&self, chosen: &WordWay) -> bool {
        self.word_ways.has_room_for(chosen)
    }

    pub fn set_word_way(&mut self, chosen: WordWay) -> bool {
        let ways = self.word_ways.chosen(chosen);
        set_reporting_change(&mut self.word_ways, ways)
    }
}
