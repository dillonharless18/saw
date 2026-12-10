use std::path::Path;

use serde_json::{Value, json};

use crate::plugin_tracks::HELPER_PROGRAM;

const HELPERS: [&str; 2] = [HELPER_PROGRAM, saw_channel::HELPER];

fn conf() -> Value {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tauri.conf.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn command<'a>(conf: &'a Value, key: &str) -> &'a str {
    let command = &conf["build"][key];
    command.as_str().or_else(|| command["script"].as_str()).unwrap_or("")
}

fn first_step(command: &str) -> Vec<&str> {
    command.split("&&").next().unwrap_or("").split_whitespace().collect()
}

fn builds(step: &[&str], helper: &str) -> bool {
    step.starts_with(&["cargo", "build"]) && step.windows(2).any(|pair| pair == ["--bin", helper])
}

fn in_release(step: &[&str]) -> bool {
    step.contains(&"--release")
}

fn gaps(conf: &Value, helper: &str) -> Vec<String> {
    let dev = first_step(command(conf, "beforeDevCommand"));
    let build = first_step(command(conf, "beforeBuildCommand"));
    let bundled = &conf["bundle"]["macOS"]["files"][format!("MacOS/{helper}")];
    let mut gaps = Vec::new();
    if !builds(&dev, helper) || in_release(&dev) {
        gaps.push(format!("beforeDevCommand does not first build {helper} beside the dev app"));
    }
    if !builds(&build, helper) || !in_release(&build) {
        gaps.push(format!("beforeBuildCommand does not first build {helper} for release"));
    }
    if bundled != &json!(format!("../target/release/{helper}")) {
        gaps.push(format!("the bundle does not put {helper} beside SAW in Contents/MacOS"));
    }
    gaps
}

#[test]
fn every_helper_the_app_looks_for_is_built_beside_it_in_dev_and_shipped_beside_it_in_the_bundle() {
    let conf = conf();
    let gaps: Vec<String> = HELPERS.iter().flat_map(|helper| gaps(&conf, helper)).collect();
    assert_eq!(gaps, Vec::<String>::new());
}

#[test]
fn a_config_that_leaves_a_helper_out_is_caught() {
    let conf = json!({
        "build": { "beforeDevCommand": "npm run dev", "beforeBuildCommand": "cargo build --bin saw-plugin-helper && npm run build" },
        "bundle": {}
    });
    assert_eq!(
        gaps(&conf, "saw-plugin-helper"),
        [
            "beforeDevCommand does not first build saw-plugin-helper beside the dev app",
            "beforeBuildCommand does not first build saw-plugin-helper for release",
            "the bundle does not put saw-plugin-helper beside SAW in Contents/MacOS",
        ]
    );
}

#[test]
fn every_helper_is_a_program_of_this_package() {
    let bins = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("bin");
    for helper in HELPERS {
        assert!(bins.join(format!("{helper}.rs")).is_file(), "{helper} is not a bin of the saw package");
    }
}
