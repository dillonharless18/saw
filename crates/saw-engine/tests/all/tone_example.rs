use std::f32::consts::TAU;
use std::path::PathBuf;

use saw_core::{OCTAVE_BANDS, TimeSignature};
use saw_engine::{ReadError, Stereo, centroid_hz, decoded_example, measure_example, most_example_frames, wav_file};

use crate::built_m4a::{Alac, Packet, alac_m4a};
use crate::built_signals::Noise;
use crate::counting::{MIB, most_bytes_held_while};

const RATE: u32 = 44_100;
const A_MINOR_HZ: [f32; 3] = [220.0, 261.63, 329.63];

fn clicks_over_a_chord(bpm: f32, seconds: f32) -> Vec<Stereo> {
    let beat = 60.0 / bpm;
    let mut noise = Noise(3);
    (0..(seconds * RATE as f32) as usize)
        .map(|n| {
            let t = n as f32 / RATE as f32;
            let since_beat = t % beat;
            let click = 0.8 * (-since_beat / 0.01).exp() * noise.next();
            let chord: f32 = A_MINOR_HZ.iter().map(|hz| 0.1 * (TAU * hz * t).sin() + 0.03 * (TAU * 2.0 * hz * t).sin()).sum();
            Stereo::centred(click + chord)
        })
        .collect()
}

fn scratch(test: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("tone-example-{test}"));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn an_example_reads_its_tempo_key_loudness_and_bands() {
    let example = measure_example(&clicks_over_a_chord(100.0, 20.0), RATE, TimeSignature::new(4, 4));

    let bpm = example.tempo_bpm.expect("a tempo");
    assert!((bpm - 100.0).abs() < 1.0, "{bpm}");
    let key = example.key.expect("a key");
    assert_eq!((key.root, key.minor), (9, true), "{key:?}");
    assert!((example.seconds - 20.0).abs() < 0.01);
    assert!(example.integrated_lufs.is_some() && example.crest_db.is_some());
    assert_eq!(example.bands_db.len(), OCTAVE_BANDS);
    assert!(example.bands_db.iter().any(Option::is_some));
    assert!(example.centroid_hz.is_some());
}

#[test]
fn silence_reads_no_tempo_no_key_and_no_drums() {
    let example = measure_example(&vec![Stereo::SILENCE; RATE as usize * 5], RATE, TimeSignature::new(4, 4));

    assert_eq!(example.tempo_bpm, None);
    assert_eq!(example.key, None);
    assert_eq!(example.drums.as_read, None);
    assert_eq!(example.centroid_hz, None);
}

#[test]
fn the_centroid_of_a_sine_is_its_frequency() {
    let sine: Vec<f32> = (0..RATE as usize * 2).map(|n| (TAU * 1_000.0 * n as f32 / RATE as f32).sin()).collect();

    let centroid = centroid_hz(&sine, RATE).unwrap();

    assert!((centroid - 1_000.0).abs() < 30.0, "{centroid}");
}

#[test]
fn a_wav_example_is_decoded_through_the_wav_reader() {
    let folder = scratch("wav");
    let path = folder.join("Example.WAV");
    let frames = clicks_over_a_chord(100.0, 1.0);
    std::fs::write(&path, wav_file(&frames, RATE)).unwrap();

    let decoded = decoded_example(&path).unwrap();

    assert_eq!(decoded.rate, RATE);
    assert_eq!(decoded.frames.len(), frames.len());
}

#[test]
fn a_file_that_is_not_audio_is_refused_as_not_decodable() {
    let folder = scratch("not-audio");
    for name in ["song.mp3", "song.m4a"] {
        let path = folder.join(name);
        std::fs::write(&path, b"these words are not a song").unwrap();

        assert!(matches!(decoded_example(&path), Err(ReadError::CannotDecode(_))), "{name}");
    }
    assert!(matches!(decoded_example(&folder.join("missing.mp3")), Err(ReadError::CannotOpen(_))));
}

