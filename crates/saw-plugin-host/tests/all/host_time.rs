use saw_plugin_host::Frame;
use saw_plugin_host::host_time::{Asked, Meter, Pass, Played, Span, Transport, cycle_in_beats, heard, jumped, played_on, loudness_each_second, position, report, shows_in_state, state_report, wav};

const SAMPLE_RATE: u32 = 48_000;
const PLAYING_AT_120: Transport = Transport { playing: true, sample: 0, tempo: 120.0, meter: Meter::FOUR_FOUR, cycle: None };
const SIX_EIGHT: Meter = Meter { beats_a_bar: 6, note_value: 8 };

fn at(sample: u64) -> Transport {
    Transport { sample, ..PLAYING_AT_120 }
}

fn frames(value: f32, count: usize) -> Vec<Frame> {
    vec![Frame { left: value, right: -value }; count]
}

#[test]
fn at_120_bpm_two_and_a_half_seconds_in_is_beat_five_beat_one_of_bar_two() {
    let at = position(&at(120_000), SAMPLE_RATE);
    assert!((at.beat - 5.0).abs() < 1e-9);
    assert!((at.bar_downbeat - 4.0).abs() < 1e-9);
    assert_eq!(at.samples_to_next_beat, 0);
    assert_eq!((at.beats_a_bar, at.note_value, at.tempo, at.sample), (4, 4, 120.0, 120_000.0));
}

#[test]
fn the_very_start_is_beat_zero_of_bar_one() {
    let at = position(&at(0), SAMPLE_RATE);
    assert_eq!((at.beat, at.bar_downbeat, at.samples_to_next_beat), (0.0, 0.0, 0));
}

#[test]
fn a_quarter_of_a_beat_after_beat_two_the_next_beat_is_three_quarters_of_a_beat_away() {
    assert_eq!(position(&at(54_000), SAMPLE_RATE).samples_to_next_beat, 18_000);
}

#[test]
fn a_bar_of_six_eight_is_three_quarter_note_beats_long() {
    let seven_beats_in = Transport { meter: SIX_EIGHT, ..at(168_000) };
    let at = position(&seven_beats_in, SAMPLE_RATE);
    assert!((at.bar_downbeat - 6.0).abs() < 1e-9);
    assert_eq!((at.beats_a_bar, at.note_value), (6, 8));
}

#[test]
fn with_no_tempo_the_beat_and_the_next_beat_are_zero() {
    let at = position(&Transport { tempo: 0.0, ..at(48_000) }, SAMPLE_RATE);
    assert_eq!((at.beat, at.bar_downbeat, at.samples_to_next_beat, at.tempo), (0.0, 0.0, 0, 0.0));
}

#[test]
fn a_loop_is_told_in_beats_and_no_loop_is_none() {
    let looping = Transport { cycle: Some(Span { start: 48_000, end: 192_000 }), ..at(0) };
    assert_eq!(cycle_in_beats(&looping, SAMPLE_RATE), Some((2.0, 8.0)));
    assert_eq!(cycle_in_beats(&at(0), SAMPLE_RATE), None);
}

#[test]
fn playing_moves_on_by_the_frames_rendered_and_stopped_stays_put() {
    assert_eq!(at(1_000).after(512).sample, 1_512);
    let stopped = Transport { playing: false, ..at(1_000) };
    assert_eq!(stopped.after(512), stopped);
}

#[test]
fn playing_on_past_the_loops_end_wraps_to_its_start() {
    let looping = Transport { cycle: Some(Span { start: 1_000, end: 2_000 }), ..at(1_900) };
    assert_eq!(looping.after(300).sample, 1_200);
    assert_eq!(looping.after(50).sample, 1_950);
}

#[test]
fn the_transport_changed_when_it_starts_stops_or_is_not_where_the_last_render_left_it() {
    let carried_on = at(1_000).after(512);
    assert!(!jumped(Some(carried_on), &at(1_512)));
    assert!(jumped(Some(carried_on), &at(4_000)), "a seek or a loop wrap");
    assert!(jumped(Some(carried_on), &Transport { playing: false, ..at(1_512) }), "stopped");
    assert!(jumped(Some(Transport { playing: false, ..at(1_512) }), &at(1_512)), "started");
    assert!(!jumped(Some(Transport::STOPPED), &Transport::STOPPED));
    assert!(jumped(None, &Transport::STOPPED), "the first render");
}

#[test]
fn a_render_reaching_the_loops_end_expects_to_run_on_so_the_wrap_reads_as_a_jump() {
    let looping = Transport { cycle: Some(Span { start: 1_000, end: 2_000 }), ..at(1_488) };
    let expected = played_on(looping, 512);
    assert_eq!(expected.sample, 2_000);
    assert!(jumped(Some(expected), &Transport { sample: 1_000, ..looping }));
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
            Pass { told: Some((PLAYING_AT_120, Asked { beat_and_tempo: 3, musical_time: 2, transport: 1, transport_2: 0 })), loudness: vec![0.0, 0.25] },
            Pass { told: Some((Transport { playing: false, ..PLAYING_AT_120 }, Asked::default())), loudness: vec![0.0] },
        ],
    };
    assert_eq!(
        report(&played),
        "VOCALOID AU: initialised in 3.2 s, saved state 900 bytes\n\
         Told no time; silent; peak each second: 0.000 0.000\n\
         Told 120 bpm, 4/4, playing from bar 1: asked for beat and tempo: 3, musical time: 2, transport: 1, transport (2): 0; made sound; peak each second: 0.000 0.250\n\
         Told 120 bpm, 4/4, stopped at bar 1: asked for no time; silent; peak each second: 0.000\n"
    );
}

#[test]
fn the_state_report_says_which_words_can_be_read_in_the_saved_state() {
    assert_eq!(
        state_report(b"..star..", &["star".to_string(), "moon".to_string()]),
        "Saved state: 8 bytes\n\"star\": readable in it\n\"moon\": not readable in it\n"
    );
}

#[test]
fn what_was_asked_since_is_the_difference_of_each_count() {
    let before = Asked { beat_and_tempo: 2, musical_time: 0, transport: 5, transport_2: 1 };
    let after = Asked { beat_and_tempo: 7, musical_time: 3, transport: 5, transport_2: 1 };
    assert_eq!(after.since(before), Asked { beat_and_tempo: 5, musical_time: 3, transport: 0, transport_2: 0 });
}
