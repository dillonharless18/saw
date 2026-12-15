use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

use crate::helper_bundle::HELPER_PROGRAM;

const HELPERS: [&str; 2] = [HELPER_PROGRAM, saw_channel::HELPER];
const RUNNER: &str = "./cargo-with-helpers.sh";

fn package_folder() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn conf() -> Value {
    serde_json::from_str(&std::fs::read_to_string(package_folder().join("tauri.conf.json")).unwrap()).unwrap()
}

fn gaps(conf: &Value, helper: &str) -> Vec<String> {
    let mut gaps = Vec::new();
    if conf["build"]["runner"] != json!(RUNNER) {
        gaps.push(format!("tauri dev runs cargo itself, so {helper} is not built beside the dev app"));
    }
    if conf["bundle"]["macOS"]["files"][format!("MacOS/{helper}")] != json!(format!("../target/release/{helper}")) {
        gaps.push(format!("the bundle does not put {helper} beside SAW in Contents/MacOS"));
    }
    gaps
}

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("saw-helpers-ship-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn stand_in_cargo(folder: &Path) -> PathBuf {
    let log = folder.join("cargo.log");
    let cargo = folder.join("cargo");
    std::fs::write(&cargo, format!("#!/bin/sh\necho \"$*\" >> '{}'\n", log.display())).unwrap();
    std::fs::set_permissions(&cargo, std::fs::Permissions::from_mode(0o755)).unwrap();
    log
}

fn cargo_calls_when_the_runner_is_asked(args: &[&str], name: &str) -> Vec<String> {
    let folder = scratch(name);
    let log = stand_in_cargo(&folder);
    let path = format!("{}:{}", folder.display(), std::env::var("PATH").unwrap_or_default());
    let status = Command::new(package_folder().join(RUNNER)).args(args).env("PATH", path).status().unwrap();
    assert!(status.success());
    std::fs::read_to_string(log).unwrap().lines().map(str::to_owned).collect()
}

#[test]
fn every_helper_the_app_looks_for_is_built_beside_it_in_dev_and_shipped_beside_it_in_the_bundle() {
    let conf = conf();
    let gaps: Vec<String> = HELPERS.iter().flat_map(|helper| gaps(&conf, helper)).collect();
    assert_eq!(gaps, Vec::<String>::new());
}

#[test]
fn a_config_that_leaves_a_helper_out_is_caught() {
    assert_eq!(
        gaps(&json!({ "build": {}, "bundle": {} }), "saw-plugin-helper"),
        [
            "tauri dev runs cargo itself, so saw-plugin-helper is not built beside the dev app",
            "the bundle does not put saw-plugin-helper beside SAW in Contents/MacOS",
        ]
    );
}

#[test]
fn every_helper_is_a_program_of_this_package_so_building_its_programs_builds_the_helpers() {
    let bins = package_folder().join("src").join("bin");
    for helper in HELPERS {
        assert!(bins.join(format!("{helper}.rs")).is_file(), "{helper} is not a bin of the saw package");
    }
}

#[test]
fn before_tauri_dev_runs_the_app_the_runner_builds_all_its_programs_with_the_same_flags() {
    assert_eq!(
        cargo_calls_when_the_runner_is_asked(&["run", "--no-default-features", "--color", "always", "--", "--app-flag"], "dev"),
        [
            "build --bins --no-default-features --color always",
            "run --no-default-features --color always -- --app-flag",
        ]
    );
}

#[test]
fn any_other_cargo_command_passes_through_the_runner_unchanged() {
    assert_eq!(
        cargo_calls_when_the_runner_is_asked(&["build", "--bins", "--release"], "build"),
        ["build --bins --release"]
    );
}

#[test]
fn the_bundle_ships_only_the_helpers_the_app_looks_for() {
    let conf = conf();
    let mut shipped: Vec<&str> = conf["bundle"]["macOS"]["files"].as_object().unwrap().keys().map(String::as_str).collect();
    let mut looked_for: Vec<String> = HELPERS.iter().map(|helper| format!("MacOS/{helper}")).collect();
    shipped.sort_unstable();
    looked_for.sort_unstable();
    assert_eq!(shipped, looked_for);
}
