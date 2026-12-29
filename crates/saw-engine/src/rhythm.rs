use std::ops::{Range, RangeInclusive};

use saw_core::Grid;

use crate::beatbox::Envelope;
use crate::decibels::amplitude;

const SLOWEST_BPM: f32 = 40.0;
const FASTEST_BPM: f32 = 240.0;
const PREFERRED_BPM: f32 = 120.0;
const PREFERENCE_OCTAVES: f32 = 0.7;
const SHORTEST_GAP_OF_PERIOD: f32 = 0.5;
const LONGEST_GAP_OF_PERIOD: f32 = 2.0;
const TIGHTNESS: f32 = 100.0;
const FEWEST_BEATS: usize = 4;
const WEAKEST_END_BEAT_SHARE: f32 = 0.5;
const END_BEAT_WITHIN_PERIOD: f32 = 0.1;
const END_GRID_BEATS: usize = 16;
const STEADY_GAP_OF_PERIOD: RangeInclusive<f32> = 0.8..=1.25;
const PEAK_SPREAD_FRAMES: usize = 3;
const LAG_SEARCH_FRAMES: usize = 2;
const MULTIPLES_SUMMED: usize = 8;
const METRICAL_SPAN: RangeInclusive<f32> = 2.0 / 3.0..=1.5;
const NEIGHBOUR_WITHIN: f32 = 0.03;
const HIT_SHARE_OF_BEATS: f32 = 0.15;
const SWUNG_IN_HALF_THE_BEATS: f32 = 0.5;
const EIGHTH_OFF_BEAT: Range<f32> = 0.42..0.82;
const SIXTEENTH_OFF_BEATS: [Range<f32>; 2] = [0.21..0.41, 0.71..0.91];

#[derive(Debug, Clone, PartialEq)]
pub struct Rhythm {
    pub bpm: f32,
    pub other_tempos: [f32; 2],
    pub beats: Vec<f32>,
    pub swing: Option<Swing>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Swing {
    pub step: Grid,
    pub percent: f32,
}

pub fn rhythm(samples: &[f32], rate: u32) -> Option<Rhythm> {
    let envelope = Envelope::of(samples, rate);
    let accents = accents(&envelope);
    let frame_seconds = envelope.hop as f32 / rate as f32;
    let centred = centred(&accents);
    let period = beat_period(&centred, frame_seconds)?;
    let beats = beat_frames(&accents, period);
    if beats.len() < FEWEST_BEATS {
        return None;
    }
    let bpm = 60.0 / (period * frame_seconds);
    Some(Rhythm {
        bpm,
        other_tempos: other_tempos(&centred, period, bpm),
        swing: swing(&rises(&envelope), &beats),
        beats: beats.iter().map(|frame| frame * frame_seconds).collect(),
    })
}

#[derive(Debug, Clone, Copy)]
struct Levels {
    now: f32,
    before: f32,
    quiet: f32,
}

impl Levels {
    fn floored(now: f32, before: f32, quiet: f32) -> Self {
        Levels { now: now.max(quiet), before: before.max(quiet), quiet }
    }

