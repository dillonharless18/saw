#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Syllable {
    pub text: String,
    pub word_start: bool,
    pub line_end: bool,
}

const SAID_OTHERWISE: &[(&str, &[&str])] = &[
    ("diamond", &["dia", "mond"]),
    ("every", &["ev", "ry"]),
    ("fire", &["fire"]),
    ("our", &["our"]),
    ("i", &["I"]),
];

pub fn syllables_of(words: &str) -> Vec<Syllable> {
    words.lines().flat_map(syllables_of_line).collect()
}

fn syllables_of_line(line: &str) -> Vec<Syllable> {
    let mut sung: Vec<Syllable> = words_of(line)
        .flat_map(|word| {
            syllables_of_word(word)
                .into_iter()
                .enumerate()
                .map(|(place, text)| Syllable { text, word_start: place == 0, line_end: false })
        })
        .collect();
    if let Some(last) = sung.last_mut() {
        last.line_end = true;
    }
    sung
}

fn words_of(line: &str) -> impl Iterator<Item = &str> {
    line.split(|c: char| c.is_whitespace() || c == '-')
        .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|word| !word.is_empty())
}

fn is_vowel(c: char) -> bool {
    "aeiouy".contains(c)
}

fn syllables_of_word(word: &str) -> Vec<String> {
    let lower: Vec<char> = word.chars().map(|c| c.to_ascii_lowercase()).collect();
    let as_said: String = lower.iter().collect();
    if let Some((_, said)) = SAID_OTHERWISE.iter().find(|(written, _)| *written == as_said) {
        return said.iter().map(|part| part.to_string()).collect();
    }
    let cuts = cuts_of(&lower);
    let letters: Vec<char> = word.chars().collect();
    let bounds: Vec<usize> = [0].into_iter().chain(cuts).chain([letters.len()]).collect();
    bounds.windows(2).map(|pair| letters[pair[0]..pair[1]].iter().collect()).collect()
}

fn ends_in_le(lower: &[char]) -> bool {
    matches!(lower, [.., before, 'l', 'e'] if !is_vowel(*before))
}

fn vowel_groups(lower: &[char]) -> Vec<(usize, usize)> {
    let mut groups: Vec<(usize, usize)> = Vec::new();
    for (at, &c) in lower.iter().enumerate() {
        match groups.last_mut() {
            Some((_, end)) if is_vowel(c) && *end == at => *end = at + 1,
            _ if is_vowel(c) => groups.push((at, at + 1)),
            _ => {}
        }
    }
    groups
}

fn cuts_of(lower: &[char]) -> Vec<usize> {
    let len = lower.len();
    let le = ends_in_le(lower);
    let mut groups = vowel_groups(lower);
    let silent_e = groups.len() > 1 && lower.last() == Some(&'e') && !le && groups.last() == Some(&(len - 1, len));
    if silent_e {
        groups.pop();
    }
    groups
        .windows(2)
        .map(|pair| {
            let ((_, end), (start, _)) = (pair[0], pair[1]);
            match () {
                _ if le && start == len - 1 => start - 2,
                _ if start - end > 1 => end + (start - end) / 2,
                _ => end,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_silent_final_e_makes_no_syllable() {
        assert_eq!(syllables_of_word("above"), ["a", "bove"]);
        assert_eq!(syllables_of_word("star"), ["star"]);
    }

    #[test]
    fn a_consonant_then_le_ends_its_own_syllable() {
        assert_eq!(syllables_of_word("little"), ["lit", "tle"]);
        assert_eq!(syllables_of_word("twinkle"), ["twin", "kle"]);
    }

    #[test]
    fn some_words_are_said_otherwise() {
        assert_eq!(syllables_of_word("Every"), ["ev", "ry"]);
        assert_eq!(syllables_of_word("i"), ["I"]);
    }

    #[test]
    fn a_hyphen_parts_words() {
        let sung: Vec<String> = syllables_of("well-known").into_iter().map(|s| s.text).collect();
        assert_eq!(sung, ["well", "known"]);
    }
}
