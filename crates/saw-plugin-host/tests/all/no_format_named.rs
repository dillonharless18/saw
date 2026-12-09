use std::fs;
use std::path::{Path, PathBuf};

const A_FORMATS_WORDS: [&str; 7] = [
    "AU",
    "AudioUnit",
    "Audio Unit",
    "au:",
    "objc2",
    "AudioToolbox",
    "VST",
];

fn rust_files_under(folder: &Path) -> Vec<PathBuf> {
    fs::read_dir(folder)
        .expect("a readable folder")
        .map(|entry| entry.expect("an entry").path())
        .flat_map(|path| {
            if path.is_dir() {
                rust_files_under(&path)
            } else {
                vec![path]
            }
        })
        .filter(|path| path.extension().is_some_and(|extension| extension == "rs"))
        .collect()
}

fn is_a_word_character(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

fn names(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, _)| {
        let joined = |outside: Option<char>, edge: Option<char>| {
            outside.is_some_and(is_a_word_character) && edge.is_some_and(is_a_word_character)
        };
        !joined(text[..at].chars().next_back(), word.chars().next())
            && !joined(
                text[at + word.len()..].chars().next(),
                word.chars().next_back(),
            )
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
fn nothing_in_the_hosts_interface_or_messages_names_a_plugin_format() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let files = rust_files_under(&source);
    assert!(!files.is_empty());
    for file in files {
        let text = fs::read_to_string(&file).expect("readable source");
        for word in A_FORMATS_WORDS {
            assert!(!names(&text, word), "{} names {word:?}", file.display());
        }
    }
}
