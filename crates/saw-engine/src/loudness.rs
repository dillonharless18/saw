use std::f64::consts::PI;

use crate::Stereo;
use crate::biquad::{Biquad, through, warped};

const SHELF_HZ: f64 = 1_681.974_450_955_533;
const SHELF_GAIN_DB: f64 = 3.999_843_853_973_347;
const SHELF_Q: f64 = 0.707_175_236_955_419_6;
const SHELF_BAND_POWER: f64 = 0.499_666_774_154_541_6;
const HIGH_PASS_HZ: f64 = 38.135_470_876_024_44;
const HIGH_PASS_Q: f64 = 0.500_327_037_323_877_3;

const LOUDNESS_OFFSET: f64 = -0.691;
const ABSOLUTE_GATE_LUFS: f64 = -70.0;
const RELATIVE_GATE_LU: f64 = -10.0;
const STEP_SECONDS: f64 = 0.1;
const STEPS_A_MOMENTARY_BLOCK: usize = 4;
const STEPS_A_SHORT_TERM_WINDOW: usize = 30;

const OVERSAMPLED: usize = 4;
const TAPS_EACH_SIDE: i64 = 12;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Loudness {
    pub integrated_lufs: Option<f64>,
    pub loudest_short_term_lufs: Option<f64>,
    pub true_peak_dbtp: Option<f64>,
    pub sample_peak_dbfs: Option<f64>,
    pub rms_dbfs: Option<f64>,
}

impl Loudness {
    pub fn of(frames: &[Stereo], sample_rate: u32) -> Loudness {
        let channels = channels_of(frames);
        let steps = weighted_power_in_steps(&channels, sample_rate);
        let sample_peak = channels.iter().flatten().fold(0.0, |most: f64, x| most.max(x.abs()));
        let true_peak = channels.iter().map(|channel| true_peak_of(channel)).fold(0.0, f64::max);
        let samples = channels.iter().map(Vec::len).sum::<usize>();
        let mean_square = channels.iter().flatten().map(|x| x * x).sum::<f64>() / samples.max(1) as f64;
        Loudness {
            integrated_lufs: integrated(&windows(&steps, STEPS_A_MOMENTARY_BLOCK)),
            loudest_short_term_lufs: windows(&steps, STEPS_A_SHORT_TERM_WINDOW).into_iter().map(loudness_of).reduce(f64::max).filter(|l| l.is_finite()),
            true_peak_dbtp: decibels_of(true_peak),
            sample_peak_dbfs: decibels_of(sample_peak),
            rms_dbfs: power_decibels_of(mean_square),
        }
    }

    pub fn crest_db(&self) -> Option<f64> {
        Some(self.sample_peak_dbfs? - self.rms_dbfs?)
    }
}

fn decibels_of(amplitude: f64) -> Option<f64> {
    (amplitude > 0.0).then(|| 20.0 * amplitude.log10())
}

fn power_decibels_of(power: f64) -> Option<f64> {
    (power > 0.0).then(|| 10.0 * power.log10())
}

fn channels_of(frames: &[Stereo]) -> [Vec<f64>; 2] {
    [frames.iter().map(|frame| f64::from(frame.left)).collect(), frames.iter().map(|frame| f64::from(frame.right)).collect()]
}

pub(crate) fn k_weighting(sample_rate: u32) -> [Biquad; 2] {
    let k = warped(SHELF_HZ, sample_rate);
    let high = 10f64.powf(SHELF_GAIN_DB / 20.0);
    let band = high.powf(SHELF_BAND_POWER);
    let a0 = 1.0 + k / SHELF_Q + k * k;
    let shelf = Biquad {
        b: [(high + band * k / SHELF_Q + k * k) / a0, 2.0 * (k * k - high) / a0, (high - band * k / SHELF_Q + k * k) / a0],
        a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / SHELF_Q + k * k) / a0],
    };
    let k = warped(HIGH_PASS_HZ, sample_rate);
    let a0 = 1.0 + k / HIGH_PASS_Q + k * k;
    let high_pass = Biquad { b: [1.0, -2.0, 1.0], a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / HIGH_PASS_Q + k * k) / a0] };
    [shelf, high_pass]
}

fn frames_a_step(sample_rate: u32) -> usize {
    (f64::from(sample_rate) * STEP_SECONDS).round() as usize
}

fn weighted_power_in_steps(channels: &[Vec<f64>; 2], sample_rate: u32) -> Vec<f64> {
    let step = frames_a_step(sample_rate);
    let filters = k_weighting(sample_rate);
    let weighted: Vec<Vec<f64>> = channels.iter().map(|channel| through(&filters, channel)).collect();
    let whole_steps = channels[0].len() / step;
    (0..whole_steps).map(|at| weighted.iter().map(|channel| channel[at * step..(at + 1) * step].iter().map(|x| x * x).sum::<f64>()).sum::<f64>() / step as f64).collect()
}

fn windows(steps: &[f64], long: usize) -> Vec<f64> {
    steps.windows(long).map(|window| window.iter().sum::<f64>() / long as f64).collect()
}

fn loudness_of(power: f64) -> f64 {
    LOUDNESS_OFFSET + 10.0 * power.log10()
}

fn mean(powers: &[f64]) -> Option<f64> {
    (!powers.is_empty()).then(|| powers.iter().sum::<f64>() / powers.len() as f64)
}

fn above(blocks: &[f64], gate: f64) -> Vec<f64> {
    blocks.iter().copied().filter(|&power| loudness_of(power) > gate).collect()
}

fn integrated(blocks: &[f64]) -> Option<f64> {
    let heard = above(blocks, ABSOLUTE_GATE_LUFS);
    let relative_gate = loudness_of(mean(&heard)?) + RELATIVE_GATE_LU;
    mean(&above(&heard, relative_gate)).map(loudness_of)
}