    fn amplitude_rise_over_quiet(self) -> f32 {
        let quiet = amplitude(self.quiet);
        amplitude_over(amplitude(self.now), quiet) - amplitude_over(amplitude(self.before), quiet)
    }
}

fn amplitude_over(level: f32, quiet: f32) -> f32 {
    (level * level - quiet * quiet).max(0.0).sqrt()
}

fn onset_strength(envelope: &Envelope, rise: impl Fn(Levels) -> f32) -> Vec<f32> {
    let quiet = envelope.quiet_level();
    let bands = envelope.onset_bands();
    (0..bands[0].len())
        .map(|frame| {
            bands
                .iter()
                .map(|band| rise(Levels::floored(band[frame], envelope.loudest_recently(band, frame), quiet)).max(0.0))
                .sum()
        })
        .collect()
}

fn accents(envelope: &Envelope) -> Vec<f32> {
    onset_strength(envelope, Levels::amplitude_rise_over_quiet)
}

fn rises(envelope: &Envelope) -> Vec<f32> {
    onset_strength(envelope, |levels| levels.now - levels.before)
}

fn lag_of(bpm: f32, frame_seconds: f32) -> f32 {
    60.0 / (bpm * frame_seconds)
}

fn preference(lag: f32, frame_seconds: f32) -> f32 {
    let octaves = (lag_of(PREFERRED_BPM, frame_seconds) / lag).log2() / PREFERENCE_OCTAVES;
    (-0.5 * octaves * octaves).exp()
}

fn centred(strength: &[f32]) -> Vec<f32> {
    let mean = strength.iter().sum::<f32>() / strength.len().max(1) as f32;
    strength.iter().map(|s| s - mean).collect()
}

fn autocorrelation(centred: &[f32], lag: usize) -> f32 {
    if lag >= centred.len() {
        return 0.0;
    }
    centred.iter().zip(&centred[lag..]).map(|(a, b)| a * b).sum::<f32>() / centred.len() as f32
}

struct Correlations {
    first_lag: usize,
    values: Vec<f32>,
}

impl Correlations {
    fn over(centred: &[f32], lags: Range<usize>) -> Self {
        Correlations { first_lag: lags.start, values: lags.map(|lag| autocorrelation(centred, lag)).collect() }
    }

    fn lag(&self, n: usize) -> f32 {
        (self.first_lag + n) as f32
    }

    fn refined(&self, n: usize) -> f32 {
        self.lag(n) + peak_offset(&self.values[n - 1..=n + 1])
    }

    fn with_neighbours(&self) -> Range<usize> {
        1..self.values.len().saturating_sub(1)
    }

    fn likeliest(&self, frame_seconds: f32) -> Option<f32> {
        let weighted = |n: usize| self.values[n] * preference(self.lag(n), frame_seconds);
        let best = self.with_neighbours().max_by(|&a, &b| weighted(a).total_cmp(&weighted(b)))?;
        (self.values[best] > 0.0).then(|| self.refined(best))
    }

    fn peaks_within(&self, lags: RangeInclusive<f32>) -> impl Iterator<Item = f32> {
        let peak = |n: &usize| self.values[*n] > 0.0 && self.values[*n] > self.values[n - 1] && self.values[*n] >= self.values[n + 1];
        self.with_neighbours().filter(move |&n| lags.contains(&self.lag(n))).filter(peak).map(|n| self.refined(n))
    }

