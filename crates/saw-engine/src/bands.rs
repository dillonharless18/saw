use std::f64::consts::SQRT_2;

use crate::Stereo;
use crate::biquad::{Biquad, through};

pub const OCTAVE_BANDS_HZ: [f64; 10] = [31.5, 63.0, 125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0];
pub const WINDOW_SECONDS: f64 = 0.4;

#[derive(Debug, Clone, PartialEq)]
pub struct BandLevels {
    pub windows: Vec<[Option<f64>; OCTAVE_BANDS_HZ.len()]>,
}

pub fn band_edges_hz(centre_hz: f64) -> (f64, f64) {
    (centre_hz / SQRT_2, centre_hz * SQRT_2)
}

fn band_filters(centre_hz: f64, sample_rate: u32) -> [Biquad; 4] {
    let (low, high) = band_edges_hz(centre_hz);
    let high_pass = Biquad::high_pass(low, sample_rate);
    let low_pass = Biquad::low_pass(high.min(f64::from(sample_rate) * 0.49), sample_rate);
    [high_pass, high_pass, low_pass, low_pass]
}

fn banded(centre_hz: f64, sample_rate: u32, mono: &[f64]) -> (Vec<f64>, f64) {
    let filters = band_filters(centre_hz, sample_rate);
    let gain_at_centre = filters.iter().map(|filter| filter.gain_at(centre_hz, sample_rate)).product();
    (through(&filters, mono), gain_at_centre)
}

pub fn frames_a_window(sample_rate: u32) -> usize {
    (f64::from(sample_rate) * WINDOW_SECONDS).round() as usize
}

impl BandLevels {
    pub fn of(frames: &[Stereo], sample_rate: u32) -> BandLevels {
        let mono: Vec<f64> = frames.iter().map(|frame| 0.5 * (f64::from(frame.left) + f64::from(frame.right))).collect();
        let window = frames_a_window(sample_rate);
        let banded: Vec<(Vec<f64>, f64)> = OCTAVE_BANDS_HZ.iter().map(|&centre| banded(centre, sample_rate, &mono)).collect();
        let level_in = |(band, gain_at_centre): &(Vec<f64>, f64), at: usize| {
            let power = band[at * window..(at + 1) * window].iter().map(|x| x * x).sum::<f64>() / window as f64;
            (power > 0.0).then(|| 10.0 * (power / (gain_at_centre * gain_at_centre)).log10())
        };
        let windows = (0..mono.len() / window).map(|at| std::array::from_fn(|band| level_in(&banded[band], at))).collect();
        BandLevels { windows }
    }
}

#[cfg(test)]
mod tests {
    use std::f64::consts::PI;

    use super::*;

    const RATE: u32 = 48_000;

    fn sine(hz: f64, seconds: f64) -> Vec<Stereo> {
        (0..(seconds * f64::from(RATE)) as usize).map(|n| Stereo::centred((0.5 * (2.0 * PI * hz * n as f64 / f64::from(RATE)).sin()) as f32)).collect()
    }

    fn loudest_band_and_the_next(levels: &BandLevels) -> (usize, f64) {
        let last = levels.windows.last().expect("a window");
        let mut by_level: Vec<(usize, f64)> = last.iter().enumerate().map(|(band, level)| (band, level.unwrap_or(f64::NEG_INFINITY))).collect();
        by_level.sort_by(|a, b| b.1.total_cmp(&a.1));
        (by_level[0].0, by_level[0].1 - by_level[1].1)
    }

    #[test]
    fn a_tone_is_loudest_in_its_own_octave_band() {
        for (hz, band) in [(60.0, 1), (2_000.0, 6), (300.0, 3)] {
            let (loudest, _) = loudest_band_and_the_next(&BandLevels::of(&sine(hz, 2.0), RATE));
            assert_eq!(OCTAVE_BANDS_HZ[loudest], OCTAVE_BANDS_HZ[band], "{hz} Hz");
        }
    }

    #[test]
    fn a_tone_at_a_bands_centre_reads_its_level_there_and_its_neighbours_are_further_down_than_strong_reaches() {
        let levels = BandLevels::of(&sine(1_000.0, 2.0), RATE);
        let a_sine_at_half_scale_in_mono = 10.0 * (0.5f64 * 0.5 / 2.0).log10();
        assert!((levels.windows[1][5].unwrap() - a_sine_at_half_scale_in_mono).abs() < 0.1);
        let (_, clear_by) = loudest_band_and_the_next(&levels);
        assert!(clear_by > 9.0, "clear by {clear_by} dB");
    }

    #[test]
    fn the_windows_are_400_ms_each_and_a_part_window_at_the_end_is_left_out() {
        assert_eq!(BandLevels::of(&sine(100.0, 1.0), RATE).windows.len(), 2);
    }
}
