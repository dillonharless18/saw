use std::f64::consts::SQRT_2;

use crate::Stereo;
use crate::biquad::{Biquad, Filtering, power_of};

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

struct BandFiltering {
    cascade: [Filtering; 4],
    gain_at_centre: f64,
}

impl BandFiltering {
    fn of(centre_hz: f64, sample_rate: u32) -> BandFiltering {
        let filters = band_filters(centre_hz, sample_rate);
        let gain_at_centre = filters.iter().map(|filter| filter.gain_at(centre_hz, sample_rate)).product();
        BandFiltering { cascade: filters.map(Filtering::from_rest), gain_at_centre }
    }

    fn level_of(&mut self, span: &[f64], banded: &mut Vec<f64>) -> Option<f64> {
        banded.clear();
        banded.extend_from_slice(span);
        for filtering in &mut self.cascade {
            filtering.through(banded);
        }
        let power = power_of(banded);
        (power > 0.0).then(|| 10.0 * (power / (self.gain_at_centre * self.gain_at_centre)).log10())
    }
}

pub fn frames_a_window(sample_rate: u32) -> usize {
    (f64::from(sample_rate) * WINDOW_SECONDS).round() as usize
}

impl BandLevels {
    pub fn of(frames: &[Stereo], sample_rate: u32) -> BandLevels {
        let mut bands = OCTAVE_BANDS_HZ.map(|centre| BandFiltering::of(centre, sample_rate));
        let mut mono = Vec::new();
        let mut banded = Vec::new();
        let windows = frames
            .chunks_exact(frames_a_window(sample_rate))
            .map(|window| {
                mono.clear();
                mono.extend(window.iter().map(|frame| 0.5 * (f64::from(frame.left) + f64::from(frame.right))));
                std::array::from_fn(|band| bands[band].level_of(&mono, &mut banded))
            })
            .collect();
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
