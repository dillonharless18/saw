use saw_plugin_host::{Found, PluginKind};
use std::path::Path;

use saw_plugin_host::audio_unit::{ComponentCodes, apples_own, Declared, code_text, components_declared, found_as, four_char_code, id_of, installed_declared_in, kind_of, maker_and_name, tags_for};

const DLS_MUSIC_DEVICE: &str = "au:aumu:dls :appl";
const LOWPASS: &str = "au:aufx:lpas:appl";
const APPLES_COMPONENTS: &str = "/System/Library/Components";

const AN_INFO_PLIST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key>
  <string>com.acme.plate</string>
  <key>AudioComponents</key>
  <array>
    <dict>
      <key>name</key><string>ACME: Plate</string>
      <key>type</key><string>aufx</string>
      <key>subtype</key><string>Plat</string>
      <key>manufacturer</key><string>ACME</string>
      <key>tags</key><array><string>Effects</string><string>Reverb</string></array>
    </dict>
    <dict>
      <key>name</key><string>ACME: Plain</string>
      <key>type</key><string>aufx</string>
      <key>subtype</key><string>Plan</string>
      <key>manufacturer</key><string>ACME</string>
    </dict>
    <dict>
      <key>name</key><string>ACME: Broken</string>
      <key>type</key><string>toolong</string>
      <key>subtype</key><string>Brkn</string>
      <key>manufacturer</key><string>ACME</string>
      <key>tags</key><array><string>Delay</string></array>
    </dict>
  </array>
</dict>
</plist>"#;

fn codes(kind: &str, subtype: &str, manufacturer: &str) -> ComponentCodes {
    let code = |text| four_char_code(text).expect("four printable characters");
    ComponentCodes { kind: code(kind), subtype: code(subtype), manufacturer: code(manufacturer) }
}

#[test]
fn a_codes_text_is_its_four_characters_and_a_code_that_cannot_be_written_has_none() {
    assert_eq!(code_text(0x646c_7320).as_deref(), Some("dls "));
    assert_eq!(code_text(0x0000_0001), None);
    assert_eq!(code_text(u32::from_be_bytes(*b"a:bc")), None);
}

#[test]
fn an_audio_units_id_is_its_format_and_three_codes() {
    assert_eq!(id_of(codes("aumu", "dls ", "appl")).as_deref(), Some(DLS_MUSIC_DEVICE));
    assert_eq!(id_of(ComponentCodes { kind: 0, ..codes("aumu", "dls ", "appl") }), None);
}

#[test]
fn an_audio_units_name_is_split_into_its_maker_and_its_own_name() {
    let dls = codes("aumu", "dls ", "appl");
    assert_eq!(maker_and_name("Apple: DLSMusicDevice", dls), ("Apple".to_string(), "DLSMusicDevice".to_string()));
    assert_eq!(maker_and_name("Choir", dls), ("appl".to_string(), "Choir".to_string()));
    assert_eq!(maker_and_name("", dls), ("appl".to_string(), "dls ".to_string()));
}

#[test]
fn a_found_audio_unit_carries_its_id_name_and_maker() {
    assert_eq!(
        found_as(codes("aumu", "dls ", "appl"), "Apple: DLSMusicDevice", vec![]),
        Some(Found { id: DLS_MUSIC_DEVICE.to_string(), name: "DLSMusicDevice".to_string(), maker: "Apple".to_string(), kind: PluginKind::Instrument, declared: vec![] })
    );
}

#[test]
fn a_bundles_info_plist_gives_each_of_its_audio_units_codes_and_the_tags_it_declares() {
    assert_eq!(
        components_declared(AN_INFO_PLIST.as_bytes()),
        vec![
            Declared { codes: codes("aufx", "Plat", "ACME"), tags: vec!["Effects".to_string(), "Reverb".to_string()] },
            Declared { codes: codes("aufx", "Plan", "ACME"), tags: vec![] },
        ]
    );
}

