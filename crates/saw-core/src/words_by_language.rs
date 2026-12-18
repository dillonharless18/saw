use std::collections::BTreeMap;

use crate::lenient_read::ReadOrNot;

pub(crate) type Words = BTreeMap<String, String>;

pub(crate) type ByLanguage = BTreeMap<String, Words>;

pub(crate) type ReadByLanguage = BTreeMap<String, ReadOrNot<BTreeMap<String, ReadOrNot<String>>>>;

pub(crate) fn words_count(all: &ByLanguage) -> usize {
    all.values().map(BTreeMap::len).sum()
}

pub(crate) fn holds_word(all: &ByLanguage, language: &str, word: &str) -> bool {
    all.get(language).is_some_and(|words| words.contains_key(word))
}

pub(crate) fn with_word(all: &ByLanguage, language: &str, word: &str, value: Option<&str>) -> ByLanguage {
    let mut changed = all.clone();
    let words = changed.entry(language.to_string()).or_default();
    match value {
        Some(value) => words.insert(word.to_string(), value.to_string()),
        None => words.remove(word),
    };
    changed.retain(|_, words| !words.is_empty());
    changed
}

pub(crate) fn readable_by(read: ReadByLanguage, is_language: fn(&str) -> bool, keeps: fn(&str, &str) -> bool) -> ByLanguage {
    read.into_iter()
        .filter(|(language, _)| is_language(language))
        .filter_map(|(language, words)| words.read().map(|words| (language, words)))
        .map(|(language, words)| {
            let words: Words = words.into_iter().filter_map(|(word, value)| value.read().filter(|value| keeps(&word, value)).map(|value| (word, value))).collect();
            (language, words)
        })
        .filter(|(_, words)| !words.is_empty())
        .collect()
}
