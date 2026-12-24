use std::fs;
use std::path::{Path, PathBuf};

const THE_HELPER: &str = "crates/saw-test-folders";
const SKIPPED: [&str; 3] = ["target", "node_modules", ".git"];

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

fn rust_files_in(folder: &Path) -> Vec<PathBuf> {
    fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| !SKIPPED.iter().any(|skipped| path.ends_with(skipped)))
        .flat_map(|path| match path.is_dir() {
            true => rust_files_in(&path),
            false => path.extension().is_some_and(|extension| extension == "rs").then_some(path).into_iter().collect(),
        })
        .collect()
}

const WAYS_TO_THE_TEMP_FOLDER: [&str; 5] = ["temp_dir", "\"TMPDIR\"", "\"/tmp", "tempfile", "NSTemporaryDirectory"];

fn builds_under_the_temp_folder(source: &str) -> bool {
    WAYS_TO_THE_TEMP_FOLDER.iter().any(|way| source.contains(way))
}

#[test]
fn every_way_to_the_temp_folder_is_seen() {
    for source in ["std::env::temp_dir ()", "env::var(\"TMPDIR\")", "Path::new(\"/tmp/x\")", "tempfile::tempdir()", "NSTemporaryDirectory()"] {
        assert!(builds_under_the_temp_folder(source), "{source}");
    }
    assert!(!builds_under_the_temp_folder("env!(\"CARGO_TARGET_TMPDIR\")"));
}

#[test]
fn no_source_but_the_helper_builds_a_path_under_the_temp_folder() {
    let root = workspace();
    let builders: Vec<String> = ["crates", "src-tauri"]
        .iter()
        .flat_map(|top| rust_files_in(&root.join(top)))
        .filter(|file| !file.starts_with(root.join(THE_HELPER)))
        .filter(|file| builds_under_the_temp_folder(&fs::read_to_string(file).unwrap()))
        .map(|file| file.strip_prefix(&root).unwrap().display().to_string())
        .collect();
    assert!(builders.is_empty(), "these build their own paths under the temp folder, which nothing removes; call saw_test_folders::scratch instead: {builders:?}");
}
