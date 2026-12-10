use saw_plugin_host::Found;
use saw_plugin_host::audio_unit::{ComponentCodes, code_text, found_as, four_char_code, id_of, instruments, maker_and_name};

const DLS_MUSIC_DEVICE: &str = "au:aumu:dls :appl";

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
        Some(Found { id: DLS_MUSIC_DEVICE.to_string(), name: "DLSMusicDevice".to_string(), maker: "Apple".to_string() })
    );
}

#[test]
fn the_scan_finds_apples_dls_music_device_among_the_instruments() {
    let found = instruments();

    let dls = found.iter().find(|plugin| plugin.id == DLS_MUSIC_DEVICE).expect("DLSMusicDevice ships with macOS");
    assert_eq!((dls.name.as_str(), dls.maker.as_str()), ("DLSMusicDevice", "Apple"));
    assert!(found.iter().all(|plugin| plugin.id.starts_with("au:aumu:")), "instruments only: {found:?}");
}
