use std::path::{Path, PathBuf};
use std::process::Command;

use super::*;

const VERSION: &str = "1.2.3";
const HELPER_LINK: &str = "/Users/ada/Library/Application Support/com.saw.app/saw-mcp-helper";

fn scratch(name: &str) -> PathBuf {
    let folder = saw_test_folders::scratch(&format!("mcpb-{name}"));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn unzip(archive: &Path, args: &[&str]) -> String {
    let out = Command::new("unzip").args(args).arg(archive).output().unwrap();
    assert!(out.status.success(), "unzip {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

fn member(archive: &Path, name: &str) -> String {
    let out = Command::new("unzip").arg("-p").arg(archive).arg(name).output().unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout).unwrap()
}

fn written(name: &str, bytes: &[u8]) -> PathBuf {
    let archive = scratch(name).join(MCPB);
    std::fs::write(&archive, bytes).unwrap();
    archive
}

#[test]
fn crc_32_is_the_one_zip_uses() {
    assert_eq!(crc_32(b"123456789"), 0xCBF4_3926);
    assert_eq!(crc_32(b""), 0);
}

#[test]
fn the_manifest_runs_the_launcher_in_the_bundle_through_sh() {
    let manifest = manifest(VERSION, "SAW");

    assert_eq!(manifest["manifest_version"], "0.3");
    assert_eq!(manifest["name"], "saw");
    assert_eq!(manifest["version"], VERSION);
    assert_eq!(manifest["display_name"], "SAW");
    assert_eq!(manifest["author"]["name"], "SAW");
    assert!(manifest["description"].as_str().is_some_and(|text| !text.is_empty()));
    assert_eq!(manifest["server"]["type"], "binary");
    assert_eq!(manifest["server"]["entry_point"], LAUNCHER);
    assert_eq!(manifest["server"]["mcp_config"]["command"], "/bin/sh");
    assert_eq!(manifest["server"]["mcp_config"]["args"], serde_json::json!(["${__dirname}/server/saw-mcp-helper"]));
    assert_eq!(manifest["compatibility"]["platforms"], serde_json::json!(["darwin"]));
}

#[test]
fn each_copy_of_saw_installs_its_own_extension_named_for_it() {
    let (stable, dev) = (manifest(VERSION, "SAW"), manifest(VERSION, "SAW Dev"));

    assert_eq!((&stable["name"], &stable["display_name"]), (&serde_json::json!("saw"), &serde_json::json!("SAW")));
    assert_eq!((&dev["name"], &dev["display_name"]), (&serde_json::json!("saw-dev"), &serde_json::json!("SAW Dev")));
}

#[test]
fn the_launcher_hands_everything_to_the_helpers_stable_link() {
    assert_eq!(
        launcher(Path::new(HELPER_LINK)),
        "#!/bin/sh\nexec '/Users/ada/Library/Application Support/com.saw.app/saw-mcp-helper' \"$@\"\n"
    );
    assert_eq!(launcher(Path::new("/Users/o'neil/saw-mcp-helper")), "#!/bin/sh\nexec '/Users/o'\\''neil/saw-mcp-helper' \"$@\"\n");
}

#[test]
fn the_bundle_is_a_zip_holding_the_manifest_and_the_launcher() {
    let archive = written("listed", &bundle(Path::new(HELPER_LINK), VERSION, "SAW"));

    assert_eq!(unzip(&archive, &["-Z1"]), "manifest.json\nserver/saw-mcp-helper\n");
    unzip(&archive, &["-t"]);
    let read_back: serde_json::Value = serde_json::from_str(&member(&archive, MANIFEST)).unwrap();
    assert_eq!(read_back, manifest(VERSION, "SAW"));
}

#[test]
fn the_launcher_in_the_bundle_is_the_one_for_this_helper_and_executable() {
    let archive = written("launcher", &bundle(Path::new(HELPER_LINK), VERSION, "SAW"));

    assert_eq!(member(&archive, LAUNCHER), launcher(Path::new(HELPER_LINK)));
    assert!(unzip(&archive, &["-Z"]).lines().any(|line| line.starts_with("-rwxr-xr-x") && line.ends_with(LAUNCHER)));
}
