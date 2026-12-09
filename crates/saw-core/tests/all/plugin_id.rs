use saw_core::{AudioUnitId, FourCharCode, PluginFormat, PluginId, PluginIdRefused};

fn code(text: &str) -> FourCharCode {
    FourCharCode::new(text).expect("four characters")
}

#[test]
fn an_audio_unit_id_parses_into_its_format_and_its_three_codes() {
    let id = PluginId::parse("au:aumu:dls :appl").expect("an Audio Unit id");
    assert_eq!(
        id,
        PluginId::AudioUnit(AudioUnitId {
            kind: code("aumu"),
            subtype: code("dls "),
            manufacturer: code("appl")
        })
    );
    assert_eq!(id.format(), PluginFormat::AudioUnit);
}

#[test]
fn a_parsed_id_prints_back_as_the_same_text() {
    let text = "au:aufx:dely:appl";
    assert_eq!(
        PluginId::parse(text).expect("an Audio Unit id").to_string(),
        text
    );
}

fn refusal(text: &str) -> (PluginIdRefused, String) {
    let refused = PluginId::parse(text).expect_err("refused");
    let words = refused.to_string();
    (refused, words)
}

#[test]
fn a_format_saw_cannot_host_yet_is_refused_with_its_name_and_the_one_it_can() {
    let (refused, words) = refusal("vst3:ABCDEF0123456789ABCDEF0123456789");
    assert_eq!(
        refused,
        PluginIdRefused::UnknownFormat {
            prefix: "vst3".to_string()
        }
    );
    assert_eq!(
        words,
        "\"vst3\" is not a plugin format SAW can host; for now it hosts Audio Units, whose ids start \"au:\""
    );
}

#[test]
fn an_id_with_no_format_is_refused() {
    let (refused, words) = refusal("dls ");
    assert_eq!(refused, PluginIdRefused::NoFormat);
    assert_eq!(
        words,
        "a plugin id starts with its format and a colon, as in \"au:aumu:dls :appl\""
    );
}

#[test]
fn an_audio_unit_id_needs_exactly_three_codes() {
    for text in ["au:aumu:dls ", "au:aumu:dls :appl:more"] {
        let (refused, words) = refusal(text);
        assert!(
            matches!(refused, PluginIdRefused::WrongNumberOfParts { .. }),
            "{text}"
        );
        assert!(words.starts_with("an Audio Unit id has three four-character codes after \"au:\", its type, subtype and maker"), "{words}");
    }
    assert_eq!(
        refusal("au:aumu:dls ").0,
        PluginIdRefused::WrongNumberOfParts { found: 2 }
    );
}

#[test]
fn each_code_is_four_printable_characters() {
    for (text, part) in [
        ("au:aum:dls :appl", "aum"),
        ("au:aumu:dls :appl!", "appl!"),
        ("au:aumu:d\u{e9}s :appl", "d\u{e9}s "),
        ("au:aumu:\t ls:appl", "\t ls"),
    ] {
        let (refused, words) = refusal(text);
        assert_eq!(
            refused,
            PluginIdRefused::NotAFourCharCode {
                part: part.to_string()
            },
            "{text}"
        );
        assert!(
            words.ends_with("is not four printable characters"),
            "{words}"
        );
    }
}

#[test]
fn a_four_char_code_keeps_its_spaces() {
    assert_eq!(code("dls ").to_string(), "dls ");
    assert!(FourCharCode::new("dls").is_none());
}
