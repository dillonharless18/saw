use std::fs;
use std::path::Path;

const A_FORMATS_WORDS: [&str; 7] = ["AU", "AudioUnit", "Audio Unit", "au:", "objc2", "AudioToolbox", "VST"];
const THE_INTERFACE_ITS_MESSAGES_AND_ITS_LINK: [&str; 11] = [
    "src/plugin.rs",
    "src/host.rs",
    "src/fake.rs",
    "src/wire.rs",
    "src/deadline.rs",
    "src/link/mod.rs",
    "src/link/region.rs",
    "src/link/asker.rs",
    "src/link/answerer.rs",
    "src/link/helper.rs",
    "src/link/serve.rs",
];

fn is_a_word_character(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

fn names(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, _)| {
        let joined = |outside: Option<char>, edge: Option<char>| outside.is_some_and(is_a_word_character) && edge.is_some_and(is_a_word_character);
        !joined(text[..at].chars().next_back(), word.chars().next()) && !joined(text[at + word.len()..].chars().next(), word.chars().next_back())
    })
}

#[test]
fn a_formats_name_is_found_only_as_a_word_of_its_own() {
    assert!(names("load an AU plugin", "AU"));
    assert!(names("\"au:aumu\"", "au:"));
    assert!(names("use objc2::rc", "objc2"));
    assert!(!names("use std::f32::consts::TAU;", "AU"));
    assert!(!names("a beau: fine", "au:"));
}

#[test]
fn nothing_in_the_hosts_interface_its_messages_or_its_link_names_a_plugin_format() {
    for file in THE_INTERFACE_ITS_MESSAGES_AND_ITS_LINK {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
        let text = fs::read_to_string(&path).expect("readable source");
        for word in A_FORMATS_WORDS {
            assert!(!names(&text, word), "{file} names {word:?}");
        }
    }
}
