use std::fs;
use std::path::{Path, PathBuf};

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

#[derive(Debug, PartialEq)]
struct Ban {
    list: String,
    entry: String,
}

fn without_spaces_or_trailing_comma(line: &str) -> String {
    line.split_whitespace().collect::<String>().trim_end_matches(',').to_string()
}

fn bans(config: &str) -> Vec<Ban> {
    let mut list = String::new();
    let mut found = Vec::new();
    for line in config.lines().map(without_spaces_or_trailing_comma) {
        match line.split_once("=[") {
            Some((name, _)) if !line.starts_with('{') => list = name.to_string(),
            _ if line.starts_with("{path=") => found.push(Ban { list: list.clone(), entry: line }),
            _ => {}
        }
    }
    found
}

fn paths_named_in(config: &str) -> usize {
    config.split_whitespace().collect::<String>().matches("path=\"").count()
}

fn bans_missing_from(root: &str, own: &str) -> Vec<Ban> {
    let kept = bans(own);
    bans(root).into_iter().filter(|ban| !kept.contains(ban)).collect()
}

#[test]
fn a_ban_is_missing_unless_the_same_list_holds_it_word_for_word() {
    let root = "disallowed-methods = [\n    { path = \"a\", reason = \"r\" },\n    { path = \"b\", reason = \"r\" },\n]\n";
    let own = "disallowed-methods = [\n    { path = \"a\",  reason = \"r\" }\n,    { path = \"b\", reason = \"other\" },\n]\ndisallowed-types = [\n    { path = \"b\", reason = \"r\" },\n]\n";

    assert_eq!(bans_missing_from(root, own), [Ban { list: "disallowed-methods".to_string(), entry: "{path=\"b\",reason=\"r\"}".to_string() }]);
    assert!(bans_missing_from(root, root).is_empty());
}

#[test]
fn a_ban_written_over_several_lines_is_not_read_as_one() {
    let root = "disallowed-methods = [\n    { path = \"a\", reason = \"r\" },\n    {\n        path = \"b\",\n        reason = \"r\",\n    },\n]\n";

    assert_ne!(bans(root).len(), paths_named_in(root));
}

#[test]
fn every_crates_own_clippy_file_keeps_every_ban_of_the_root_file() {
    let root = workspace();
    let root_bans = fs::read_to_string(root.join("clippy.toml")).unwrap();
    assert_eq!(bans(&root_bans).len(), paths_named_in(&root_bans), "write each ban of clippy.toml on one line, so this test can read it");
    let crates = fs::read_dir(root.join("crates")).unwrap().map(|entry| entry.unwrap().path()).chain([root.join("src-tauri")]);
    let missing: Vec<String> = crates
        .map(|folder| folder.join("clippy.toml"))
        .filter(|own| own.is_file())
        .flat_map(|own| {
            let name = own.strip_prefix(&root).unwrap().display().to_string();
            bans_missing_from(&root_bans, &fs::read_to_string(&own).unwrap()).into_iter().map(move |ban| format!("{name}: {} {}", ban.list, ban.entry)).collect::<Vec<_>>()
        })
        .collect();
    assert!(missing.is_empty(), "Clippy reads only the clippy.toml nearest a crate, so a crate's own file drops every root ban it does not repeat: {missing:?}");
}
