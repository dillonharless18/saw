use std::fs;
use std::path::Path;

const MACOS_ONLY: &str = "#[cfg(target_os = \"macos\")]";
const MACOS_DEPENDENCIES: &str = "[target.'cfg(target_os = \"macos\")'.dependencies]";

fn read(file: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(file)).expect("readable source")
}

fn line_before<'text>(text: &'text str, line: &str) -> Option<&'text str> {
    let lines: Vec<&str> = text.lines().collect();
    let at = lines.iter().position(|candidate| candidate.trim() == line)?;
    at.checked_sub(1).map(|before| lines[before].trim())
}

#[test]
fn the_audio_unit_module_is_built_only_on_macos() {
    assert_eq!(line_before(&read("src/lib.rs"), "pub mod audio_unit;"), Some(MACOS_ONLY));
}

#[test]
fn every_dependency_is_built_only_on_macos() {
    let manifest = read("Cargo.toml");
    let (everywhere, macos) = manifest.split_once(MACOS_DEPENDENCIES).expect("a macOS-only dependency table");
    let (_, everywhere_dependencies) = everywhere.split_once("[dependencies]").expect("a dependency table");
    assert_eq!(everywhere_dependencies.trim(), "");
    let (macos, after) = macos.split_once("\n[").unwrap_or((macos, ""));
    let test_only = after.strip_prefix("dev-dependencies]\n").unwrap_or(after);
    assert!(after.is_empty() || (test_only != after && test_only.lines().filter(|line| !line.trim().is_empty()).all(|line| line.starts_with("saw-") && line.contains("path ="))), "only our own test-only crates may follow: {after}");
    assert!(macos.lines().filter(|line| !line.trim().is_empty()).all(|line| line.starts_with("objc2-") || line.starts_with("objc2 =")));
}
