use std::f64::consts::PI;

use saw_engine::{Loudness, Stereo};

const RATE: u32 = 48_000;
const FS: f64 = RATE as f64;
const OVERSAMPLED: usize = 4;
const LOUDNESS_WITHIN_LU: f64 = 0.1;
const TRUE_PEAK_OVER_AT_MOST_DB: f64 = 0.2;
const TRUE_PEAK_UNDER_AT_MOST_DB: f64 = 0.4;
const FADE_SECONDS: f64 = 0.01;
const SINE_SECONDS: f64 = 1.0;
const EITHER_SIDE_OF_THE_PEAK_SECONDS: f64 = 0.25;
const SAMPLES_A_QUARTER_RATE_PERIOD: usize = 4;
const CUTOFF_OF_FS: f64 = 0.45;
const LOW_PASS_TAPS_EACH_SIDE: usize = 96;

fn amplitude_of(dbfs: f64) -> f64 {
    10f64.powf(dbfs / 20.0)
}

fn seconds_long(seconds: f64) -> usize {
    (seconds * FS).round() as usize
}

fn sine(hz: f64, amplitude: f64, phase_degrees: f64, frames: usize, rate: f64) -> Vec<f64> {
    (0..frames).map(|n| amplitude * (2.0 * PI * hz * n as f64 / rate + phase_degrees.to_radians()).sin()).collect()
}

fn khz_tone(dbfs: f64, seconds: f64) -> Vec<f64> {
    sine(1_000.0, amplitude_of(dbfs), 0.0, seconds_long(seconds), FS)
}

fn silence(seconds: f64) -> Vec<f64> {
    vec![0.0; seconds_long(seconds)]
}

fn one_after_another(passages: &[(f64, f64)]) -> Vec<f64> {
    passages.iter().flat_map(|&(dbfs, seconds)| khz_tone(dbfs, seconds)).collect()
}

fn faded_in_and_out(signal: Vec<f64>, rate: f64) -> Vec<f64> {
    let fade = (FADE_SECONDS * rate).round();
    let last = signal.len() - 1;
    signal.into_iter().enumerate().map(|(n, x)| x * (n as f64 / fade).min((last - n) as f64 / fade).min(1.0)).collect()
}

fn in_phase_on_both_channels(signal: &[f64]) -> Vec<Stereo> {
    signal.iter().map(|&x| Stereo::centred(x as f32)).collect()
}

fn measured(signal: &[f64]) -> Loudness {
    Loudness::of(&in_phase_on_both_channels(signal), RATE)
}

fn blackman(at: f64, edge: f64) -> f64 {
    let x = PI * (at + edge) / (2.0 * edge);
    0.42 - 0.5 * (2.0 * x).cos() + 0.08 * (4.0 * x).cos()
}

fn low_pass_taps(cutoff_of_rate: f64, each_side: usize) -> Vec<f64> {
    let edge = each_side as f64;
    let raw: Vec<f64> = (-(each_side as i64)..=each_side as i64)
        .map(|n| n as f64)
        .map(|n| if n == 0.0 { 2.0 * cutoff_of_rate } else { (2.0 * PI * cutoff_of_rate * n).sin() / (PI * n) } * blackman(n, edge))
        .collect();
    let dc: f64 = raw.iter().sum();
    raw.into_iter().map(|tap| tap / dc).collect()
}

fn low_passed(signal: &[f64], taps: &[f64]) -> Vec<f64> {
    let each_side = taps.len() / 2;
    (0..signal.len())
        .map(|n| taps.iter().enumerate().filter_map(|(k, tap)| (n + k).checked_sub(each_side).and_then(|at| signal.get(at)).map(|x| tap * x)).sum())
        .collect()
}

fn decimated_from(signal: &[f64], offset: usize) -> Vec<f64> {
    signal.iter().skip(offset).step_by(OVERSAMPLED).copied().collect()
}

fn a_full_scale_peak_taken_at(offset: usize) -> Vec<f64> {
    let rate = FS * OVERSAMPLED as f64;
    let sixth_rate_either_side = || sine(FS / 6.0, 1.0, 0.0, (EITHER_SIDE_OF_THE_PEAK_SECONDS * rate).round() as usize, rate);
    let one_quarter_rate_period = sine(FS / 4.0, 1.0, 0.0, SAMPLES_A_QUARTER_RATE_PERIOD * OVERSAMPLED, rate);
    let oversampled = faded_in_and_out(sixth_rate_either_side().into_iter().chain(one_quarter_rate_period).chain(sixth_rate_either_side()).collect(), rate);
    decimated_from(&low_passed(&oversampled, &low_pass_taps(CUTOFF_OF_FS / OVERSAMPLED as f64, LOW_PASS_TAPS_EACH_SIDE)), offset)
}

fn a_faded_sine(hz: f64, amplitude: f64, phase_degrees: f64) -> Vec<f64> {
    faded_in_and_out(sine(hz, amplitude, phase_degrees, seconds_long(SINE_SECONDS), FS), FS)
}

fn loudness_close(measured: Option<f64>, expected: f64) {
    loudness_close_for(measured, expected, "");
}

fn loudness_close_for(measured: Option<f64>, expected: f64, signal: &str) {
    let measured = measured.expect("a reading");
    assert!((measured - expected).abs() <= LOUDNESS_WITHIN_LU, "{signal}measured {measured} LUFS, expected {expected} ±{LOUDNESS_WITHIN_LU}");
}