fn alac_example(test: &str, alac: Alac, entry_rate: u32, packets: &[Vec<u8>]) -> PathBuf {
    let path = scratch(test).join("Example.m4a");
    std::fs::write(&path, alac_m4a(alac, entry_rate, packets)).unwrap();
    path
}

fn whole_pair() -> Vec<u8> {
    Packet::default().silent_pair(Alac::STEREO.frame_length).ended()
}

#[test]
fn an_alac_example_is_decoded() {
    let path = alac_example("alac", Alac::STEREO, RATE, &[whole_pair(), whole_pair()]);

    let decoded = decoded_example(&path).unwrap();

    assert_eq!((decoded.rate, decoded.frames.len()), (RATE, 8_192));
}

#[test]
fn a_compressed_example_at_a_rate_saw_does_not_read_is_refused() {
    for rate in [1, 4, 7_999] {
        let path = alac_example("alac-rate", Alac::STEREO, rate, &[whole_pair(), whole_pair()]);

        assert!(matches!(decoded_example(&path), Err(ReadError::CannotDecode(_))), "{rate}");
    }
}

#[test]
fn an_alac_example_whose_packets_are_longer_than_saw_reads_is_refused_before_it_is_held() {
    let alac = Alac { frame_length: 1 << 24, ..Alac::STEREO };
    let path = alac_example("alac-long-packets", alac, RATE, &[whole_pair()]);

    let (decoded, held) = most_bytes_held_while(|| decoded_example(&path));

    assert!(matches!(decoded, Err(ReadError::CannotDecode(_))));
    assert!(held < 16 * MIB, "{held}");
}

#[test]
fn an_alac_example_whose_packets_hold_no_frames_is_refused() {
    let alac = Alac { frame_length: 0, ..Alac::STEREO };
    let path = alac_example("alac-empty-packets", alac, RATE, &[Packet::default().silent_pair(0).ended()]);

    assert!(matches!(decoded_example(&path), Err(ReadError::CannotDecode(_))));
}

#[test]
fn an_alac_packet_longer_than_its_frame_is_skipped() {
    let path = alac_example("alac-partial", Alac::STEREO, RATE, &[Packet::default().partial_pair(u32::MAX).ended(), whole_pair()]);

    assert_eq!(decoded_example(&path).unwrap().frames.len(), 4_096);
}

#[test]
fn an_alac_packet_predicting_from_more_samples_than_it_holds_is_skipped() {
    let mono = Alac { channels: 1, ..Alac::STEREO };
    let whole = Packet::default().silent_single(mono.frame_length).ended();
    let path = alac_example("alac-predicted", mono, RATE, &[Packet::default().predicted_single(2, 5).ended(), whole]);

    assert_eq!(decoded_example(&path).unwrap().frames.len(), 4_096);
}

#[test]
fn an_alac_packet_is_checked_element_by_element_past_a_compressed_one() {
    let frames = Alac::STEREO.frame_length;
    let two_singles = Packet::default().silent_single(frames).silent_single(frames).ended();
    let overrunning_second = Packet::default().silent_single(frames).partial_single(u32::MAX).ended();
    let path = alac_example("alac-elements", Alac::STEREO, RATE, &[two_singles, overrunning_second, whole_pair()]);

    assert_eq!(decoded_example(&path).unwrap().frames.len(), 8_192);
}

#[test]
fn an_example_is_read_for_up_to_the_samples_of_ten_minutes_of_stereo_at_48_khz() {
    assert_eq!(most_example_frames(44_100, 2), 600 * 44_100);
    assert_eq!(most_example_frames(48_000, 2), 600 * 48_000);
    assert_eq!(most_example_frames(48_000, 1), 600 * 48_000);
    assert_eq!(most_example_frames(96_000, 2), 300 * 96_000);
    assert_eq!(most_example_frames(768_000, 8), 600 * 48_000 / 4);
}

#[test]
fn the_alac_packet_check_mirrors_the_locked_alac_decoder() {
    let lock = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.lock")).unwrap();

    assert!(lock.contains("name = \"symphonia-codec-alac\"\nversion = \"0.5.5\"\n"), "read alac.rs against the new decoder, then update this version");
}