    fn searched(&self, lag: f32) -> bool {
        let lags = self.with_neighbours();
        (self.lag(lags.start)..=self.lag(lags.end.saturating_sub(1))).contains(&lag)
    }
}

fn beat_period(centred: &[f32], frame_seconds: f32) -> Option<f32> {
    let lags = lag_of(FASTEST_BPM, frame_seconds).floor() as usize..lag_of(SLOWEST_BPM, frame_seconds).ceil() as usize + 1;
    let correlations = Correlations::over(centred, lags);
    let likeliest = correlations.likeliest(frame_seconds)?;
    let metrical = most_metrical(centred, &correlations, likeliest);
    Some(preferred_octave(centred, &correlations, metrical, frame_seconds))
}

fn periodicity(centred: &[f32], lag: f32) -> f32 {
    (1..=MULTIPLES_SUMMED).map(|multiple| correlation_near(centred, lag * multiple as f32)).sum()
}

struct Scored {
    lag: f32,
    periodicity: f32,
}

fn most_metrical(centred: &[f32], correlations: &Correlations, likeliest: f32) -> f32 {
    let scored = |lag: f32| Scored { lag, periodicity: periodicity(centred, lag) };
    let reach = likeliest * METRICAL_SPAN.start() * (1.0 - NEIGHBOUR_WITHIN)..=likeliest * METRICAL_SPAN.end() * (1.0 + NEIGHBOUR_WITHIN);
    correlations.peaks_within(reach).map(scored).fold(scored(likeliest), |kept, other| if other.periodicity > kept.periodicity { other } else { kept }).lag
}

fn preferred_octave(centred: &[f32], correlations: &Correlations, lag: f32, frame_seconds: f32) -> f32 {
    let weighted = |lag: f32| correlation_near(centred, lag) * preference(lag, frame_seconds);
    [lag / 2.0, lag * 2.0].into_iter().filter(|&other| correlations.searched(other)).fold(lag, |kept, other| if weighted(other) > weighted(kept) { other } else { kept })
}

fn peak_offset(around: &[f32]) -> f32 {
    let (before, at, after) = (around[0], around[1], around[2]);
    let curve = before - 2.0 * at + after;
    if curve >= 0.0 { 0.0 } else { (0.5 * (before - after) / curve).clamp(-0.5, 0.5) }
}

fn correlation_near(centred: &[f32], lag: f32) -> f32 {
    let lag = lag.round() as usize;
    (lag.saturating_sub(LAG_SEARCH_FRAMES)..=lag + LAG_SEARCH_FRAMES)
        .map(|lag| autocorrelation(centred, lag))
        .fold(f32::MIN, f32::max)
}

fn other_tempos(centred: &[f32], period: f32, bpm: f32) -> [f32; 2] {
    let (half, double) = (bpm / 2.0, bpm * 2.0);
    if correlation_near(centred, period * 2.0) >= correlation_near(centred, period / 2.0) {
        [half, double]
    } else {
        [double, half]
    }
}

fn normalised(strength: &[f32]) -> Vec<f32> {
    let centred = centred(strength);
    let spread = (centred.iter().map(|s| s * s).sum::<f32>() / centred.len().max(1) as f32).sqrt();
    if spread <= 0.0 { vec![0.0; strength.len()] } else { strength.iter().map(|s| s / spread).collect() }
}

fn beat_frames(strength: &[f32], period: f32) -> Vec<f32> {
    let onsets = normalised(strength);
    let gaps = (period * SHORTEST_GAP_OF_PERIOD).round().max(1.0) as usize..(period * LONGEST_GAP_OF_PERIOD).round() as usize + 1;
    let penalties: Vec<f32> = (0..gaps.end).map(|gap| TIGHTNESS * (gap as f32 / period).ln().powi(2)).collect();
    let mut score = vec![0.0f32; onsets.len()];
    let mut previous: Vec<Option<usize>> = vec![None; onsets.len()];
    for frame in 0..onsets.len() {
        let best = gaps
            .clone()
            .take_while(|&gap| gap <= frame)
            .map(|gap| (frame - gap, score[frame - gap] - penalties[gap]))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|&(_, carried)| carried > 0.0);
        score[frame] = onsets[frame] + best.map_or(0.0, |(_, carried)| carried);
        previous[frame] = best.map(|(from, _)| from);
    }
    let free = chain_ending_at(best_scored(0..score.len(), &onsets, &score), &previous);
    let on_its_grid = BeatGrid::of_last_beats(&free, period);
    let chain = best_scored((0..score.len()).filter(|&frame| on_its_grid.holds(frame)), &onsets, &score).map_or(free, |last| chain_ending_at(Some(last), &previous));
    steady_at_the_ends(trimmed(&chain, strength), period).iter().map(|&frame| peak_at(strength, frame)).collect()
}

struct BeatGrid {
    origin: f32,
    period: f32,
}

impl BeatGrid {
    fn of_last_beats(chain: &[usize], period: f32) -> Self {
        let recent = &chain[chain.len().saturating_sub(END_GRID_BEATS)..];
        let anchor = recent.get(recent.len() / 2).map_or(0.0, |&frame| frame as f32);
        let off_grid = |frame: &usize| {
            let from_anchor = *frame as f32 - anchor;
            from_anchor - (from_anchor / period).round() * period
        };
        BeatGrid { origin: anchor + median(recent.iter().map(off_grid).collect()).unwrap_or(0.0), period }
    }

    fn holds(&self, frame: usize) -> bool {
        let beats = (frame as f32 - self.origin) / self.period;
        (beats - beats.round()).abs() <= END_BEAT_WITHIN_PERIOD
    }
}

