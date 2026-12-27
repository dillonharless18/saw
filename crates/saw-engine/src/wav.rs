use std::fs::File;
use std::io::{self, BufWriter, Cursor, Read, Seek, Write};
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

use hound::{SampleFormat, WavReader, WavSpec, WavWriter};
use saw_core::storage::MAX_AUDIO_RATE;

use crate::stereo::Stereo;

const STEREO: u16 = 2;
const WRITTEN_BITS: u16 = 24;
const STEPS_TO_FULL_SCALE_IN_24_BITS: i32 = 1 << (WRITTEN_BITS - 1);
const LOWEST_24_BIT_SAMPLE: i32 = -STEPS_TO_FULL_SCALE_IN_24_BITS;
const HIGHEST_24_BIT_SAMPLE: i32 = STEPS_TO_FULL_SCALE_IN_24_BITS - 1;
const LOWEST_RATE_READ: u32 = 8_000;
const RATES_READ: RangeInclusive<u32> = LOWEST_RATE_READ..=MAX_AUDIO_RATE;
const BYTES_A_WRITTEN_FRAME: u64 = STEREO as u64 * WRITTEN_BITS as u64 / 8;
const ROOM_FOR_THE_HEADER: u64 = 1_024;
const SILENCE_FRAMES_A_PUT: usize = 1_024;
pub const MOST_FRAMES_A_WAV_FILE_HOLDS: u64 = (u32::MAX as u64 - ROOM_FOR_THE_HEADER) / BYTES_A_WRITTEN_FRAME;
const BYTES_A_FLOAT_FRAME: u64 = STEREO as u64 * FLOAT_BITS as u64 / 8;
pub const MOST_FRAMES_A_FLOAT_WAV_FILE_HOLDS: u64 = (u32::MAX as u64 - ROOM_FOR_THE_HEADER) / BYTES_A_FLOAT_FRAME;