fn true_peak_close(measured: Option<f64>, expected: f64) {
    let measured = measured.expect("a reading");
    assert!(
        (expected - TRUE_PEAK_UNDER_AT_MOST_DB..=expected + TRUE_PEAK_OVER_AT_MOST_DB).contains(&measured),
        "measured {measured} dBTP, expected {expected} +{TRUE_PEAK_OVER_AT_MOST_DB}/−{TRUE_PEAK_UNDER_AT_MOST_DB}"
    );
}

#[test]
fn tech_3341_case_1_a_tone_at_minus_23_dbfs_reads_minus_23_lufs() {
    let reading = measured(&khz_tone(-23.0, 20.0));
    loudness_close(reading.integrated_lufs, -23.0);
    loudness_close(reading.loudest_short_term_lufs, -23.0);
}

#[test]
fn tech_3341_case_2_a_tone_at_minus_33_dbfs_reads_minus_33_lufs() {
    let reading = measured(&khz_tone(-33.0, 20.0));
    loudness_close(reading.integrated_lufs, -33.0);
    loudness_close(reading.loudest_short_term_lufs, -33.0);
}

#[test]
fn tech_3341_case_3_quiet_passages_either_side_are_gated_out() {
    loudness_close(measured(&one_after_another(&[(-36.0, 10.0), (-23.0, 60.0), (-36.0, 10.0)])).integrated_lufs, -23.0);
}

#[test]
fn tech_3341_case_4_passages_under_the_absolute_gate_are_gated_out_too() {
    let passages = [(-72.0, 10.0), (-36.0, 10.0), (-23.0, 60.0), (-36.0, 10.0), (-72.0, 10.0)];
    loudness_close(measured(&one_after_another(&passages)).integrated_lufs, -23.0);
}

#[test]
fn tech_3341_case_5_passages_6_lu_down_stay_in_and_average_by_energy() {
    loudness_close(measured(&one_after_another(&[(-26.0, 20.0), (-20.0, 20.1), (-26.0, 20.0)])).integrated_lufs, -23.0);
}

#[test]
fn tech_3341_case_9_alternating_levels_read_minus_23_as_the_loudest_short_term() {
    let one_period = [(-20.0, 1.34), (-30.0, 1.66)];
    let five_periods: Vec<(f64, f64)> = one_period.iter().copied().cycle().take(2 * 5).collect();
    loudness_close(measured(&one_after_another(&five_periods)).loudest_short_term_lufs, -23.0);
}

#[test]
fn tech_3341_case_10_a_3_second_tone_reads_minus_23_wherever_it_starts() {
    for i in 0..20 {
        let delayed: Vec<f64> = [silence(i as f64 * 0.15), khz_tone(-23.0, 3.0), silence(1.0)].concat();
        loudness_close_for(measured(&delayed).loudest_short_term_lufs, -23.0, &format!("after {} s of silence: ", i as f64 * 0.15));
    }
}

#[test]
fn tech_3341_case_15_a_quarter_rate_sine_at_phase_0_reads_minus_6_dbtp() {
    true_peak_close(measured(&a_faded_sine(FS / 4.0, 0.5, 0.0)).true_peak_dbtp, -6.0);
}

#[test]
fn tech_3341_case_16_a_quarter_rate_sine_at_45_degrees_reads_minus_6_dbtp() {
    let reading = measured(&a_faded_sine(FS / 4.0, 0.5, 45.0));
    true_peak_close(reading.true_peak_dbtp, -6.0);
    let samples_at_45_degrees_dbfs = 20.0 * (0.5 * 45f64.to_radians().sin()).log10();
    assert!((reading.sample_peak_dbfs.expect("a reading") - samples_at_45_degrees_dbfs).abs() < 0.01, "the samples sit at {samples_at_45_degrees_dbfs} dBFS");
}

#[test]
fn tech_3341_case_17_a_sixth_rate_sine_at_60_degrees_reads_minus_6_dbtp() {
    true_peak_close(measured(&a_faded_sine(FS / 6.0, 0.5, 60.0)).true_peak_dbtp, -6.0);
}

#[test]
fn tech_3341_case_18_an_eighth_rate_sine_at_67_5_degrees_reads_minus_6_dbtp() {
    true_peak_close(measured(&a_faded_sine(FS / 8.0, 0.5, 67.5)).true_peak_dbtp, -6.0);
}

#[test]
fn tech_3341_case_19_samples_under_full_scale_read_3_dbtp() {
    let signal = a_faded_sine(FS / 4.0, 1.41, 45.0);
    assert!(signal.iter().all(|x| x.abs() < 1.0), "every sample under full scale");
    true_peak_close(measured(&signal).true_peak_dbtp, 3.0);
}

#[test]
fn tech_3341_case_20_a_full_scale_peak_taken_at_offset_0_reads_0_dbtp() {
    true_peak_close(measured(&a_full_scale_peak_taken_at(0)).true_peak_dbtp, 0.0);
}

#[test]
fn tech_3341_case_21_a_full_scale_peak_taken_at_offset_1_reads_0_dbtp() {
    true_peak_close(measured(&a_full_scale_peak_taken_at(1)).true_peak_dbtp, 0.0);
}

#[test]
fn tech_3341_case_22_a_full_scale_peak_taken_at_offset_2_reads_0_dbtp() {
    true_peak_close(measured(&a_full_scale_peak_taken_at(2)).true_peak_dbtp, 0.0);
}

#[test]
fn tech_3341_case_23_a_full_scale_peak_taken_at_offset_3_reads_0_dbtp() {
    true_peak_close(measured(&a_full_scale_peak_taken_at(3)).true_peak_dbtp, 0.0);
}
