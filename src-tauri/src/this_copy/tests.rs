use std::path::{Path, PathBuf};

use saw_channel::{Os, link_in, saw_folder, socket_in};
use serde_json::Value;

use super::identity::{Identity, identity_of};
use super::{APP_ID, PRODUCT};
use crate::settings::{SettingChange, change_settings_in, settings_file_in, settings_in};

const STABLE: &str = "com.saw.app";
const DEV: &str = "com.saw.app.dev";

fn config(name: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(name)).unwrap()).unwrap()
}

fn stable() -> Identity {
    identity_of(&config("tauri.conf.json"), None)
}

fn dev() -> Identity {
    identity_of(&config("tauri.conf.json"), Some(&config("tauri.dev.conf.json")))
}

fn identity(app_id: &str, product: &str) -> Identity {
    Identity { app_id: app_id.to_string(), product: product.to_string() }
}

fn application_support_of(home: &Path, app_id: &str) -> PathBuf {
    saw_folder(Os::Mac, home, None, app_id)
}

#[test]
fn the_stable_copy_is_saw_under_the_identifier_the_users_settings_already_live_in() {
    assert_eq!(stable(), identity(STABLE, "SAW"));
}

#[test]
fn the_dev_copy_is_saw_dev_under_its_own_identifier() {
    assert_eq!(dev(), identity(DEV, "SAW Dev"));
}

#[test]
fn the_dev_config_changes_nothing_but_the_name_and_the_identifier() {
    let keys: Vec<String> = config("tauri.dev.conf.json").as_object().unwrap().keys().filter(|key| *key != "$schema").cloned().collect();

    assert_eq!(keys, ["identifier", "productName"]);
}

#[test]
fn a_build_given_no_other_config_is_the_stable_copy() {
    assert_eq!(identity(APP_ID, PRODUCT), stable());
}

#[test]
fn a_patch_that_names_neither_keeps_the_configs_own() {
    assert_eq!(identity_of(&config("tauri.conf.json"), Some(&serde_json::json!({ "version": "9.9.9" }))), stable());
}

#[test]
fn the_two_copies_reach_ai_apps_through_their_own_socket_and_helper() {
    let home = Path::new("/Users/ada");
    let (stable, dev) = (application_support_of(home, STABLE), application_support_of(home, DEV));

    assert_eq!(socket_in(&dev), PathBuf::from("/Users/ada/Library/Application Support/com.saw.app.dev/mcp.sock"));
    assert_ne!(socket_in(&stable), socket_in(&dev));
    assert_ne!(link_in(&stable), link_in(&dev));
    assert!(!dev.starts_with(&stable) && !stable.starts_with(&dev));
}

#[test]
fn a_setting_changed_in_one_copy_is_not_seen_in_the_other() {
    let home = saw_test_folders::scratch("two-copies-settings");
    let file_of = |app_id: &str| settings_file_in(&application_support_of(&home, app_id));
    std::fs::create_dir_all(file_of(STABLE).parent().unwrap()).unwrap();
    std::fs::create_dir_all(file_of(DEV).parent().unwrap()).unwrap();

    change_settings_in(&file_of(STABLE), SettingChange::LetAiAppsConnect(true)).unwrap();
    change_settings_in(&file_of(DEV), SettingChange::AskBeforeDiscardingAProposal(false)).unwrap();

    let (in_stable, in_dev) = (settings_in(&file_of(STABLE)), settings_in(&file_of(DEV)));
    assert_eq!((in_stable.let_ai_apps_connect, in_stable.ask_before_discarding_a_proposal), (true, true));
    assert_eq!((in_dev.let_ai_apps_connect, in_dev.ask_before_discarding_a_proposal), (false, false));
}
