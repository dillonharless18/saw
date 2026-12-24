use std::fs;
use std::path::{Path, PathBuf};

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

fn bans(config: &str) -> impl Iterator<Item = &str> {
    config.lines().map(str::trim).filter(|line| line.starts_with("{ path = "))
}

fn bans_missing_from<'a>(root: &'a str, own: &str) -> Vec<&'a str> {
    bans(root).filter(|ban| !bans(own).any(|kept| kept == *ban)).collect()
}

#[test]
fn a_ban_is_missing_unless_the_crates_file_holds_it_word_for_word() {
    let root = "disallowed-methods = [\n    { path = \"a\", reason = \"r\" },\n    { path = \"b\", reason = \"r\" },\n]\n";
    let own = "disallowed-methods = [\n    { path = \"a\", reason = \"r\" },\n    { path = \"b\", reason = \"other\" },\n    { path = \"c\", reason = \"r\" },\n]\n";

    assert_eq!(bans_missing_from(root, own), ["{ path = \"b\", reason = \"r\" },"]);
    assert!(bans_missing_from(root, root).is_empty());
}

#[test]
fn every_crates_own_clippy_file_keeps_every_ban_of_the_root_file() {
    let root = workspace();
    let root_bans = fs::read_to_string(root.join("clippy.toml")).unwrap();
    let crates = fs::read_dir(root.join("crates")).unwrap().map(|entry| entry.unwrap().path()).chain([root.join("src-tauri")]);
    let missing: Vec<String> = crates
        .map(|folder| folder.join("clippy.toml"))
        .filter(|own| own.is_file())
        .flat_map(|own| {
            let name = own.strip_prefix(&root).unwrap().display().to_string();
            bans_missing_from(&root_bans, &fs::read_to_string(&own).unwrap()).into_iter().map(move |ban| format!("{name}: {ban}")).collect::<Vec<_>>()
        })
        .collect();
    assert!(missing.is_empty(), "Clippy reads only the clippy.toml nearest a crate, so a crate's own file drops every root ban it does not repeat: {missing:?}");
}
