use std::io::Cursor;

use hound::{SampleFormat, WavReader};
use saw_engine::{MOST_FRAMES_A_WAV_FILE_HOLDS, RENDER_SAMPLE_RATE, Stereo, WavFileWriter, wav_file};

const ONE_24_BIT_STEP: f32 = 1.0 / 8_388_608.0;
const HIGHEST_24_BIT: i32 = 8_388_607;
const LOWEST_24_BIT: i32 = -8_388_608;

fn rendered(frames: &[Stereo]) -> Vec<u8> {
    wav_file(frames, RENDER_SAMPLE_RATE)
}

fn read_back(bytes: Vec<u8>) -> (hound::WavSpec, Vec<i32>) {
    let mut reader = WavReader::new(Cursor::new(bytes)).unwrap();
    let samples = reader.samples::<i32>().collect::<Result<_, _>>().unwrap();
    (reader.spec(), samples)
}

fn left_then_right(frames: &[Stereo]) -> Vec<f32> {
    frames.iter().flat_map(|frame| [frame.left, frame.right]).collect()
}

#[test]
fn a_render_is_written_as_a_48_khz_24_bit_stereo_wav_that_reads_back_within_one_step() {
    let frames: Vec<Stereo> = (0..4_800)
        .map(|i| {
            let phase = i as f32 / 48.0;
            Stereo { left: 0.9 * phase.sin(), right: -0.6 * (phase * 1.7).cos() }
        })
        .collect();

    let (spec, samples) = read_back(rendered(&frames));

    assert_eq!(spec.sample_rate, 48_000);
    assert_eq!(spec.bits_per_sample, 24);
    assert_eq!(spec.channels, 2);
    assert_eq!(spec.sample_format, SampleFormat::Int);
    let written = left_then_right(&frames);
    assert_eq!(samples.len(), written.len());
    for (index, (&read, &sample)) in samples.iter().zip(&written).enumerate() {
        let read = read as f32 * ONE_24_BIT_STEP;
        assert!((read - sample).abs() <= ONE_24_BIT_STEP, "sample {index}: wrote {sample}, read back {read}");
    }
}

#[test]
fn full_scale_is_written_as_the_24_bit_limits_without_wrapping() {
    let frames = vec![Stereo { left: 1.0, right: -1.0 }, Stereo { left: 1.5, right: -1.5 }, Stereo { left: 0.0, right: 0.0 }];

    let (_, samples) = read_back(rendered(&frames));

    assert_eq!(samples, vec![HIGHEST_24_BIT, LOWEST_24_BIT, HIGHEST_24_BIT, LOWEST_24_BIT, 0, 0]);
}

#[test]
fn an_empty_render_is_a_wav_with_no_samples() {
    let (spec, samples) = read_back(rendered(&[]));

    assert_eq!(spec.channels, 2);
    assert!(samples.is_empty());
}

fn scratch(test: &str) -> std::path::PathBuf {
    let folder = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("wav-file-{test}"));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn a_wav_written_to_its_file_in_blocks_then_padded_with_silence_is_the_wav_of_it_all_at_once() {
    let sounding: Vec<Stereo> = (0..1_000).map(|i| Stereo { left: (i as f32 / 100.0).sin() * 0.5, right: -0.25 }).collect();
    let mut whole = sounding.clone();
    whole.resize(3_500, Stereo::SILENCE);
    let file = scratch("blocks-then-silence").join("stem.wav");

    let mut writer = WavFileWriter::create(&file, RENDER_SAMPLE_RATE).unwrap();
    sounding.chunks(256).try_for_each(|block| writer.put(block)).unwrap();
    writer.finish().unwrap();
    let mut padding = WavFileWriter::append_to(&file).unwrap();
    padding.put_silence(2_500).unwrap();
    padding.finish().unwrap();

    assert_eq!(std::fs::read(&file).unwrap(), rendered(&whole));
}

#[test]
fn a_wav_file_holds_at_most_four_gibibytes_of_24_bit_stereo() {
    assert!(MOST_FRAMES_A_WAV_FILE_HOLDS * 6 < u64::from(u32::MAX));
    assert!(MOST_FRAMES_A_WAV_FILE_HOLDS / u64::from(RENDER_SAMPLE_RATE) / 3_600 == 4, "about four hours at 48 kHz");
}