#[derive(Debug, Clone, PartialEq)]
pub struct Decoded {
    pub frames: Vec<Stereo>,
    pub rate: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadError {
    CannotOpen(String),
    CannotDecode(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WavShape {
    pub frames: u64,
    pub rate: u32,
}

pub fn wav_shape(reader: impl Read) -> Result<WavShape, ReadError> {
    let wav = WavReader::new(reader).map_err(cannot_decode)?;
    let rate = wav.spec().sample_rate;
    check_rate_read(rate)?;
    match u64::from(wav.duration()) {
        0 => Err(ReadError::CannotDecode("it holds no sound".to_string())),
        frames => Ok(WavShape { frames, rate }),
    }
}

pub fn wav_frames(reader: impl Read) -> Result<Decoded, ReadError> {
    let (samples, spec) = decoded_samples(reader)?;
    Ok(Decoded { frames: in_frames(&samples, spec.channels), rate: spec.sample_rate })
}

fn decoded_samples(reader: impl Read) -> Result<(Vec<f32>, WavSpec), ReadError> {
    let mut wav = WavReader::new(reader).map_err(cannot_decode)?;
    let spec = wav.spec();
    check_rate_read(spec.sample_rate)?;
    Ok((full_scale_samples(&mut wav, spec)?, spec))
}

pub(crate) fn is_a_rate_read(rate: u32) -> bool {
    RATES_READ.contains(&rate)
}

pub(crate) fn check_rate_read(rate: u32) -> Result<(), ReadError> {
    if !is_a_rate_read(rate) {
        return Err(ReadError::CannotDecode(format!(
            "its rate is {rate} a second, and SAW reads audio from {} to {} a second",
            RATES_READ.start(),
            RATES_READ.end()
        )));
    }
    Ok(())
}

fn full_scale_samples(wav: &mut WavReader<impl Read>, spec: WavSpec) -> Result<Vec<f32>, ReadError> {
    let samples: Result<Vec<f32>, hound::Error> = match spec.sample_format {
        SampleFormat::Float => wav.samples::<f32>().collect(),
        SampleFormat::Int => wav.samples::<i32>().map(|sample| sample.map(|s| at_full_scale(s, spec.bits_per_sample))).collect(),
    };
    samples.map_err(cannot_decode)
}

fn at_full_scale(sample: i32, bits: u16) -> f32 {
    (f64::from(sample) / f64::from(1u32 << (bits - 1))) as f32
}

pub(crate) fn in_frames(samples: &[f32], channels: u16) -> Vec<Stereo> {
    samples.chunks_exact(usize::from(channels)).map(as_stereo).collect()
}

fn as_stereo(frame: &[f32]) -> Stereo {
    match frame {
        [mono] => Stereo::centred(*mono),
        [left, right, ..] => Stereo { left: *left, right: *right },
        [] => Stereo::SILENCE,
    }
}

const MONO: u16 = 1;
const FLOAT_BITS: u16 = 32;

#[derive(Debug, Clone, PartialEq)]
pub struct MonoSound {
    pub samples: Vec<f32>,
    pub rate: u32,
}

pub fn mono_float_wav_file(sound: &MonoSound) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    write_mono_float(&mut bytes, sound).expect("writing to memory cannot fail");
    bytes.into_inner()
}

fn write_mono_float(bytes: &mut Cursor<Vec<u8>>, sound: &MonoSound) -> hound::Result<()> {
    let spec = WavSpec { channels: MONO, sample_rate: sound.rate, bits_per_sample: FLOAT_BITS, sample_format: SampleFormat::Float };
    let mut writer = WavWriter::new(bytes, spec)?;
    sound.samples.iter().try_for_each(|&sample| writer.write_sample(sample))?;
    writer.finalize()
}

pub fn mono_wav(reader: impl Read) -> Result<MonoSound, ReadError> {
    let (samples, spec) = decoded_samples(reader)?;
    let first_channel = in_frames(&samples, spec.channels).iter().map(|frame| frame.left).collect();
    Ok(MonoSound { samples: first_channel, rate: spec.sample_rate })
}

pub fn wav_file(frames: &[Stereo], sample_rate: u32) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    write_24_bit_stereo(&mut bytes, frames, sample_rate).expect("writing to memory cannot fail");
    bytes.into_inner()
}

fn write_24_bit_stereo(bytes: &mut Cursor<Vec<u8>>, frames: &[Stereo], sample_rate: u32) -> hound::Result<()> {
    let mut writer = WavWriter::new(bytes, written_spec(sample_rate))?;
    put_frames(&mut writer, frames)?;
    writer.finalize()
}

fn written_spec(sample_rate: u32) -> WavSpec {
    WavSpec { channels: STEREO, sample_rate, bits_per_sample: WRITTEN_BITS, sample_format: SampleFormat::Int }
}

fn float_spec(sample_rate: u32) -> WavSpec {
    WavSpec { channels: STEREO, sample_rate, bits_per_sample: FLOAT_BITS, sample_format: SampleFormat::Float }
}

fn put_frames<W: Write + Seek>(writer: &mut WavWriter<W>, frames: &[Stereo]) -> hound::Result<()> {
    for frame in frames {
        writer.write_sample(in_24_bits(frame.left))?;
        writer.write_sample(in_24_bits(frame.right))?;
    }
    Ok(())
}

fn put_float_frames<W: Write + Seek>(writer: &mut WavWriter<W>, frames: &[Stereo]) -> hound::Result<()> {
    for frame in frames {
        writer.write_sample(frame.left)?;
        writer.write_sample(frame.right)?;
    }
    Ok(())
}

pub fn float_wav_file(frames: &[Stereo], sample_rate: u32) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    let written = WavWriter::new(&mut bytes, float_spec(sample_rate)).and_then(|mut writer| {
        put_float_frames(&mut writer, frames)?;
        writer.finalize()
    });
    written.expect("writing to memory cannot fail");
    bytes.into_inner()
}

pub struct WavFileWriter {
    writer: WavWriter<BufWriter<File>>,
    path: PathBuf,
}

impl WavFileWriter {
    pub fn create(path: &Path, sample_rate: u32) -> io::Result<Self> {
        Self::create_as(path, written_spec(sample_rate))
    }

    pub fn create_float(path: &Path, sample_rate: u32) -> io::Result<Self> {
        Self::create_as(path, float_spec(sample_rate))
    }

