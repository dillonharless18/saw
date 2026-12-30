use std::f32::consts::TAU;

pub const MIC_RATE: u32 = 48_000;
pub const TICK_SAMPLES: usize = 192;
const TICK_PEAK: f32 = 0.0025;
const SEED: u32 = 0x9e37_79b9;

fn seconds(count: f32) -> usize {
    (count * MIC_RATE as f32) as usize
}

fn decaying(length: usize, time_constant_seconds: f32) -> impl Iterator<Item = f32> {
    (0..length).map(move |n| (-(n as f32) / (time_constant_seconds * MIC_RATE as f32)).exp())
}

fn noise(length: usize, seed: u32) -> Vec<f32> {
    std::iter::successors(Some(seed), |&state| {
        let state = state ^ (state << 13);
        let state = state ^ (state >> 17);
        Some(state ^ (state << 5))
    })
    .skip(1)
    .take(length)
    .map(|state| state as f32 / u32::MAX as f32 * 2.0 - 1.0)
    .collect()
}

fn differenced(samples: &[f32]) -> Vec<f32> {
    std::iter::once(0.0).chain(samples.windows(2).map(|pair| (pair[1] - pair[0]) / 2.0)).collect()
}

fn low_passed(samples: &[f32], below_hz: f32) -> Vec<f32> {
    let kept = (-TAU * below_hz / MIC_RATE as f32).exp();
    samples
        .iter()
        .scan(0.0, |last, sample| {
            *last = kept * *last + (1.0 - kept) * sample;
            Some(*last)
        })
        .collect()
}

fn sine(hz: f32, length: usize) -> impl Iterator<Item = f32> {
    (0..length).map(move |n| (TAU * hz * n as f32 / MIC_RATE as f32).sin())
}

fn shaped(sound: impl Iterator<Item = f32>, peak: f32, time_constant_seconds: f32, length: usize) -> Vec<f32> {
    sound.zip(decaying(length, time_constant_seconds)).map(|(sample, level)| peak * sample * level).collect()
}

fn normalised(samples: &[f32]) -> Vec<f32> {
    let loudest = samples.iter().fold(0.0_f32, |most, s| most.max(s.abs())).max(f32::MIN_POSITIVE);
    samples.iter().map(|s| s / loudest).collect()
}

pub fn lip_kick() -> Vec<f32> {
    let length = seconds(0.1);
    let pop = sine(180.0, length).zip(sine(470.0, length)).map(|(low, high)| 0.5 * low + 0.5 * high);
    shaped(pop, 0.25, 0.006, length)
}

pub fn closed_hat() -> Vec<f32> {
    let length = seconds(0.12);
    let hiss = normalised(&differenced(&differenced(&noise(length, SEED))));
    shaped(hiss.into_iter(), 0.1, 0.025, length)
}

pub fn psh() -> Vec<f32> {
    let length = seconds(0.14);
    let hiss = normalised(&low_passed(&low_passed(&differenced(&noise(length, SEED + 1)), 2_000.0), 2_000.0));
    shaped(hiss.into_iter(), 0.2, 0.035, length)
}

pub fn tonal_k() -> Vec<f32> {
    let length = seconds(0.1);
    let ring = sine(3_000.0, length).zip(sine(6_100.0, length)).map(|(low, high)| 0.6 * low + 0.4 * high);
    shaped(ring, 0.15, 0.012, length)
}

pub fn snare_with_a_body() -> Vec<f32> {
    let length = seconds(0.19);
    let hiss = normalised(&differenced(&noise(length, SEED + 2)));
    let ring = sine(200.0, length).zip(sine(4_500.0, length)).zip(sine(7_000.0, length));
    let snare = hiss.into_iter().zip(ring).map(|(hiss, ((body, low), high))| 0.1 * hiss + 0.4 * body + 0.5 * low + 0.5 * high);
    shaped(snare, 0.08, 0.06, length)
}

pub fn empty_tick() -> Vec<f32> {
    (0..TICK_SAMPLES).map(|n| TICK_PEAK * (0.5 - 0.5 * (TAU * n as f32 / TICK_SAMPLES as f32).cos())).collect()
}
