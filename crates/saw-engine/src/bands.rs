use std::f64::consts::SQRT_2;

use crate::Stereo;
use crate::biquad::{Biquad, Filtering, power_of};
use crate::sides::Sides;

pub const OCTAVE_BANDS_HZ: [f64; 10] = [31.5, 63.0, 125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0];
pub const WINDOW_SECONDS: f64 = 0.4;

#[derive(Debug, Clone, PartialEq)]
pub struct BandLevels {
    pub windows: Vec<[Option<f64>; OCTAVE_BANDS_HZ.len()]>,
    pub sides: Vec<[Sides; OCTAVE_BANDS_HZ.len()]>,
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
    cascade: [Filtering<2>; 4],
    gain_at_centre: f64,
}

impl BandFiltering {
    fn of(centre_hz: f64, sample_rate: u32) -> BandFiltering {
        let filters = band_filters(centre_hz, sample_rate);
        let gain_at_centre = filters.iter().map(|filter| filter.gain_at(centre_hz, sample_rate)).product();
        BandFiltering { cascade: filters.map(Filtering::from_rest), gain_at_centre }
    }

    fn measured(&mut self, window: &[[f64; 2]], banded: &mut Vec<[f64; 2]>) -> (Option<f64>, Sides) {
        banded.clear();
        banded.extend_from_slice(window);
        for filtering in &mut self.cascade {
            filtering.through(banded);
        }
        let at_centre = |power: f64| power / (self.gain_at_centre * self.gain_at_centre);
        let mono = at_centre(power_of(banded.iter().map(|[left, right]| 0.5 * (left + right))));
        let sides = Sides { left: at_centre(power_of(banded.iter().map(|[left, _]| *left))), right: at_centre(power_of(banded.iter().map(|[_, right]| *right))) };
        ((mono > 0.0).then(|| 10.0 * mono.log10()), sides)
    }
}

pub fn frames_a_window(sample_rate: u32) -> usize {
    (f64::from(sample_rate) * WINDOW_SECONDS).round() as usize
}

impl BandLevels {
    pub fn sides_over<'a>(&'a self, band: usize, windows: &'a [usize]) -> impl Iterator<Item = Sides> + 'a {
        windows.iter().map(move |&at| self.sides[at][band])
    }

    pub fn of(frames: &[Stereo], sample_rate: u32) -> BandLevels {
        let mut bands = OCTAVE_BANDS_HZ.map(|centre| BandFiltering::of(centre, sample_rate));
        let mut stereo_window = Vec::new();
        let mut banded = Vec::new();
        let (windows, sides) = frames
            .chunks_exact(frames_a_window(sample_rate))
            .map(|window| {
                stereo_window.clear();
                stereo_window.extend(window.iter().map(|frame| [f64::from(frame.left), f64::from(frame.right)]));
                let measured: [(Option<f64>, Sides); OCTAVE_BANDS_HZ.len()] = std::array::from_fn(|band| bands[band].measured(&stereo_window, &mut banded));
                (measured.map(|(mono, _)| mono), measured.map(|(_, sides)| sides))
            })
            .unzip();
        BandLevels { windows, sides }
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

    fn levels_folded_to_mono_before_filtering(frames: &[Stereo]) -> Vec<[Option<f64>; OCTAVE_BANDS_HZ.len()]> {
        let mono: Vec<f64> = frames.iter().map(|frame| 0.5 * (f64::from(frame.left) + f64::from(frame.right))).collect();
        let by_band: Vec<Vec<Option<f64>>> = OCTAVE_BANDS_HZ
            .iter()
            .map(|&centre| {
                let filters = band_filters(centre, RATE);
                let gain: f64 = filters.iter().map(|filter| filter.gain_at(centre, RATE)).product();
                crate::biquad::power_in_spans(&crate::biquad::filtered_through(&filters, &mono), frames_a_window(RATE))
                    .map(|power| (power > 0.0).then(|| 10.0 * (power / (gain * gain)).log10()))
                    .collect()
            })
            .collect();
        (0..mono.len() / frames_a_window(RATE)).map(|at| std::array::from_fn(|band| by_band[band][at])).collect()
    }

    #[test]
    fn mono_from_the_average_of_the_filtered_sides_reads_as_the_signal_folded_to_mono_first_within_a_hundredth_of_a_db() {
        let lead_in = vec![Stereo::SILENCE; frames_a_window(RATE) * 3 / 2];
        let tones: Vec<Stereo> = (0..(2.3 * f64::from(RATE)) as usize)
            .map(|n| {
                let at = |hz: f64| (2.0 * PI * hz * n as f64 / f64::from(RATE)).sin() as f32;
                Stereo { left: 0.5 * at(60.0) + 0.1 * at(2_000.0), right: 0.2 * at(70.0) + 0.3 * at(500.0) }
            })
            .collect();
        let frames: Vec<Stereo> = lead_in.into_iter().chain(tones).collect();
        let folded_first = levels_folded_to_mono_before_filtering(&frames);
        let by_side = BandLevels::of(&frames, RATE).windows;
        assert_eq!(by_side.len(), folded_first.len());
        for (at, (by_side, folded_first)) in by_side.iter().zip(&folded_first).enumerate() {
            for band in 0..OCTAVE_BANDS_HZ.len() {
                match (by_side[band], folded_first[band]) {
                    (Some(by_side), Some(folded_first)) => assert!((by_side - folded_first).abs() < 0.01, "window {at} band {band}: {by_side} against {folded_first}"),
                    (by_side, folded_first) => assert_eq!(by_side.is_some(), folded_first.is_some(), "window {at} band {band}"),
                }
            }
        }
    }

    #[test]
    fn each_side_is_measured_on_its_own() {
        let left_only: Vec<Stereo> = sine(1_000.0, 2.0).into_iter().map(|frame| Stereo { left: frame.left, right: 0.0 }).collect();
        let levels = BandLevels::of(&left_only, RATE);
        let Sides { left, right } = levels.sides[1][5];
        assert!((10.0 * left.log10() - 10.0 * (0.5f64 * 0.5 / 2.0).log10()).abs() < 0.1, "{left}");
        assert!(right == 0.0, "{right}");
    }

    #[test]
    fn the_windows_are_400_ms_each_and_a_part_window_at_the_end_is_left_out() {
        assert_eq!(BandLevels::of(&sine(100.0, 1.0), RATE).windows.len(), 2);
    }
}