    fn create_as(path: &Path, spec: WavSpec) -> io::Result<Self> {
        let writer = WavWriter::create(path, spec).map_err(as_io_error)?;
        Ok(Self { writer, path: path.to_path_buf() })
    }

    pub fn append_to(path: &Path) -> io::Result<Self> {
        let writer = WavWriter::append(path).map_err(as_io_error)?;
        Ok(Self { writer, path: path.to_path_buf() })
    }

    pub fn put(&mut self, frames: &[Stereo]) -> io::Result<()> {
        let put = match self.writer.spec().sample_format {
            SampleFormat::Float => put_float_frames(&mut self.writer, frames),
            SampleFormat::Int => put_frames(&mut self.writer, frames),
        };
        put.map_err(as_io_error)
    }

    pub fn put_silence(&mut self, frames: u64) -> io::Result<()> {
        let silence = [Stereo::SILENCE; SILENCE_FRAMES_A_PUT];
        let mut left = frames;
        while left > 0 {
            let now = left.min(SILENCE_FRAMES_A_PUT as u64);
            self.put(&silence[..now as usize])?;
            left -= now;
        }
        Ok(())
    }

    pub fn finish(self) -> io::Result<()> {
        self.writer.finalize().map_err(as_io_error)?;
        File::open(&self.path)?.sync_all()
    }
}

fn as_io_error(error: hound::Error) -> io::Error {
    match error {
        hound::Error::IoError(error) => error,
        other => io::Error::other(other),
    }
}

pub(crate) fn rounds_to_zero_in_24_bits(sample: f32) -> bool {
    in_24_bits(sample) == 0
}

fn in_24_bits(sample: f32) -> i32 {
    ((sample * STEPS_TO_FULL_SCALE_IN_24_BITS as f32).round() as i32).clamp(LOWEST_24_BIT_SAMPLE, HIGHEST_24_BIT_SAMPLE)
}

