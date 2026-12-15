use std::ops::Range;

pub use saw_core::HitSound;

const HOP_SECONDS: f32 = 0.002;
const WINDOW_SECONDS: f32 = 0.024;
const ONSET_WINDOW_SECONDS: f32 = 0.005;
const RECENT_FROM_SECONDS: f32 = 0.026;
const RECENT_UNTIL_SECONDS: f32 = 0.006;
const SHORTEST_GAP_SECONDS: f32 = 0.03;
const QUIETEST_DBFS: f32 = -60.0;
const QUIET_DB_BELOW_LOUDEST: f32 = 40.0;
const QUIET_DB_ABOVE_THE_FLOOR: f32 = 10.0;
const FLOOR_PERCENTILE: usize = 10;
const ONSET_BAND_ABOVE_HZ: f32 = 1_000.0;
const RISE_DB: f32 = 5.0;
const END_DB_BELOW_PEAK: f32 = 30.0;
const DECAY_DB: f32 = 20.0;
const LISTENED_SECONDS: f32 = 0.04;
const FADE_IN_SECONDS: f32 = 0.001;
const LOWEST_HZ: f32 = 20.0;
const HIGHEST_HZ: f32 = 16_000.0;
const LOW_BELOW_HZ: f32 = 250.0;
const HIGH_ABOVE_HZ: f32 = 5_000.0;
const SILENT_POWER: f32 = 1e-20;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub start: usize,
    pub length: usize,
    pub loudness: f32,
    pub sound: HitSound,
}

