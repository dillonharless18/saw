const CONFIG: &str = include_str!("../tauri.conf.json");
const INFO_PLIST: &str = include_str!("../Info.plist");
const ENTITLEMENTS: &str = include_str!("../Entitlements.plist");
const USAGE: &str = "SAW listens to the microphone only while you record a hum, to turn it into notes, or while you dictate into the chat box.";
const SPEECH_USAGE: &str = "SAW turns what you say into text in the chat box, on this Mac. Your voice is not sent anywhere.";

fn value_after(plist: &str, key: &str) -> Option<String> {
    let after_key = plist.split(&format!("<key>{key}</key>")).nth(1)?;
    let value = after_key.trim_start().split('\n').next()?;
    Some(value.trim().to_string())
}

fn mac_bundle_setting(name: &str) -> Option<String> {
    let config: serde_json::Value = serde_json::from_str(CONFIG).ok()?;
    config["bundle"]["macOS"][name].as_str().map(str::to_string)
}

#[test]
fn the_bundle_says_why_saw_asks_for_the_mic() {
    assert_eq!(value_after(INFO_PLIST, "NSMicrophoneUsageDescription"), Some(format!("<string>{USAGE}</string>")));
    assert_eq!(mac_bundle_setting("infoPlist").as_deref(), Some("./Info.plist"));
}

#[test]
fn the_bundle_says_why_saw_asks_for_speech_recognition() {
    assert_eq!(value_after(INFO_PLIST, "NSSpeechRecognitionUsageDescription"), Some(format!("<string>{SPEECH_USAGE}</string>")));
}

#[test]
fn the_mic_usage_names_dictation() {
    assert!(USAGE.contains("dictate"));
}

#[test]
fn the_bundle_is_entitled_to_audio_input() {
    assert_eq!(value_after(ENTITLEMENTS, "com.apple.security.device.audio-input").as_deref(), Some("<true/>"));
    assert_eq!(mac_bundle_setting("entitlements").as_deref(), Some("./Entitlements.plist"));
}

const FOLDER_USAGES: [(&str, &str); 3] = [
    ("NSDocumentsFolderUsageDescription", "Plugins in SAW, such as sampled instruments, read their sound libraries and settings from your Documents folder."),
    ("NSDesktopFolderUsageDescription", "Plugins in SAW, such as sampled instruments, read their sound libraries from your Desktop if you keep them there."),
    ("NSDownloadsFolderUsageDescription", "Plugins in SAW, such as sampled instruments, read their sound libraries from your Downloads folder if you keep them there."),
];

#[test]
fn the_bundle_says_why_plugins_reach_into_documents_desktop_and_downloads() {
    for (key, usage) in FOLDER_USAGES {
        assert_eq!(value_after(INFO_PLIST, key), Some(format!("<string>{usage}</string>")), "{key}");
    }
    assert_eq!(mac_bundle_setting("infoPlist").as_deref(), Some("./Info.plist"));
}

#[test]
fn each_folder_usage_says_plugins_need_it_for_their_sound_libraries() {
    for (key, usage) in FOLDER_USAGES {
        assert!(usage.starts_with("Plugins in SAW") && usage.contains("sound libraries"), "{key}");
    }
}