fn cannot_decode(error: hound::Error) -> ReadError {
    ReadError::CannotDecode(error.to_string())
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use hound::WavWriter;

    use super::*;

    const RATE: u32 = 44_100;

    fn wav<S: hound::Sample + Copy>(channels: u16, bits: u16, format: SampleFormat, samples: &[S]) -> Cursor<Vec<u8>> {
        let spec = WavSpec { channels, sample_rate: RATE, bits_per_sample: bits, sample_format: format };
        let mut file = Cursor::new(Vec::new());
        let mut writer = WavWriter::new(&mut file, spec).unwrap();
        for &sample in samples {
            writer.write_sample(sample).unwrap();
        }
        writer.finalize().unwrap();
        file.set_position(0);
        file
    }

    #[test]
    fn a_wavs_shape_is_its_frames_and_rate_read_from_its_header() {
        let stereo = wav(2, 16, SampleFormat::Int, &[1i16, 2, 3, 4, 5, 6]);
        assert_eq!(wav_shape(stereo), Ok(WavShape { frames: 3, rate: RATE }));
        let mono = wav(1, 32, SampleFormat::Float, &[0.5f32; 7]);
        assert_eq!(wav_shape(mono), Ok(WavShape { frames: 7, rate: RATE }));
    }

    #[test]
    fn a_file_that_is_no_wav_or_holds_no_sound_has_no_shape() {
        assert!(matches!(wav_shape(Cursor::new(b"not a wav".to_vec())), Err(ReadError::CannotDecode(_))));
        assert!(matches!(wav_shape(wav::<i16>(1, 16, SampleFormat::Int, &[])), Err(ReadError::CannotDecode(_))));
    }

    fn assert_refused_as_not_decodable(read: Result<Decoded, ReadError>) {
        assert!(matches!(read, Err(ReadError::CannotDecode(_))), "{read:?}");
    }

    fn lefts_and_rights(decoded: &Decoded) -> Vec<(f32, f32)> {
        decoded.frames.iter().map(|frame| (frame.left, frame.right)).collect()
    }

    #[test]
    fn a_16_bit_mono_wav_is_read_centred_at_full_scale_and_at_its_own_rate() {
        let decoded = wav_frames(wav(1, 16, SampleFormat::Int, &[0i16, 16_384, -32_768])).unwrap();

        assert_eq!(decoded.rate, RATE);
        assert_eq!(lefts_and_rights(&decoded), vec![(0.0, 0.0), (0.5, 0.5), (-1.0, -1.0)]);
    }

    #[test]
    fn an_8_bit_wav_is_read_at_full_scale() {
        let decoded = wav_frames(wav(1, 8, SampleFormat::Int, &[0i8, 64, -128])).unwrap();

        assert_eq!(lefts_and_rights(&decoded), vec![(0.0, 0.0), (0.5, 0.5), (-1.0, -1.0)]);
    }

    #[test]
    fn a_24_bit_wav_is_read_at_full_scale() {
        let decoded = wav_frames(wav(1, 24, SampleFormat::Int, &[0i32, 4_194_304, -8_388_608, 8_388_607])).unwrap();

        assert_eq!(lefts_and_rights(&decoded), vec![(0.0, 0.0), (0.5, 0.5), (-1.0, -1.0), (8_388_607.0 / 8_388_608.0, 8_388_607.0 / 8_388_608.0)]);
    }

    #[test]
    fn a_32_bit_integer_wav_is_read_at_full_scale() {
        let decoded = wav_frames(wav(1, 32, SampleFormat::Int, &[0i32, 1_073_741_824, i32::MIN])).unwrap();

        assert_eq!(lefts_and_rights(&decoded), vec![(0.0, 0.0), (0.5, 0.5), (-1.0, -1.0)]);
    }

    #[test]
    fn a_float_wav_is_read_as_it_is_written() {
        let decoded = wav_frames(wav(1, 32, SampleFormat::Float, &[0.0f32, 0.25, -0.75])).unwrap();

        assert_eq!(lefts_and_rights(&decoded), vec![(0.0, 0.0), (0.25, 0.25), (-0.75, -0.75)]);
    }

    #[test]
    fn a_stereo_wav_keeps_its_left_and_right() {
        let decoded = wav_frames(wav(2, 16, SampleFormat::Int, &[16_384i16, -16_384, 0, 8_192])).unwrap();

        assert_eq!(lefts_and_rights(&decoded), vec![(0.5, -0.5), (0.0, 0.25)]);
    }

    #[test]
    fn a_wav_of_more_than_two_channels_is_heard_from_its_first_two() {
        let decoded = wav_frames(wav(4, 16, SampleFormat::Int, &[16_384i16, -16_384, 8_192, 8_192, 0, 8_192, 16_384, 16_384])).unwrap();

        assert_eq!(lefts_and_rights(&decoded), vec![(0.5, -0.5), (0.0, 0.25)]);
    }

    #[test]
    fn something_that_is_not_a_wav_is_refused_as_not_decodable() {
        let refused = wav_frames(Cursor::new(b"ID3 this is an mp3, not a riff file at all".to_vec()));

        assert_refused_as_not_decodable(refused);
    }

    #[test]
    fn a_wav_that_ends_part_way_is_refused_as_not_decodable() {
        const HEADER_BYTES: usize = 44;
        let whole = wav(1, 16, SampleFormat::Int, &[1i16; 64]).into_inner();
        let cut_in_its_header = wav_frames(Cursor::new(whole[..HEADER_BYTES / 2].to_vec()));
        let cut_in_its_samples = wav_frames(Cursor::new(whole[..HEADER_BYTES + 16].to_vec()));

        assert_refused_as_not_decodable(cut_in_its_header);
        assert_refused_as_not_decodable(cut_in_its_samples);
    }

    #[test]
    fn an_empty_file_is_refused_as_not_decodable() {
        let refused = wav_frames(Cursor::new(Vec::new()));

        assert_refused_as_not_decodable(refused);
    }

    #[test]
    fn a_wav_whose_header_says_it_has_no_channels_is_refused_as_not_decodable() {
        const CHANNEL_COUNT_AT: usize = 22;
        let mut no_channels = wav(1, 16, SampleFormat::Int, &[1i16; 64]).into_inner();
        no_channels[CHANNEL_COUNT_AT] = 0;
        let refused = wav_frames(Cursor::new(no_channels));

        assert_refused_as_not_decodable(refused);
    }
}