pub fn hits(samples: &[f32], sample_rate: u32) -> Vec<Hit> {
    let envelope = Envelope::of(samples, sample_rate);
    let quiet = envelope.quiet_level();
    let onsets = envelope.onsets(quiet);
    onsets
        .iter()
        .enumerate()
        .map(|(n, &onset)| envelope.frames_of_hit(onset, onsets.get(n + 1).copied(), quiet))
        .map(|frames| envelope.hit(samples, frames))
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
struct Envelope {
    rate: u32,
    hop: usize,
    levels: Vec<f32>,
    onset_bands: [Vec<f32>; 2],
}

impl Envelope {
    fn of(samples: &[f32], rate: u32) -> Self {
        let hop = samples_in(HOP_SECONDS, rate).max(1);
        let energy = running_energy(samples);
        let high_energy = running_energy(&high_passed(samples, ONSET_BAND_ABOVE_HZ, rate));
        let window = samples_in(WINDOW_SECONDS, rate).max(hop);
        let onset_window = samples_in(ONSET_WINDOW_SECONDS, rate).max(hop);
        Self {
            rate,
            hop,
            levels: levels(&energy, hop, window),
            onset_bands: [levels(&energy, hop, onset_window), levels(&high_energy, hop, onset_window)],
        }
    }

    fn frames_in(&self, seconds: f32) -> usize {
        (samples_in(seconds, self.rate) as f32 / self.hop as f32).round() as usize
    }

    fn quiet_level(&self) -> f32 {
        let loudest = self.levels.iter().copied().fold(f32::MIN, f32::max);
        let floor = percentile(&self.levels, FLOOR_PERCENTILE);
        (loudest - QUIET_DB_BELOW_LOUDEST).max(floor + QUIET_DB_ABOVE_THE_FLOOR).max(QUIETEST_DBFS)
    }

    fn rises_in(&self, band: &[f32], frame: usize, quiet: f32) -> bool {
        let recent = frame.saturating_sub(self.frames_in(RECENT_FROM_SECONDS))
            ..frame.saturating_sub(self.frames_in(RECENT_UNTIL_SECONDS));
        let loudest_recently = band[recent].iter().copied().fold(decibels(0.0), f32::max);
        band[frame] >= quiet && band[frame] - loudest_recently >= RISE_DB
    }

    fn onsets(&self, quiet: f32) -> Vec<usize> {
        let rising: Vec<bool> =
            (0..self.levels.len()).map(|n| self.onset_bands.iter().any(|band| self.rises_in(band, n, quiet))).collect();
        let shortest_gap = self.frames_in(SHORTEST_GAP_SECONDS);
        (0..rising.len()).filter(|&n| rising[n] && (n == 0 || !rising[n - 1])).fold(Vec::new(), |mut onsets, n| {
            if onsets.last().is_none_or(|&last| n >= last + shortest_gap) {
                onsets.push(n);
            }
            onsets
        })
    }

    fn frames_of_hit(&self, onset: usize, next: Option<usize>, quiet: f32) -> Range<usize> {
        let until = next.unwrap_or(self.levels.len());
        let peak = self.loudest_frame(onset..until);
        let floor = (self.levels[peak] - END_DB_BELOW_PEAK).max(quiet);
        let end = (peak..until).find(|&n| self.levels[n] < floor).unwrap_or(until);
        onset..end
    }

    fn loudest_frame(&self, frames: Range<usize>) -> usize {
        frames.max_by(|&a, &b| self.levels[a].total_cmp(&self.levels[b])).unwrap_or(0)
    }

    fn sample_at(&self, frame: usize) -> usize {
        frame * self.hop
    }

    fn hit(&self, samples: &[f32], frames: Range<usize>) -> Hit {
        let start = self.sample_at(frames.start).min(samples.len());
        let end = self.sample_at(frames.end).clamp(start, samples.len());
        let peak = self.loudest_frame(frames.clone());
        let decay = self.decay(frames.clone(), peak);
        let spectrum = Spectrum::of(&samples[start.saturating_sub(self.hop)..end], self.rate);
        Hit {
            start,
            length: end - start,
            loudness: amplitude(self.levels[peak]),
            sound: HitSound {
                brightness: spectrum.centroid(),
                low_share: spectrum.share(LOWEST_HZ..LOW_BELOW_HZ),
                high_share: spectrum.share(HIGH_ABOVE_HZ..HIGHEST_HZ),
                noisiness: spectrum.flatness(),
                decay,
            },
        }
    }

    fn decay(&self, frames: Range<usize>, peak: usize) -> f32 {
        let floor = self.levels[peak] - DECAY_DB;
        let decayed = (peak..frames.end).find(|&n| self.levels[n] <= floor).unwrap_or(frames.end);
        (decayed - frames.start) as f32 * self.hop as f32 / self.rate as f32
    }
}

fn samples_in(seconds: f32, rate: u32) -> usize {
    (seconds * rate as f32).round() as usize
}

fn running_energy(samples: &[f32]) -> Vec<f64> {
    std::iter::once(0.0)
        .chain(samples.iter().scan(0.0, |sum, &s| {
            *sum += f64::from(s) * f64::from(s);
            Some(*sum)
        }))
        .collect()
}

fn levels(energy: &[f64], hop: usize, window: usize) -> Vec<f32> {
    let length = energy.len() - 1;
    (0..length.div_ceil(hop))
        .map(|n| ((n + 1) * hop).min(length))
        .map(|end| decibels(rms_between(energy, end.saturating_sub(window)..end, window)))
        .collect()
}

fn percentile(levels: &[f32], percent: usize) -> f32 {
    let mut sorted = levels.to_vec();
    sorted.sort_by(f32::total_cmp);
    sorted.get(sorted.len() * percent / 100).copied().unwrap_or(decibels(0.0))
}

fn low_passed(samples: &[f32], below_hz: f32, rate: u32) -> Vec<f32> {
    let kept = (-std::f32::consts::TAU * below_hz / rate as f32).exp();
    samples
        .iter()
        .scan(0.0, |low, &s| {
            *low = kept * *low + (1.0 - kept) * s;
            Some(*low)
        })
        .collect()
}

fn high_passed(samples: &[f32], above_hz: f32, rate: u32) -> Vec<f32> {
    samples.iter().zip(low_passed(samples, above_hz, rate)).map(|(s, low)| s - low).collect()
}

fn rms_between(energy: &[f64], samples: Range<usize>, window: usize) -> f32 {
    ((energy[samples.end] - energy[samples.start]).max(0.0) / window as f64).sqrt() as f32
}

fn decibels(level: f32) -> f32 {
    20.0 * level.max(1e-9).log10()
}

fn amplitude(decibels: f32) -> f32 {
    10f32.powf(decibels / 20.0)
}

#[derive(Debug, Clone, PartialEq)]
struct Spectrum {
    hz_per_bin: f32,
    power: Vec<f32>,
}

impl Spectrum {
    fn of(hit: &[f32], rate: u32) -> Self {
        let size = samples_in(LISTENED_SECONDS, rate).next_power_of_two();
        let listened = &hit[..hit.len().min(size)];
        let mut re: Vec<f32> = tapered(listened, samples_in(FADE_IN_SECONDS, rate));
        re.resize(size, 0.0);
        let mut im = vec![0.0; size];
        fft(&mut re, &mut im);
        let power = re.iter().zip(&im).take(size / 2 + 1).map(|(re, im)| re * re + im * im).collect();
        Self { hz_per_bin: rate as f32 / size as f32, power }
    }

    fn bins(&self, hz: Range<f32>) -> Range<usize> {
        let first = (hz.start / self.hz_per_bin).ceil() as usize;
        let last = ((hz.end / self.hz_per_bin).ceil() as usize).min(self.power.len());
        first.min(last)..last
    }

    fn heard(&self) -> Range<usize> {
        self.bins(LOWEST_HZ..HIGHEST_HZ)
    }

    fn total(&self, bins: Range<usize>) -> f32 {
        self.power[bins].iter().sum()
    }

    fn share(&self, hz: Range<f32>) -> f32 {
        let total = self.total(self.heard());
        if total <= SILENT_POWER {
            return 0.0;
        }
        self.total(self.bins(hz)) / total
    }

    fn centroid(&self) -> f32 {
        let heard = self.heard();
        let total = self.total(heard.clone());
        if total <= SILENT_POWER {
            return 0.0;
        }
        heard.map(|bin| bin as f32 * self.hz_per_bin * self.power[bin]).sum::<f32>() / total
    }

    fn flatness(&self) -> f32 {
        let heard = &self.power[self.heard()];
        if heard.is_empty() || self.total(self.heard()) <= SILENT_POWER {
            return 0.0;
        }
        let count = heard.len() as f32;
        let log_mean = heard.iter().map(|p| (p + SILENT_POWER).ln()).sum::<f32>() / count;
        let mean = heard.iter().sum::<f32>() / count;
        (log_mean.exp() / mean).clamp(0.0, 1.0)
    }
}

fn tapered(samples: &[f32], fade_in: usize) -> Vec<f32> {
    let fade_out = samples.len() / 4;
    let fade_out_from = samples.len() - fade_out;
    samples
        .iter()
        .enumerate()
        .map(|(n, s)| {
            let rising = if n < fade_in { n as f32 / fade_in as f32 } else { 1.0 };
            let falling = if n < fade_out_from {
                1.0
            } else {
                0.5 * (1.0 + (std::f32::consts::PI * (n - fade_out_from) as f32 / fade_out as f32).cos())
            };
            s * rising * falling
        })
        .collect()
}

fn fft(re: &mut [f32], im: &mut [f32]) {
    let size = re.len();
    let bits = size.trailing_zeros();
    for n in 0..size {
        let reversed = n.reverse_bits() >> (usize::BITS - bits);
        if n < reversed {
            re.swap(n, reversed);
            im.swap(n, reversed);
        }
    }
    let mut span = 2;
    while span <= size {
        let step = -std::f32::consts::TAU / span as f32;
        for start in (0..size).step_by(span) {
            for k in 0..span / 2 {
                let (sin, cos) = (step * k as f32).sin_cos();
                let (a, b) = (start + k, start + k + span / 2);
                let (b_re, b_im) = (re[b] * cos - im[b] * sin, re[b] * sin + im[b] * cos);
                re[b] = re[a] - b_re;
                im[b] = im[a] - b_im;
                re[a] += b_re;
                im[a] += b_im;
            }
        }
        span *= 2;
    }
}

#[cfg(test)]
mod tests {
    use saw_core::{Pad, sounds_heard};

    use super::*;

    const RATES: [u32; 3] = [16_000, 44_100, 48_000];
    const ONSET_WITHIN_SECONDS: f32 = 0.01;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Kind {
        Thump,
        Burst,
        ShortHiss,
        LongHiss,
        Click,
        Slap,
    }

    const KINDS: [Kind; 6] = [Kind::Thump, Kind::Burst, Kind::ShortHiss, Kind::LongHiss, Kind::Click, Kind::Slap];

    struct Noise(u32);

    impl Noise {
        fn next(&mut self) -> f32 {
            self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (self.0 >> 8) as f32 / (1 << 23) as f32 - 1.0
        }
    }

    fn one_pole(cutoff_hz: f32, rate: u32) -> f32 {
        (-std::f32::consts::TAU * cutoff_hz / rate as f32).exp()
    }

    fn low_passed(samples: Vec<f32>, cutoff_hz: f32, rate: u32) -> Vec<f32> {
        let kept = one_pole(cutoff_hz, rate);
        samples
            .into_iter()
            .scan(0.0, |held, s| {
                *held = kept * *held + (1.0 - kept) * s;
                Some(*held)
            })
            .collect()
    }

    fn high_passed(samples: Vec<f32>, cutoff_hz: f32, rate: u32) -> Vec<f32> {
        let low = low_passed(low_passed(samples.clone(), cutoff_hz, rate), cutoff_hz, rate);
        samples.iter().zip(low).map(|(s, low)| s - low).collect()
    }

    fn decaying(seconds: f32, tau: f32, rate: u32, mut at: impl FnMut(usize, f32) -> f32) -> Vec<f32> {
        (0..samples_in(seconds, rate))
            .map(|n| {
                let t = n as f32 / rate as f32;
                at(n, t) * (-t / tau).exp() * (t / 0.002).min(1.0)
            })
            .collect()
    }

    fn noise(seconds: f32, seed: u32, rate: u32) -> Vec<f32> {
        let mut noise = Noise(seed);
        (0..samples_in(seconds, rate)).map(|_| noise.next()).collect()
    }

    fn variant_seed(variant: u32) -> u32 {
        0x1234_5678 + 7_919 * variant
    }

    fn hit_of(kind: Kind, variant: u32, rate: u32) -> Vec<f32> {
        let vary = 1.0 + 0.08 * variant as f32;
        let seed = variant_seed(variant);
        match kind {
            Kind::Thump => {
                let mut phase = 0.0;
                decaying(0.35, 0.08, rate, |_, t| {
                    phase += std::f32::consts::TAU * (45.0 + 25.0 * (-t / 0.03).exp()) * vary / rate as f32;
                    0.7 * phase.sin()
                })
            }
            Kind::Burst => {
                let body = low_passed(noise(0.25, seed, rate), 2_500.0, rate);
                decaying(0.25, 0.04 * vary, rate, |n, _| 2.5 * body[n])
            }
            Kind::ShortHiss => {
                let hiss = high_passed(noise(0.15, seed, rate), 6_000.0 * vary, rate);
                decaying(0.15, 0.025 * vary, rate, |n, _| 0.6 * hiss[n])
            }
            Kind::LongHiss => {
                let hiss = high_passed(noise(0.5, seed, rate), 6_000.0 * vary, rate);
                let fade = samples_in(0.04, rate) as f32;
                let count = hiss.len() as f32;
                hiss.iter()
                    .enumerate()
                    .map(|(n, s)| {
                        0.4 * s
                            * (n as f32 / samples_in(0.003, rate) as f32).min(1.0)
                            * ((count - n as f32) / fade).min(1.0)
                    })
                    .collect()
            }
            Kind::Click => {
                let mut knock = decaying(0.03, 0.0015 * vary, rate, |_, t| {
                    0.5 * (std::f32::consts::TAU * 2_800.0 * vary * t).sin()
                });
                knock[0] = 0.9;
                knock
            }
            Kind::Slap => {
                let body = low_passed(
                    low_passed(noise(0.15, variant_seed(variant), rate), 700.0 * vary, rate),
                    700.0 * vary,
                    rate,
                );
                decaying(0.15, 0.015 * vary, rate, |n, _| 6.0 * body[n])
            }
        }
    }

    fn played(parts: &[(Kind, u32)], gap: f32, rate: u32) -> (Vec<f32>, Vec<usize>) {
        let mut samples = vec![0.0; samples_in(gap, rate)];
        let mut starts = Vec::new();
        for &(kind, variant) in parts {
            starts.push(samples.len());
            samples.extend(hit_of(kind, variant, rate));
            samples.extend(std::iter::repeat_n(0.0, samples_in(gap, rate)));
        }
        (samples, starts)
    }

    fn seconds(samples: usize, rate: u32) -> f32 {
        samples as f32 / rate as f32
    }

    fn assert_found_once_each(found: &[Hit], starts: &[usize], rate: u32) {
        let onsets: Vec<f32> = found.iter().map(|hit| seconds(hit.start, rate)).collect();
        let expected: Vec<f32> = starts.iter().map(|&start| seconds(start, rate)).collect();
        assert_eq!(onsets.len(), expected.len(), "at {rate}: found {onsets:?}, expected {expected:?}");
        for (onset, expected) in onsets.iter().zip(&expected) {
            assert!((onset - expected).abs() <= ONSET_WITHIN_SECONDS, "at {rate}: {onset} for {expected}");
        }
    }

    #[test]
    fn each_synthetic_kind_of_hit_is_found_once_within_10_ms_of_its_start() {
        for rate in RATES {
            let parts: Vec<(Kind, u32)> = KINDS.iter().map(|&kind| (kind, 0)).collect();
            let (samples, starts) = played(&parts, 0.3, rate);

            assert_found_once_each(&hits(&samples, rate), &starts, rate);
        }
    }

    #[test]
    fn a_hit_is_found_whatever_its_loudness_beside_others() {
        let rate = 44_100;
        let (mut samples, starts) = played(&[(Kind::Burst, 0), (Kind::Burst, 1), (Kind::Burst, 2)], 0.3, rate);
        let quieter = starts[1]..starts[2];
        samples[quieter].iter_mut().for_each(|s| *s *= 0.05);

        let found = hits(&samples, rate);

        assert_found_once_each(&found, &starts, rate);
        assert!(found[1].loudness < found[0].loudness / 10.0, "{found:?}");
    }

    #[test]
    fn two_hits_60_ms_apart_are_two_hits() {
        for rate in RATES {
            for kind in [Kind::Burst, Kind::Click, Kind::ShortHiss] {
                let lead = samples_in(0.2, rate);
                let apart = samples_in(0.06, rate);
                let mut samples = vec![0.0; lead + apart + samples_in(0.4, rate)];
                for (start, variant) in [(lead, 0), (lead + apart, 1)] {
                    let hit = hit_of(kind, variant, rate);
                    let reach = hit.len().min(apart);
                    samples[start..start + reach].copy_from_slice(&hit[..reach]);
                }

                assert_found_once_each(&hits(&samples, rate), &[lead, lead + apart], rate);
            }
        }
    }

    #[test]
    fn a_long_hiss_is_one_hit_as_long_as_the_hiss() {
        for rate in RATES {
            let (samples, starts) = played(&[(Kind::LongHiss, 0)], 0.2, rate);

            let found = hits(&samples, rate);

            assert_found_once_each(&found, &starts, rate);
            let length = seconds(found[0].length, rate);
            assert!((length - 0.5).abs() <= 0.03, "at {rate}: {length} s");
        }
    }

    fn mixed(first: Kind, second: Kind, apart_seconds: f32, rate: u32) -> (Vec<f32>, Vec<usize>) {
        let lead = samples_in(0.2, rate);
        let second_at = lead + samples_in(apart_seconds, rate);
        let mut samples = vec![0.0; second_at + samples_in(0.6, rate)];
        for (start, kind) in [(lead, first), (second_at, second)] {
            samples[start..].iter_mut().zip(hit_of(kind, 0, rate)).for_each(|(sample, hit)| *sample += hit);
        }
        (samples, vec![lead, second_at])
    }

    #[test]
    fn a_hat_or_click_on_a_kicks_tail_is_its_own_hit() {
        for rate in RATES {
            for second in [Kind::ShortHiss, Kind::Click, Kind::Burst] {
                for apart in [0.06, 0.08, 0.11, 0.165] {
                    let (samples, starts) = mixed(Kind::Thump, second, apart, rate);

                    assert_found_once_each(&hits(&samples, rate), &starts, rate);
                }
            }
        }
    }

    #[test]
    fn a_noise_floor_under_the_hits_adds_no_hits() {
        for rate in RATES {
            for floor_dbfs in [-50.0, -45.0, -40.0, -35.0] {
                let parts: Vec<(Kind, u32)> = KINDS.iter().map(|&kind| (kind, 0)).collect();
                let (mut samples, starts) = played(&parts, 0.3, rate);
                let mut noise = Noise(0x2545_f491);
                let level = amplitude(floor_dbfs) * 3f32.sqrt();
                samples.iter_mut().for_each(|s| *s += level * noise.next());

                assert_found_once_each(&hits(&samples, rate), &starts, rate);
            }
        }
    }

    #[test]
    fn silence_and_too_few_samples_have_no_hits() {
        for rate in RATES {
            assert_eq!(hits(&vec![0.0; rate as usize], rate), Vec::new());
            assert_eq!(hits(&[0.0; 3], rate), Vec::new());
            assert_eq!(hits(&[], rate), Vec::new());
        }
    }

    #[test]
    fn noise_below_the_quiet_level_has_no_hits() {
        for rate in RATES {
            let quietest = amplitude(QUIETEST_DBFS);
            let mut noise = Noise(0x2545_f491);
            let mut samples: Vec<f32> = (0..rate as usize * 2).map(|_| quietest * noise.next()).collect();
            samples.iter_mut().take(rate as usize).for_each(|s| *s *= 0.01);

            assert_eq!(hits(&samples, rate), Vec::new(), "at {rate}");
        }
    }

    #[test]
    fn a_hits_loudness_is_its_loudest_moment() {
        let rate = 44_100;
        let (samples, _) = played(&[(Kind::LongHiss, 0)], 0.2, rate);
        let (louder, _) = played(&[(Kind::LongHiss, 0)], 0.2, rate);
        let louder: Vec<f32> = louder.iter().map(|s| 2.0 * s).collect();

        let (quiet, loud) = (hits(&samples, rate)[0].loudness, hits(&louder, rate)[0].loudness);

        assert!((loud / quiet - 2.0).abs() < 0.01, "{quiet} and {loud}");
    }

    fn sounds_by_kind(rate: u32) -> Vec<(Kind, HitSound)> {
        let parts: Vec<(Kind, u32)> =
            KINDS.iter().flat_map(|&kind| (0..3).map(move |variant| (kind, variant))).collect();
        let (samples, _) = played(&parts, 0.3, rate);
        let found = hits(&samples, rate);
        assert_eq!(found.len(), parts.len(), "at {rate}: {found:?}");
        parts.iter().zip(found).map(|(&(kind, _), hit)| (kind, hit.sound)).collect()
    }

    fn farthest_within_and_nearest_outside(sounds: &[(Kind, HitSound)], kind: Kind) -> (f32, f32) {
        let distances = |same: bool| {
            sounds.iter().filter(move |(k, _)| *k == kind).flat_map(move |(_, a)| {
                sounds.iter().filter(move |(k, b)| (*k == kind) == same && a != b).map(move |(_, b)| a.distance(b))
            })
        };
        (distances(true).fold(0.0, f32::max), distances(false).fold(f32::MAX, f32::min))
    }

    #[test]
    fn each_kinds_hits_are_nearer_each_other_than_any_other_kinds() {
        for rate in RATES {
            let sounds = sounds_by_kind(rate);
            for kind in KINDS {
                let (within, outside) = farthest_within_and_nearest_outside(&sounds, kind);

                assert!(within < outside, "at {rate}, {kind:?}: within {within}, nearest other {outside}");
            }
        }
    }

    #[test]
    fn the_synthetic_beatbox_kinds_group_into_their_sounds_on_kick_snare_closed_and_open_hat() {
        let pattern = [Kind::Thump, Kind::ShortHiss, Kind::Burst, Kind::ShortHiss];
        for rate in RATES {
            let mut parts: Vec<(Kind, u32)> =
                (0..12).map(|n| (pattern[n % pattern.len()], n as u32 / pattern.len() as u32)).collect();
            parts.push((Kind::LongHiss, 0));
            let (samples, _) = played(&parts, 0.2, rate);
            let found: Vec<HitSound> = hits(&samples, rate).iter().map(|hit| hit.sound).collect();

            let grouped: Vec<(Vec<usize>, Pad)> =
                sounds_heard(&found).into_iter().map(|sound| (sound.hits, sound.pad)).collect();

            assert_eq!(
                grouped,
                [
                    (vec![0, 4, 8], Pad::Kick),
                    (vec![1, 3, 5, 7, 9, 11], Pad::ClosedHat),
                    (vec![2, 6, 10], Pad::Snare),
                    (vec![12], Pad::OpenHat),
                ],
                "at {rate}"
            );
        }
    }

    #[test]
    fn a_pencils_clicks_and_a_hands_slaps_group_into_two_sounds() {
        for rate in RATES {
            let parts: Vec<(Kind, u32)> =
                (0..8).map(|n| (if n % 2 == 0 { Kind::Slap } else { Kind::Click }, n as u32 / 2)).collect();
            let (samples, _) = played(&parts, 0.2, rate);
            let found: Vec<HitSound> = hits(&samples, rate).iter().map(|hit| hit.sound).collect();

            let grouped: Vec<Vec<usize>> = sounds_heard(&found).into_iter().map(|sound| sound.hits).collect();

            assert_eq!(grouped, [vec![0, 2, 4, 6], vec![1, 3, 5, 7]], "at {rate}");
        }
    }

    #[test]
    #[ignore = "prints the synthetic kinds' descriptions and distances for the plan"]
    fn print_the_synthetic_kinds_descriptions() {
        for rate in RATES {
            let sounds = sounds_by_kind(rate);
            for (kind, sound) in &sounds {
                println!("{rate} {kind:?} {sound:?}");
            }
            for kind in KINDS {
                let (within, outside) = farthest_within_and_nearest_outside(&sounds, kind);
                println!("{rate} {kind:?}: farthest within {within:.2}, nearest other {outside:.2}");
            }
        }
    }

    #[test]
    fn the_fft_of_a_sine_peaks_at_its_bin() {
        let size = 256;
        let mut re: Vec<f32> =
            (0..size).map(|n| (std::f32::consts::TAU * 8.0 * n as f32 / size as f32).cos()).collect();
        let mut im = vec![0.0; size];

        fft(&mut re, &mut im);

        let power: Vec<f32> = re.iter().zip(&im).map(|(re, im)| re * re + im * im).collect();
        let loudest = (0..size / 2).max_by(|&a, &b| power[a].total_cmp(&power[b])).unwrap();
        assert_eq!(loudest, 8);
        assert!((power[8].sqrt() - size as f32 / 2.0).abs() < 0.01, "{}", power[8]);
    }
}
