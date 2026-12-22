use std::fs::File;
use std::io::{BufReader, ErrorKind};
use std::path::Path;

use saw_core::{DrumShares, DrumsAtEachTempo, TimeSignature, ToneExample, ToneKey, ToneSwing};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use crate::alac::AlacCookie;
use crate::bands::BandLevels;
use crate::drum_habits::{DrumHabits, drum_habits_at_each_tempo};
use crate::fft::{hann, windowed_fft};
use crate::key::measure_key;
use crate::loudness::Loudness;
use crate::rhythm::rhythm;
use crate::stereo::Stereo;
use crate::wav::{Decoded, ReadError, check_rate_read, in_frames, wav_frames};

pub const EXAMPLE_ENDINGS: [&str; 6] = ["wav", "wave", "mp3", "m4a", "aac", "mp4"];
const WAV_ENDINGS: [&str; 2] = ["wav", "wave"];
const CENTROID_FRAME: usize = 2_048;
pub const MOST_EXAMPLE_SECONDS: u32 = 600;
const MOST_EXAMPLE_SAMPLES: usize = MOST_EXAMPLE_SECONDS as usize * 48_000 * 2;

pub fn decoded_example(path: &Path) -> Result<Decoded, ReadError> {
    let file = File::open(path).map_err(|e| ReadError::CannotOpen(e.to_string()))?;
    let ending = path.extension().and_then(|ending| ending.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
    if WAV_ENDINGS.contains(&ending.as_str()) {
        return wav_frames(BufReader::new(file));
    }
    compressed_frames(file, &ending)
}

fn compressed_frames(file: File, ending: &str) -> Result<Decoded, ReadError> {
    let cannot_decode = |why: SymphoniaError| ReadError::CannotDecode(why.to_string());
    let mut hint = Hint::new();
    hint.with_extension(ending);
    let source = MediaSourceStream::new(Box::new(file), Default::default());
    let mut format = symphonia::default::get_probe()
        .format(&hint, source, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(cannot_decode)?
        .format;
    let track = format
        .tracks()
        .iter()
        .find(|track| track.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| ReadError::CannotDecode("it holds no audio SAW can read".to_string()))?;
    let (track_id, rate) = (track.id, track.codec_params.sample_rate.unwrap_or(0));
    check_rate_read(rate)?;
    let alac = AlacCookie::of(&track.codec_params)?;
    let mut decoder = symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default()).map_err(cannot_decode)?;
    let mut samples: Vec<f32> = Vec::new();
    let mut channels = 0;
    let mut buffer: Option<SampleBuffer<f32>> = None;
    let most_samples = |channels: usize| channels * most_example_frames(rate, channels);
    while channels == 0 || samples.len() < most_samples(channels) {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(SymphoniaError::IoError(error)) if error.kind() == ErrorKind::UnexpectedEof => break,
            Err(error) => return Err(cannot_decode(error)),
        };
        if packet.track_id() != track_id || alac.is_some_and(|cookie| !cookie.packet_in_bounds(packet.buf())) {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(decoded) => {
                let spec = *decoded.spec();
                if channels != 0 && channels != spec.channels.count() {
                    return Err(ReadError::CannotDecode("its number of channels changes part way through".to_string()));
                }
                channels = spec.channels.count();
                let room = buffer.as_ref().map_or(0, SampleBuffer::capacity);
                if room < decoded.capacity() * channels {
                    buffer = Some(SampleBuffer::<f32>::new(decoded.capacity() as u64, spec));
                }
                let buffer = buffer.as_mut().expect("a buffer with room was made");
                buffer.copy_interleaved_ref(decoded);
                samples.extend_from_slice(buffer.samples());
            }
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(error) => return Err(cannot_decode(error)),
        }
    }
    if samples.is_empty() || channels == 0 {
        return Err(ReadError::CannotDecode("it holds no sound".to_string()));
    }
    samples.truncate(most_samples(channels));
    Ok(Decoded { frames: in_frames(&samples, channels as u16), rate })
}

pub fn most_example_frames(rate: u32, channels: usize) -> usize {
    (MOST_EXAMPLE_SECONDS as usize * rate as usize).min(MOST_EXAMPLE_SAMPLES / channels.max(1))
}

pub fn measure_example(frames: &[Stereo], rate: u32, meter: TimeSignature) -> ToneExample {
    let mono: Vec<f32> = frames.iter().map(|frame| 0.5 * (frame.left + frame.right)).collect();
    let rhythm = rhythm(&mono, rate);
    let drums = rhythm.as_ref().map(|read| drum_habits_at_each_tempo(&mono, rate, read, meter));
    let loudness = Loudness::of(frames, rate);
    ToneExample {
        seconds: frames.len() as f64 / f64::from(rate),
        tempo_bpm: rhythm.as_ref().map(|read| f64::from(read.bpm)),
        key: measure_key(&mono, rate).map(|read| ToneKey {
            root: read.key.root(),
            minor: read.key.scale().id == "minor",
            strength: f64::from(read.strength),
            relative_strength: f64::from(read.relative_strength),
        }),
        swing: rhythm.as_ref().and_then(|read| read.swing).map(|swing| ToneSwing::clamped(swing.step, f64::from(swing.percent))),
        drums: drums.map_or_else(DrumsAtEachTempo::default, |each| DrumsAtEachTempo {
            as_read: each.as_read.map(shares_of),
            half: each.half.map(shares_of),
            double: each.double.map(shares_of),
        }),
        integrated_lufs: loudness.integrated_lufs,
        crest_db: loudness.crest_db(),
        centroid_hz: centroid_hz(&mono, rate),
        bands_db: band_levels(frames, rate),
    }
}

fn shares_of(habits: DrumHabits) -> DrumShares {
    let widened = |shares: Vec<f32>| shares.into_iter().map(f64::from).collect();
    DrumShares { low: widened(habits.low), mid: widened(habits.mid), high: widened(habits.high) }
}

fn band_levels(frames: &[Stereo], rate: u32) -> Vec<Option<f64>> {
    let levels = BandLevels::of(frames, rate);
    (0..saw_core::OCTAVE_BANDS)
        .map(|band| {
            let mut heard: Vec<f64> = levels.windows.iter().filter_map(|window| window[band]).collect();
            heard.sort_by(f64::total_cmp);
            heard.get(heard.len() / 2).copied()
        })
        .collect()
}

pub fn centroid_hz(samples: &[f32], rate: u32) -> Option<f64> {
    let window = hann(CENTROID_FRAME);
    let (mut re, mut im) = (vec![0.0; CENTROID_FRAME], vec![0.0; CENTROID_FRAME]);
    let hz_per_bin = f64::from(rate) / CENTROID_FRAME as f64;
    let (mut weighted, mut power) = (0.0, 0.0);
    for frame in samples.as_chunks::<CENTROID_FRAME>().0 {
        windowed_fft(frame, &window, &mut re, &mut im);
        for bin in 1..=CENTROID_FRAME / 2 {
            let bin_power = f64::from(re[bin] * re[bin] + im[bin] * im[bin]);
            weighted += bin as f64 * hz_per_bin * bin_power;
            power += bin_power;
        }
    }
    (power > 0.0).then(|| weighted / power)
}
