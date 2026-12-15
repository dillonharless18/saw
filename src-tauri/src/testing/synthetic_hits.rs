use saw_core::HitSound;
use saw_engine::{FakeVoice, InputInfo, Moment, PreparedBlock, hits};

pub(crate) const MIC_RATE: u32 = 16_000;
pub(crate) const MIC_BLOCK: usize = 160;
pub(crate) const MIC: &str = "Test Mic";
pub(crate) const THUMP_HZ: f32 = 60.0;
pub(crate) const A_HIT: f32 = 0.2;
pub(crate) const SUNG: f32 = 0.5;
pub(crate) const GAP_AFTER_EACH_HIT: f32 = 0.2;

pub(crate) fn mic_hearing(samples: &[f32], from: Moment) -> FakeVoice {
    let blocks = samples
        .chunks(MIC_BLOCK)
        .enumerate()
        .map(|(index, chunk)| PreparedBlock { interleaved: chunk.to_vec(), at: from.after_samples((index * MIC_BLOCK) as u64, MIC_RATE) })
        .collect();
    FakeVoice { info: InputInfo { device_name: MIC.to_string(), sample_rate: MIC_RATE, channels: 1 }, capacity: samples.len().max(1), blocks }
}

pub(crate) fn sine(hz: f32, seconds: f32) -> Vec<f32> {
    let count = (seconds * MIC_RATE as f32) as usize;
    (0..count).map(|n| SUNG * (std::f32::consts::TAU * hz * n as f32 / MIC_RATE as f32).sin()).collect()
}

pub(crate) fn silence(seconds: f32) -> Vec<f32> {
    vec![0.0; (seconds * MIC_RATE as f32) as usize]
}

pub(crate) fn noise(seconds: f32, seed: u32) -> Vec<f32> {
    let count = (seconds * MIC_RATE as f32) as usize;
    (0..count)
        .scan(seed, |state, _| {
            *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            Some((*state >> 8) as f32 / (1u32 << 23) as f32 - 1.0)
        })
        .collect()
}

pub(crate) fn dying_away(samples: Vec<f32>, loudness: f32, seconds: f32) -> Vec<f32> {
    samples.into_iter().enumerate().map(|(n, sample)| loudness * sample * (-(n as f32) / MIC_RATE as f32 / seconds).exp()).collect()
}

pub(crate) fn thump(loudness: f32) -> Vec<f32> {
    dying_away(sine(THUMP_HZ, A_HIT), loudness, 0.06)
}

pub(crate) fn burst(loudness: f32) -> Vec<f32> {
    dying_away(noise(A_HIT, 7), loudness, 0.04)
}

pub(crate) fn tick(loudness: f32) -> Vec<f32> {
    let noise = noise(A_HIT + 1.0 / MIC_RATE as f32, 11);
    dying_away(noise.windows(2).map(|pair| pair[1] - pair[0]).collect(), loudness, 0.015)
}

pub(crate) fn phrase_of(hits: &[Vec<f32>]) -> Vec<f32> {
    let mut phrase = silence(0.1);
    for hit in hits {
        phrase.extend(hit);
        phrase.extend(silence(GAP_AFTER_EACH_HIT));
    }
    phrase.extend(silence(0.3));
    phrase
}

pub(crate) fn boom_ts_psh() -> Vec<f32> {
    phrase_of(&[thump(0.5), tick(0.5), burst(0.5), tick(0.5), thump(0.5), burst(0.5)])
}

pub(crate) fn sounds_of(samples: &[f32]) -> Vec<HitSound> {
    hits(samples, MIC_RATE).into_iter().map(|hit| hit.sound).collect()
}

pub(crate) struct TemporaryFolder(pub(crate) std::path::PathBuf);

impl Drop for TemporaryFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