fn windowed_sinc(at: f64) -> f64 {
    let edge = TAPS_EACH_SIDE as f64;
    if at.abs() >= edge {
        return 0.0;
    }
    let sinc = if at == 0.0 { 1.0 } else { (PI * at).sin() / (PI * at) };
    let hann = 0.5 * (1.0 + (PI * at / edge).cos());
    sinc * hann
}

fn true_peak_of(channel: &[f64]) -> f64 {
    let taps: Vec<Vec<f64>> = (0..OVERSAMPLED).map(|phase| (-TAPS_EACH_SIDE + 1..=TAPS_EACH_SIDE).map(|j| windowed_sinc(j as f64 - phase as f64 / OVERSAMPLED as f64)).collect()).collect();
    let sample = |n: i64| usize::try_from(n).ok().and_then(|n| channel.get(n)).copied().unwrap_or(0.0);
    (0..channel.len() as i64)
        .flat_map(|n| taps.iter().map(move |phase| phase.iter().zip(-TAPS_EACH_SIDE + 1..).map(|(tap, j)| tap * sample(n + j)).sum::<f64>().abs()))
        .fold(0.0, f64::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;
    const WITHIN: f64 = 0.1;

    fn tone(hz: f64, dbfs: f64, seconds: f64) -> Vec<Stereo> {
        let amplitude = 10f64.powf(dbfs / 20.0);
        let frames = (seconds * f64::from(RATE)) as usize;
        (0..frames).map(|n| Stereo::centred((amplitude * (2.0 * PI * hz * n as f64 / f64::from(RATE)).sin()) as f32)).collect()
    }

    fn one_after_another(passages: &[(f64, f64)]) -> Vec<Stereo> {
        passages.iter().flat_map(|&(dbfs, seconds)| tone(1_000.0, dbfs, seconds)).collect()
    }

    fn close(measured: Option<f64>, expected: f64, within: f64) {
        let measured = measured.expect("a measure");
        assert!((measured - expected).abs() <= within, "measured {measured}, expected {expected} within {within}");
    }

    #[test]
    fn the_k_weighting_at_48_khz_is_the_one_bs_1770_tabulates() {
        let [shelf, high_pass] = k_weighting(RATE);
        let tabulated_shelf = [1.535_124_859_586_97, -2.691_696_189_406_38, 1.198_392_810_852_85, -1.690_659_293_182_41, 0.732_480_774_215_85];
        let tabulated_high_pass = [1.0, -2.0, 1.0, -1.990_047_454_833_98, 0.990_072_250_366_21];
        let ours = |filter: Biquad| [filter.b[0], filter.b[1], filter.b[2], filter.a[0], filter.a[1]];
        for (ours, tabulated) in ours(shelf).iter().chain(&ours(high_pass)).zip(tabulated_shelf.iter().chain(&tabulated_high_pass)) {
            assert!((ours - tabulated).abs() < 1e-8, "{ours} against {tabulated}");
        }
    }

    #[test]
    fn a_1_khz_stereo_tone_reads_its_level_in_lufs() {
        close(Loudness::of(&tone(1_000.0, -23.0, 20.0), RATE).integrated_lufs, -23.0, WITHIN);
        close(Loudness::of(&tone(1_000.0, -33.0, 20.0), RATE).integrated_lufs, -33.0, WITHIN);
    }

    #[test]
    fn quiet_passages_more_than_10_lu_down_are_gated_out_of_the_integrated_loudness() {
        let quiet_either_side = one_after_another(&[(-36.0, 10.0), (-23.0, 60.0), (-36.0, 10.0)]);
        close(Loudness::of(&quiet_either_side, RATE).integrated_lufs, -23.0, WITHIN);
        let below_the_absolute_gate_too = one_after_another(&[(-72.0, 10.0), (-36.0, 10.0), (-23.0, 60.0), (-36.0, 10.0), (-72.0, 10.0)]);
        close(Loudness::of(&below_the_absolute_gate_too, RATE).integrated_lufs, -23.0, WITHIN);
    }

    #[test]
    fn the_loudest_short_term_loudness_is_the_loudest_3_seconds() {
        let measured = Loudness::of(&one_after_another(&[(-30.0, 5.0), (-20.0, 4.0), (-30.0, 5.0)]), RATE);
        close(measured.loudest_short_term_lufs, -20.0, WITHIN);
        assert!(measured.integrated_lufs.unwrap() < -20.5);
    }

    #[test]
    fn the_true_peak_finds_the_crest_between_the_samples() {
        let amplitude = 0.5;
        let between_the_samples: Vec<Stereo> =
            (0..RATE as usize).map(|n| Stereo::centred((amplitude * (PI / 2.0 * n as f64 + PI / 4.0).sin()) as f32)).collect();
        let measured = Loudness::of(&between_the_samples, RATE);
        close(measured.sample_peak_dbfs, 20.0 * (amplitude * 0.5f64.sqrt()).log10(), 0.01);
        close(measured.true_peak_dbtp, 20.0 * amplitude.log10(), 0.2);
    }

    #[test]
    fn a_sine_has_a_crest_factor_of_3_db() {
        close(Loudness::of(&tone(997.0, -10.0, 2.0), RATE).crest_db(), 3.01, 0.05);
    }

    #[test]
    fn silence_has_no_loudness_and_no_peak() {
        let measured = Loudness::of(&vec![Stereo::SILENCE; RATE as usize * 4], RATE);
        assert_eq!(measured, Loudness { integrated_lufs: None, loudest_short_term_lufs: None, true_peak_dbtp: None, sample_peak_dbfs: None, rms_dbfs: None });
        assert_eq!(measured.crest_db(), None);
    }
}
