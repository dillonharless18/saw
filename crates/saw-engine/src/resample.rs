use rubato::audioadapter::Adapter;
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler};

use crate::stereo::Stereo;

const CHANNELS: usize = 2;
const LEFT: usize = 0;
const RIGHT: usize = 1;
const CHUNK_FRAMES: usize = 1_024;

pub fn at_rate(frames: Vec<Stereo>, from: u32, to: u32) -> Result<Vec<Stereo>, String> {
    if from == to || frames.is_empty() {
        return Ok(frames);
    }
    let mut resampled = converted(&frames, from, to)?;
    resampled.resize(frames_at_rate(frames.len(), from, to), Stereo::SILENCE);
    Ok(resampled)
}

fn frames_at_rate(frames: usize, from: u32, to: u32) -> usize {
    (frames as u64 * u64::from(to)).div_ceil(u64::from(from)) as usize
}

fn converted(frames: &[Stereo], from: u32, to: u32) -> Result<Vec<Stereo>, String> {
    let interleaved: Vec<f32> = frames.iter().flat_map(|frame| [frame.left, frame.right]).collect();
    let input = InterleavedSlice::new(&interleaved, CHANNELS, frames.len()).map_err(|e| e.to_string())?;
    let mut resampler = Fft::<f32>::new(from as usize, to as usize, CHUNK_FRAMES, CHANNELS, FixedSync::Both).map_err(|e| e.to_string())?;
    let output = resampler.process_all(&input, frames.len(), None).map_err(|e| e.to_string())?;
    Ok((0..output.frames()).map(|frame| stereo_at(&output, frame)).collect())
}

fn stereo_at(output: &dyn Adapter<f32>, frame: usize) -> Stereo {
    let sample = |channel| output.read_sample(channel, frame).unwrap_or(0.0);
    Stereo { left: sample(LEFT), right: sample(RIGHT) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CD_RATE: u32 = 44_100;
    const DEVICE_RATE: u32 = 48_000;
    const LEVEL: f32 = 0.5;
    const PAST_THE_RESAMPLERS_EDGES: std::ops::Range<usize> = 1_000..47_000;

    fn steady(frames: usize) -> Vec<Stereo> {
        vec![Stereo { left: LEVEL, right: -LEVEL }; frames]
    }

    #[test]
    fn a_second_at_44_1_khz_is_a_second_at_48_khz() {
        assert_eq!(at_rate(steady(44_100), CD_RATE, DEVICE_RATE).unwrap().len(), 48_000);
    }

    #[test]
    fn a_count_that_does_not_divide_evenly_is_rounded_up_so_the_last_frames_time_is_covered() {
        assert_eq!(frames_at_rate(10, CD_RATE, DEVICE_RATE), 11);
        let up_from_10_000_is_10_884_and_a_bit = 10_885;
        let down_from_10_000_is_9_187_and_a_bit = 9_188;
        assert_eq!(at_rate(steady(10_000), CD_RATE, DEVICE_RATE).unwrap().len(), up_from_10_000_is_10_884_and_a_bit);
        assert_eq!(at_rate(steady(10_000), DEVICE_RATE, CD_RATE).unwrap().len(), down_from_10_000_is_9_187_and_a_bit);
    }

    #[test]
    fn audio_already_at_the_rate_is_handed_back_as_it_is() {
        let frames: Vec<Stereo> = (0..100).map(|n| Stereo::centred(n as f32 / 100.0)).collect();

        assert_eq!(at_rate(frames.clone(), DEVICE_RATE, DEVICE_RATE).unwrap(), frames);
    }

    #[test]
    fn a_steady_level_keeps_its_level_on_each_side_once_converted() {
        let resampled = at_rate(steady(44_100), CD_RATE, DEVICE_RATE).unwrap();
        let settled = &resampled[PAST_THE_RESAMPLERS_EDGES];

        assert!(settled.iter().all(|f| (f.left - LEVEL).abs() < 1e-3 && (f.right + LEVEL).abs() < 1e-3), "{:?}", settled.first());
    }

    #[test]
    fn a_tone_keeps_its_pitch_and_its_time_to_within_a_frame_once_converted() {
        const HZ: f64 = 441.0;
        let tone: Vec<Stereo> = (0..44_100).map(|n| Stereo::centred((std::f64::consts::TAU * HZ * n as f64 / f64::from(CD_RATE)).sin() as f32)).collect();
        let resampled = at_rate(tone, CD_RATE, DEVICE_RATE).unwrap();
        let expected = |n: usize| (std::f64::consts::TAU * HZ * n as f64 / f64::from(DEVICE_RATE)).sin() as f32;

        let what_one_frame_late_would_be_off_by = (std::f64::consts::TAU * HZ / f64::from(DEVICE_RATE)) as f32;
        let worst = PAST_THE_RESAMPLERS_EDGES.map(|n| (resampled[n].left - expected(n)).abs()).fold(0.0, f32::max);

        assert!(worst < what_one_frame_late_would_be_off_by, "{worst}");
    }

    #[test]
    fn a_rate_of_nothing_is_refused_rather_than_divided_by() {
        assert!(at_rate(steady(100), 0, DEVICE_RATE).is_err());
    }
}