#[test]
fn a_file_that_is_no_info_plist_declares_nothing() {
    assert_eq!(components_declared(b"not a property list"), vec![]);
    assert_eq!(components_declared(br#"<?xml version="1.0"?><plist version="1.0"><array/></plist>"#), vec![]);
}

#[test]
fn an_audio_unit_is_given_the_tags_its_own_entry_declares_and_none_if_it_has_no_entry() {
    let declared = components_declared(AN_INFO_PLIST.as_bytes());
    assert_eq!(tags_for(&declared, codes("aufx", "Plat", "ACME")), vec!["Effects".to_string(), "Reverb".to_string()]);
    assert_eq!(tags_for(&declared, codes("aufx", "Plan", "ACME")), Vec::<String>::new());
    assert_eq!(tags_for(&declared, codes("aufx", "Plat", "OTHR")), Vec::<String>::new());
}

#[test]
fn the_scan_reads_the_tags_apples_effects_declare() {
    let found = installed();

    let lowpass = found.iter().find(|plugin| plugin.id == LOWPASS).expect("AULowpass ships with macOS");
    assert_eq!(lowpass.declared, ["Effects", "Filter", "Equalizer"]);
}

fn installed() -> Vec<Found> {
    installed_declared_in(&[Path::new(APPLES_COMPONENTS).to_path_buf()])
}

#[test]
fn an_instrument_is_a_music_device_an_effect_is_an_effect_and_no_other_type_is_listed() {
    assert_eq!(kind_of(codes("aumu", "dls ", "appl")), Some(PluginKind::Instrument));
    assert_eq!(kind_of(codes("aufx", "lpas", "appl")), Some(PluginKind::Effect));
    assert_eq!(kind_of(codes("aumf", "arpg", "none")), None);
    assert_eq!(kind_of(codes("augn", "afpl", "appl")), None);
    assert_eq!(found_as(codes("augn", "afpl", "appl"), "Apple: AUAudioFilePlayer", vec![]), None);
}

#[test]
fn the_scan_finds_apples_dls_music_device_as_an_instrument_and_its_lowpass_as_an_effect() {
    let found = installed();

    let dls = found.iter().find(|plugin| plugin.id == DLS_MUSIC_DEVICE).expect("DLSMusicDevice ships with macOS");
    assert_eq!((dls.name.as_str(), dls.maker.as_str(), dls.kind), ("DLSMusicDevice", "Apple", PluginKind::Instrument));
    let lowpass = found.iter().find(|plugin| plugin.id == LOWPASS).expect("AULowpass ships with macOS");
    assert_eq!((lowpass.name.as_str(), lowpass.maker.as_str(), lowpass.kind), ("AULowpass", "Apple", PluginKind::Effect));
}

#[test]
fn the_scan_lists_effects_apart_from_instruments_by_their_type() {
    let found = installed();

    let of = |kind| found.iter().filter(move |plugin: &&Found| plugin.kind == kind);
    assert!(of(PluginKind::Instrument).all(|plugin| plugin.id.starts_with("au:aumu:")), "{found:?}");
    assert!(of(PluginKind::Effect).all(|plugin| plugin.id.starts_with("au:aufx:")), "{found:?}");
    assert_eq!(found.len(), of(PluginKind::Instrument).count() + of(PluginKind::Effect).count());
}

#[test]
fn apples_own_are_only_the_audio_units_apple_makes_with_the_tags_they_declare() {
    let found = apples_own();

    assert!(found.iter().all(|plugin| plugin.id.ends_with(":appl")), "{found:?}");
    let lowpass = found.iter().find(|plugin| plugin.id == LOWPASS).expect("AULowpass ships with macOS");
    assert_eq!(lowpass.declared, ["Effects", "Filter", "Equalizer"]);
    assert!(found.iter().any(|plugin| plugin.id == DLS_MUSIC_DEVICE));
}