fn best_scored(frames: impl Iterator<Item = usize>, onsets: &[f32], score: &[f32]) -> Option<usize> {
    frames.filter(|&frame| onsets[frame] > 0.0).max_by(|&a, &b| score[a].total_cmp(&score[b]))
}

fn chain_ending_at(last: Option<usize>, previous: &[Option<usize>]) -> Vec<usize> {
    let mut chain: Vec<usize> = std::iter::successors(last, |&frame| previous[frame]).collect();
    chain.reverse();
    chain
}

fn trimmed<'a>(chain: &'a [usize], strength: &[f32]) -> &'a [usize] {
    let Some(typical) = median(chain.iter().map(|&frame| strength[frame]).collect()) else {
        return chain;
    };
    let strong = |frame: &&usize| strength[**frame] >= WEAKEST_END_BEAT_SHARE * typical;
    let first = chain.iter().position(|frame| strong(&frame)).unwrap_or(chain.len());
    let last = chain.iter().rposition(|frame| strong(&frame)).map_or(first, |last| last + 1);
    &chain[first..last.max(first)]
}

fn steady_at_the_ends(chain: &[usize], period: f32) -> &[usize] {
    let steady = |pair: &[usize]| STEADY_GAP_OF_PERIOD.contains(&((pair[1] - pair[0]) as f32 / period));
    let first = chain.windows(2).position(steady).unwrap_or(chain.len());
    let last = chain.windows(2).rposition(steady).map_or(first, |last| last + 2);
    &chain[first..last.max(first)]
}

fn peak_at(strength: &[f32], frame: usize) -> f32 {
    let around = frame.saturating_sub(PEAK_SPREAD_FRAMES)..(frame + PEAK_SPREAD_FRAMES + 1).min(strength.len());
    let total: f32 = strength[around.clone()].iter().sum();
    if total <= 0.0 {
        return frame as f32;
    }
    around.map(|n| n as f32 * strength[n]).sum::<f32>() / total
}

fn median(mut values: Vec<f32>) -> Option<f32> {
    values.sort_by(f32::total_cmp);
    values.get(values.len() / 2).copied()
}

fn loudest_between(strength: &[f32], from: f32, until: f32) -> Option<(f32, f32)> {
    let frames = (from.ceil() as usize).min(strength.len())..(until.floor() as usize + 1).min(strength.len());
    let loudest = frames.max_by(|&a, &b| strength[a].total_cmp(&strength[b]))?;
    Some((peak_at(strength, loudest), strength[loudest]))
}

struct OffBeat {
    place: f32,
    strength: f32,
}

fn off_beats(strength: &[f32], beats: &[f32], window: &Range<f32>) -> Vec<Option<OffBeat>> {
    beats
        .windows(2)
        .map(|pair| {
            let gap = pair[1] - pair[0];
            loudest_between(strength, pair[0] + window.start * gap, pair[0] + window.end * gap)
                .map(|(at, strength)| OffBeat { place: (at - pair[0]) / gap, strength })
        })
        .collect()
}

fn hits_in_half_the_beats(found: &[Option<OffBeat>], hit_strength: f32) -> bool {
    let hits = found.iter().flatten().filter(|off| off.strength >= hit_strength).count();
    hits as f32 >= SWUNG_IN_HALF_THE_BEATS * found.len() as f32
}

fn percents(found: Vec<Option<OffBeat>>, hit_strength: f32, pair_starts_at: f32, pair_length: f32) -> Vec<f32> {
    found
        .into_iter()
        .flatten()
        .filter(|off| off.strength >= hit_strength)
        .map(|off| 100.0 * (off.place - pair_starts_at) / pair_length)
        .collect()
}

