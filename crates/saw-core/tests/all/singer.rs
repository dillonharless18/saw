use saw_core::singer::{export_words, exported_words, singer_playing};

fn singer_of(plugin_name: &str) -> Option<&'static str> {
    singer_playing(plugin_name).map(|singer| singer.singer.as_str())
}

#[test]
fn a_singer_is_known_by_its_plugins_published_name_whatever_its_case() {
    assert_eq!(singer_of("Synthesizer V Studio 2"), Some("Synthesizer V"));
    assert_eq!(singer_of("SYNTHESIZER V STUDIO 2 PRO"), Some("Synthesizer V"));
    assert_eq!(singer_of("VOCALOID AU"), Some("Vocaloid"));
    assert_eq!(singer_of("Vocaloid6"), Some("Vocaloid"));
}

#[test]
fn any_other_plugin_or_no_plugin_is_no_singer() {
    assert_eq!(singer_of("DLSMusicDevice"), None);
    assert_eq!(singer_of("Synthesizer One"), None);
    assert_eq!(singer_of(""), None);
}

#[test]
fn the_export_is_named_for_the_singer_or_else_as_midi() {
    assert_eq!(export_words(singer_playing("Synthesizer V Studio 2")), "Export for Synthesizer V");
    assert_eq!(export_words(singer_playing("VOCALOID AU")), "Export for Vocaloid");
    assert_eq!(export_words(None), "Export Track as MIDI");
}

#[test]
fn the_finished_words_name_the_file_and_the_singers_next_steps() {
    let synthesizer_v = exported_words("Vocal Guide.mid", singer_playing("Synthesizer V Studio 2"));
    let vocaloid = exported_words("Vocal Guide.mid", singer_playing("VOCALOID AU"));

    assert!(synthesizer_v.starts_with("Exported “Vocal Guide.mid” for Synthesizer V. Next, in Synthesizer V's window"), "{synthesizer_v}");
    assert!(synthesizer_v.contains("Import Project…, then New Project"), "{synthesizer_v}");
    assert!(synthesizer_v.contains("Spanish"), "{synthesizer_v}");
    assert!(synthesizer_v.contains("Insert Lyrics…"), "{synthesizer_v}");
    assert!(vocaloid.starts_with("Exported “Vocal Guide.mid” for Vocaloid. Next, in Vocaloid's window, choose File → Import"), "{vocaloid}");
    assert!(vocaloid.contains("UTF-8"), "{vocaloid}");
    assert!(vocaloid.contains("unlock the phonetic symbols"), "{vocaloid}");
    assert!(vocaloid.contains("Job → Convert Phonemes to Match Language"), "{vocaloid}");
    assert_eq!(exported_words("Keys.mid", None), "Exported “Keys.mid”: the track's notes and words, at the song's tempo and time signature.");
}
