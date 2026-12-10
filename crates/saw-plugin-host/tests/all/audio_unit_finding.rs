use saw_plugin_host::{Found, PluginKind};
use saw_plugin_host::audio_unit::{ComponentCodes, code_text, found_as, four_char_code, id_of, installed, kind_of, maker_and_name};

const DLS_MUSIC_DEVICE: &str = "au:aumu:dls :appl";
const LOWPASS: &str = "au:aufx:lpas:appl";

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
        found_as(codes("aumu", "dls ", "appl"), "Apple: DLSMusicDevice"),
        Some(Found { id: DLS_MUSIC_DEVICE.to_string(), name: "DLSMusicDevice".to_string(), maker: "Apple".to_string(), kind: PluginKind::Instrument })
    );
}

#[test]
fn an_instrument_is_a_music_device_an_effect_is_an_effect_and_no_other_type_is_listed() {
    assert_eq!(kind_of(codes("aumu", "dls ", "appl")), Some(PluginKind::Instrument));
    assert_eq!(kind_of(codes("aufx", "lpas", "appl")), Some(PluginKind::Effect));
    assert_eq!(kind_of(codes("aumf", "arpg", "none")), None);
    assert_eq!(kind_of(codes("augn", "afpl", "appl")), None);
    assert_eq!(found_as(codes("augn", "afpl", "appl"), "Apple: AUAudioFilePlayer"), None);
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