fn swing(strength: &[f32], beats: &[f32]) -> Option<Swing> {
    let beat_strength = median(beats.iter().filter_map(|&beat| strength.get(beat.round() as usize).copied()).collect())
        .filter(|&strength| strength > 0.0)?;
    let hit_strength = HIT_SHARE_OF_BEATS * beat_strength;
    let [first, second] = SIXTEENTH_OFF_BEATS.map(|window| off_beats(strength, beats, &window));
    if hits_in_half_the_beats(&first, hit_strength) {
        let mut both = percents(first, hit_strength, 0.0, 0.5);
        both.extend(percents(second, hit_strength, 0.5, 0.5));
        return median(both).map(|percent| Swing { step: Grid::Sixteenth, percent });
    }
    let eighths = off_beats(strength, beats, &EIGHTH_OFF_BEAT);
    if hits_in_half_the_beats(&eighths, hit_strength) {
        return median(percents(eighths, hit_strength, 0.0, 1.0)).map(|percent| Swing { step: Grid::Eighth, percent });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;
    const RING_SECONDS: f32 = 0.2;
    const FIRST_HIT_SECONDS: f32 = 0.1;
    const SECOND_HIT_SECONDS: f32 = 0.25;
    const PEAK_WITHIN_FRAMES: usize = 10;
    const UNDER_ITS_OWN_ACCENT: f32 = 0.8;
    const SECONDS_RENDERED: f32 = 2.0;
    const LOUD_GAIN: f32 = 0.5;
    const SOFT_GAIN: f32 = 0.05;
    const SOFT_HIT_SECONDS: f32 = 1.5;
    const WITHIN_SHARE_OF_ITS_LEVEL: f32 = 0.05;

    struct Burst {
        at_seconds: f32,
        gain: f32,
    }

    fn loud_at(at_seconds: f32) -> Burst {
        Burst { at_seconds, gain: LOUD_GAIN }
    }

    fn ringing_bursts(bursts: &[Burst]) -> Vec<f32> {
        let mut seed = 1u32;
        let mut noise = move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1u32 << 23) as f32 - 1.0
        };
        let mut samples = vec![0.0f32; (SECONDS_RENDERED * RATE as f32) as usize];
        for burst in bursts {
            let first = (burst.at_seconds * RATE as f32) as usize;
            for (n, sample) in samples[first..].iter_mut().enumerate() {
                *sample += burst.gain * noise() * (-(n as f32 / RATE as f32) / RING_SECONDS).exp();
            }
        }
        samples
    }

    fn accent_near(accents: &[f32], seconds: f32, frame_seconds: f32) -> f32 {
        let frame = (seconds / frame_seconds).round() as usize;
        accents[frame.saturating_sub(PEAK_WITHIN_FRAMES)..frame + PEAK_WITHIN_FRAMES].iter().copied().fold(0.0, f32::max)
    }

    #[test]
    fn known_bug_702_a_hit_struck_while_another_still_rings_reads_well_under_its_own_accent() {
        let envelope = Envelope::of(&ringing_bursts(&[loud_at(FIRST_HIT_SECONDS), loud_at(SECOND_HIT_SECONDS)]), RATE);
        let frame_seconds = envelope.hop as f32 / RATE as f32;
        let accents = accents(&envelope);
        let (first, second) = (accent_near(&accents, FIRST_HIT_SECONDS, frame_seconds), accent_near(&accents, SECOND_HIT_SECONDS, frame_seconds));
        assert!(second < UNDER_ITS_OWN_ACCENT * first, "first {first}, second {second}");
    }

    #[test]
    fn a_soft_hit_after_silence_reads_the_accent_its_level_says() {
        let envelope = Envelope::of(&ringing_bursts(&[loud_at(FIRST_HIT_SECONDS), Burst { at_seconds: SOFT_HIT_SECONDS, gain: SOFT_GAIN }]), RATE);
        let frame_seconds = envelope.hop as f32 / RATE as f32;
        let accents = accents(&envelope);
        let (loud, soft) = (accent_near(&accents, FIRST_HIT_SECONDS, frame_seconds), accent_near(&accents, SOFT_HIT_SECONDS, frame_seconds));
        let level_says = SOFT_GAIN / LOUD_GAIN;
        assert!((soft / loud - level_says).abs() <= WITHIN_SHARE_OF_ITS_LEVEL * level_says, "loud {loud}, soft {soft}: {} where its level says {level_says}", soft / loud);
    }
}
