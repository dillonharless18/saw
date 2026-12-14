use saw_plugin_host::Frame;
use saw_plugin_host::host_time::{Asked, Pass, Played, Song, heard, loudness_each_second, position, report, shows_in_state, state_report, wav};

const SONG: Song = Song { tempo: 120.0, beats_a_bar: 4, sample_rate: 48_000 };

fn frames(value: f32, count: usize) -> Vec<Frame> {
    vec![Frame { left: value, right: -value }; count]
}

#[test]
fn at_120_bpm_two_and_a_half_seconds_in_is_beat_five_beat_one_of_bar_two() {
    let at = position(SONG, 120_000.0);
    assert!((at.beat - 5.0).abs() < 1e-9);
    assert!((at.bar_downbeat - 4.0).abs() < 1e-9);
    assert_eq!(at.samples_to_next_beat, 0);
    assert_eq!((at.beats_a_bar, at.note_value, at.tempo), (4, 4, 120.0));
}

#[test]
fn the_very_start_is_beat_zero_of_bar_one() {
    let at = position(SONG, 0.0);
    assert_eq!((at.beat, at.bar_downbeat, at.samples_to_next_beat), (0.0, 0.0, 0));
}

#[test]
fn a_quarter_of_a_beat_after_beat_two_the_next_beat_is_three_quarters_of_a_beat_away() {
    assert_eq!(position(SONG, 54_000.0).samples_to_next_beat, 18_000);
}

#[test]
fn loudness_is_the_peak_of_each_whole_or_part_second() {
    let audio = [frames(0.0, 48_000), frames(0.5, 10), frames(0.0, 100)].concat();
    assert_eq!(loudness_each_second(&audio, 48_000), [0.0, 0.5]);
    assert!(heard(&[0.0, 0.5]));
    assert!(!heard(&[0.0, 0.0005]));
}

#[test]
fn a_wav_is_16_bit_stereo_at_the_rate_given_with_full_scale_clamped() {
    let bytes = wav(&[Frame { left: 2.0, right: -1.0 }], 48_000);
    assert_eq!(&bytes[0..4], b"RIFF");
    assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()), 40);
    assert_eq!(&bytes[8..16], b"WAVEfmt ");
    assert_eq!(u16::from_le_bytes([bytes[22], bytes[23]]), 2);
    assert_eq!(u32::from_le_bytes(bytes[24..28].try_into().unwrap()), 48_000);
    assert_eq!(u16::from_le_bytes([bytes[34], bytes[35]]), 16);
    assert_eq!(&bytes[36..40], b"data");
    assert_eq!(u32::from_le_bytes(bytes[40..44].try_into().unwrap()), 4);
    assert_eq!(i16::from_le_bytes([bytes[44], bytes[45]]), i16::MAX);
    assert_eq!(i16::from_le_bytes([bytes[46], bytes[47]]), -i16::MAX);
}

#[test]
fn a_word_shows_in_a_state_as_utf8_or_either_utf16() {
    let utf16_le: Vec<u8> = "Twin".encode_utf16().flat_map(u16::to_le_bytes).collect();
    let utf16_be: Vec<u8> = "kle".encode_utf16().flat_map(u16::to_be_bytes).collect();
    let state = [b"bplist00 star ".to_vec(), utf16_le, utf16_be].concat();
    assert!(shows_in_state(&state, "star"));
    assert!(shows_in_state(&state, "Twin"));
    assert!(shows_in_state(&state, "kle"));
    assert!(!shows_in_state(&state, "little"));
    assert!(shows_in_state(&state, "Star"));
    assert!(shows_in_state(&state, "twin"));
    assert!(!shows_in_state(&state, ""));
}

#[test]
fn the_report_says_what_each_pass_asked_for_and_whether_it_made_sound() {
    let played = Played {
        plugin: "VOCALOID AU".to_string(),
        initialised_in_seconds: 3.25,
        state_bytes: 900,
        passes: vec![
            Pass { told: None, loudness: vec![0.0, 0.0] },
            Pass { told: Some((SONG, Asked { beat_and_tempo: 3, musical_time: 2, transport: 1, transport_2: 0 })), loudness: vec![0.0, 0.25] },
            Pass { told: Some((SONG, Asked::default())), loudness: vec![0.0] },
        ],
    };
    assert_eq!(
        report(&played),
        "VOCALOID AU: initialised in 3.2 s, saved state 900 bytes\n\
         Told no time; silent; peak each second: 0.000 0.000\n\
         Told 120 bpm, 4/4, playing from bar 1: asked for beat and tempo: 3, musical time: 2, transport: 1, transport (2): 0; made sound; peak each second: 0.000 0.250\n\
         Told 120 bpm, 4/4, playing from bar 1: asked for no time; silent; peak each second: 0.000\n"
    );
}

#[test]
fn the_state_report_says_which_words_can_be_read_in_the_saved_state() {
    assert_eq!(
        state_report(b"..star..", &["star".to_string(), "moon".to_string()]),
        "Saved state: 8 bytes\n\"star\": readable in it\n\"moon\": not readable in it\n"
    );
}
