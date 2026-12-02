use std::ops::Range;

const LOWEST_HZ: f32 = 60.0;
const HIGHEST_HZ: f32 = 1000.0;
const ANALYSIS_RATE: u32 = 16_000;
const HOPS_A_SECOND: u32 = 100;
const YIN_THRESHOLD: f32 = 0.2;
const QUIETEST_DBFS: f32 = -60.0;
const QUIET_DB_BELOW_LOUDEST: f32 = 25.0;
const EAR_CORNER_HZ: f32 = 130.0;
const DIP_DB: f32 = 2.0;
const DIP_REACH_FRAMES: usize = 15;
const DIP_SPACING_FRAMES: usize = 15;
const BRIDGED_GAP_FRAMES: usize = 2;
const HOLD_FRAMES: usize = 8;
const ATTACK_FRAMES: usize = 20;
const ATTACK_REACH_SEMITONES: f32 = 1.5;
const NEW_PITCH_SEMITONES: f32 = 0.75;
const HELD_BAND_SEMITONES: f32 = 0.35;
const SHORTEST_NOTE_FRAMES: usize = 5;
const MEDIAN_REACH_FRAMES: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SungNote {
    pub start: usize,
    pub length: usize,
    pub pitch: f32,
    pub loudness: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Heard {
    pub pitch: Option<f32>,
    pub level: f32,
}

pub fn hear(samples: &[f32], sample_rate: u32) -> Vec<SungNote> {
    hear_analysed_at(samples, sample_rate, ANALYSIS_RATE)
}

pub(crate) fn hear_analysed_at(samples: &[f32], sample_rate: u32, analysis_rate: u32) -> Vec<SungNote> {
    let analysis = Analysis::at(sample_rate, analysis_rate);
    let frames = analysis.frames(samples);
    let sung = sung_pitches(&frames);
    sounds(&sung)
        .into_iter()
        .flat_map(|sound| notes_in(&frames, &sung, sound))
        .map(|held| analysis.note(samples, held))
        .collect()
}

pub fn hear_latest(samples: &[f32], sample_rate: u32) -> Heard {
    let analysis = Analysis::at(sample_rate, ANALYSIS_RATE);
    let latest = &samples[samples.len().saturating_sub(analysis.window() * analysis.factor)..];
    let level = rms(latest);
    let frame = analysis.frames(latest).last().copied();
    Heard { pitch: frame.and_then(|frame| frame.pitch).filter(|_| decibels(level) >= QUIETEST_DBFS), level }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Frame {
    level: f32,
    to_the_ear: f32,
    pitch: Option<f32>,
}

#[derive(Debug, Clone, PartialEq)]
struct Held {
    frames: Range<usize>,
    pitch: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Lags {
    shortest: usize,
    longest: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Analysis {
    factor: usize,
    rate: u32,
    lags: Lags,
}

impl Analysis {
    fn at(sample_rate: u32, analysis_rate: u32) -> Self {
        let factor = (sample_rate / analysis_rate).max(1) as usize;
        let rate = sample_rate / factor as u32;
        let shortest = ((rate as f32 / HIGHEST_HZ).floor() as usize).max(2);
        let longest = (rate as f32 / LOWEST_HZ).ceil() as usize;
        Self { factor, rate, lags: Lags { shortest, longest } }
    }

    fn hop(self) -> usize {
        (self.rate / HOPS_A_SECOND).max(1) as usize
    }

    fn window(self) -> usize {
        2 * self.lags.longest + 2
    }

    fn frames(self, samples: &[f32]) -> Vec<Frame> {
        let analysed = decimated(samples, self.factor);
        if analysed.len() < self.window() {
            return Vec::new();
        }
        (0..=(analysed.len() - self.window()) / self.hop())
            .map(|n| self.frame_of(&analysed[n * self.hop()..n * self.hop() + self.window()]))
            .collect()
    }

    fn frame_of(self, window: &[f32]) -> Frame {
        Frame {
            level: rms(window),
            to_the_ear: rms(&weighted_to_the_ear(window, self.rate)),
            pitch: yin_period(window, self.lags).map(|period| midi_of(self.rate as f32 / period)),
        }
    }

    fn sample_at(self, frame: usize) -> usize {
        (frame * self.hop() + self.window() / 2) * self.factor
    }

    fn note(self, samples: &[f32], held: Held) -> SungNote {
        let half_a_hop = self.hop() * self.factor / 2;
        let start = self.sample_at(held.frames.start).saturating_sub(half_a_hop).min(samples.len());
        let end = (self.sample_at(held.frames.end - 1) + half_a_hop).min(samples.len());
        SungNote { start, length: end - start, pitch: held.pitch, loudness: rms(&samples[start..end]) }
    }
}

fn decimated(samples: &[f32], factor: usize) -> Vec<f32> {
    samples.chunks_exact(factor).map(|chunk| chunk.iter().sum::<f32>() / factor as f32).collect()
}

fn weighted_to_the_ear(window: &[f32], rate: u32) -> Vec<f32> {
    let kept = (-std::f32::consts::TAU * EAR_CORNER_HZ / rate as f32).exp();
    window.windows(2).map(|pair| pair[1] - kept * pair[0]).collect()
}

fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

fn decibels(level: f32) -> f32 {
    20.0 * level.max(1e-9).log10()
}

fn midi_of(hz: f32) -> f32 {
    69.0 + 12.0 * (hz / 440.0).log2()
}

fn yin_period(window: &[f32], lags: Lags) -> Option<f32> {
    let width = lags.longest + 1;
    let difference: Vec<f32> = (0..=lags.longest + 1)
        .map(|lag| (0..width).map(|j| window[j] - window[j + lag]).map(|d| d * d).sum())
        .collect();
    let normalised = cumulative_mean_normalised(&difference);
    let dip = first_dip_below(&normalised, lags, YIN_THRESHOLD)?;
    Some(dip as f32 + parabolic_offset(&normalised, dip))
}

fn cumulative_mean_normalised(difference: &[f32]) -> Vec<f32> {
    let running_sums = difference.iter().skip(1).scan(0.0, |sum, d| {
        *sum += d;
        Some(*sum)
    });
    std::iter::once(1.0)
        .chain(
            difference
                .iter()
                .skip(1)
                .zip(running_sums)
                .enumerate()
                .map(|(n, (d, sum))| if sum <= 0.0 { 1.0 } else { d * (n + 1) as f32 / sum }),
        )
        .collect()
}

fn first_dip_below(normalised: &[f32], lags: Lags, threshold: f32) -> Option<usize> {
    let below = (lags.shortest..=lags.longest).find(|&lag| normalised[lag] < threshold)?;
    Some(
        (below..lags.longest)
            .take_while(|&lag| normalised[lag + 1] < normalised[lag])
            .last()
            .map_or(below, |lag| lag + 1),
    )
}

fn parabolic_offset(values: &[f32], at: usize) -> f32 {
    if at == 0 || at + 1 >= values.len() {
        return 0.0;
    }
    let (left, middle, right) = (values[at - 1], values[at], values[at + 1]);
    let curve = left - 2.0 * middle + right;
    if curve <= 0.0 { 0.0 } else { (0.5 * (left - right) / curve).clamp(-0.5, 0.5) }
}

fn quiet_level(frames: &[Frame]) -> f32 {
    let pitched: Vec<f32> = frames.iter().map(|frame| if frame.pitch.is_some() { frame.level } else { 0.0 }).collect();
    let loudest_held =
        (0..pitched.len()).map(|n| median(around(&pitched, n, HOLD_FRAMES / 2).to_vec())).fold(0.0, f32::max);
    (decibels(loudest_held) - QUIET_DB_BELOW_LOUDEST).max(QUIETEST_DBFS)
}

fn around<T>(values: &[T], at: usize, reach: usize) -> &[T] {
    &values[at.saturating_sub(reach)..(at + reach + 1).min(values.len())]
}

fn sung_pitches(frames: &[Frame]) -> Vec<Option<f32>> {
    let quiet = quiet_level(frames);
    frames.iter().map(|frame| frame.pitch.filter(|_| decibels(frame.level) >= quiet)).collect()
}

fn sounds(sung: &[Option<f32>]) -> Vec<Range<usize>> {
    let voiced: Vec<usize> = (0..sung.len()).filter(|&n| sung[n].is_some()).collect();
    let mut sounds: Vec<Range<usize>> = Vec::new();
    for n in voiced {
        match sounds.last_mut() {
            Some(sound) if n - sound.end <= BRIDGED_GAP_FRAMES => sound.end = n + 1,
            _ => sounds.push(n..n + 1),
        }
    }
    sounds
}

fn notes_in(frames: &[Frame], sung: &[Option<f32>], sound: Range<usize>) -> Vec<Held> {
    let pitches = median_filtered(&sung[sound.clone()]);
    let contour = smoothed(&frames[sound.clone()].iter().map(|frame| decibels(frame.to_the_ear)).collect::<Vec<_>>());
    let segments = segments_between(pitches.len(), cuts(deep_dips(&contour), pitch_changes(&pitches)));
    joined(&pitches, segments)
        .into_iter()
        .filter_map(|segment| held_in(&pitches, segment))
        .map(|held| Held { frames: sound.start + held.frames.start..sound.start + held.frames.end, pitch: held.pitch })
        .collect()
}

fn smoothed(values: &[f32]) -> Vec<f32> {
    (0..values.len())
        .map(|n| {
            let near = around(values, n, 1);
            near.iter().sum::<f32>() / near.len() as f32
        })
        .collect()
}

fn deep_dips(contour: &[f32]) -> Vec<usize> {
    let candidates: Vec<(usize, f32)> = (DIP_SPACING_FRAMES..contour.len().saturating_sub(DIP_SPACING_FRAMES))
        .filter(|&n| contour[n] < contour[n - 1] && contour[n] <= contour[n + 1])
        .map(|n| (n, dip_depth(contour, n)))
        .filter(|&(_, depth)| depth >= DIP_DB)
        .collect();
    strongest_apart(candidates, DIP_SPACING_FRAMES)
}

fn dip_depth(contour: &[f32], at: usize) -> f32 {
    let before = contour[at.saturating_sub(DIP_REACH_FRAMES)..=at].iter().copied().fold(f32::MIN, f32::max);
    let after = contour[at..(at + DIP_REACH_FRAMES + 1).min(contour.len())].iter().copied().fold(f32::MIN, f32::max);
    before.min(after) - contour[at]
}

fn median_filtered(pitches: &[Option<f32>]) -> Vec<Option<f32>> {
    (0..pitches.len())
        .map(|n| {
            pitches[n]?;
            Some(median(voiced(around(pitches, n, MEDIAN_REACH_FRAMES))))
        })
        .collect()
}

fn median(mut values: Vec<f32>) -> f32 {
    values.sort_by(f32::total_cmp);
    values[values.len() / 2]
}

fn voiced(pitches: &[Option<f32>]) -> Vec<f32> {
    pitches.iter().flatten().copied().collect()
}

fn mean(values: &[f32]) -> Option<f32> {
    (!values.is_empty()).then(|| values.iter().sum::<f32>() / values.len() as f32)
}

fn mostly_voiced_mean(pitches: &[Option<f32>]) -> Option<f32> {
    let voiced = voiced(pitches);
    if voiced.len() * 2 < pitches.len().max(1) {
        return None;
    }
    mean(&voiced)
}

fn pitch_change_at(pitches: &[Option<f32>], at: usize) -> f32 {
    if at < HOLD_FRAMES || at + HOLD_FRAMES > pitches.len() {
        return 0.0;
    }
    match (mostly_voiced_mean(&pitches[at - HOLD_FRAMES..at]), mostly_voiced_mean(&pitches[at..at + HOLD_FRAMES])) {
        (Some(before), Some(after)) => after - before,
        _ => 0.0,
    }
}

fn pitch_changes(pitches: &[Option<f32>]) -> Vec<usize> {
    let change: Vec<f32> = (0..pitches.len()).map(|n| pitch_change_at(pitches, n).abs()).collect();
    let candidates: Vec<(usize, f32)> = (0..change.len())
        .filter(|&n| change[n] >= NEW_PITCH_SEMITONES)
        .filter(|&n| around(&change, n, HOLD_FRAMES / 2).iter().all(|&c| c <= change[n]))
        .map(|n| (n, change[n]))
        .collect();
    strongest_apart(candidates, HOLD_FRAMES)
}

fn strongest_apart(mut candidates: Vec<(usize, f32)>, spacing: usize) -> Vec<usize> {
    candidates.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut kept: Vec<usize> = Vec::new();
    for (at, _) in candidates {
        if kept.iter().all(|&other| at.abs_diff(other) >= spacing) {
            kept.push(at);
        }
    }
    kept.sort_unstable();
    kept
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Onset {
    Articulated,
    NewPitch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Cut {
    at: usize,
    onset: Onset,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Segment {
    frames: Range<usize>,
    settled: Range<usize>,
    onset: Onset,
}

fn cuts(dips: Vec<usize>, changes: Vec<usize>) -> Vec<Cut> {
    let near = |at: usize, others: &[usize]| {
        others.iter().copied().filter(|other| at.abs_diff(*other) < DIP_SPACING_FRAMES).min()
    };
    let articulations = dips
        .iter()
        .map(|&dip| Cut { at: near(dip, &changes).map_or(dip, |change| change.min(dip)), onset: Onset::Articulated });
    let lone_changes = changes
        .iter()
        .copied()
        .filter(|&change| near(change, &dips).is_none())
        .map(|change| Cut { at: change, onset: Onset::NewPitch });
    let mut cuts: Vec<Cut> = articulations.chain(lone_changes).collect();
    cuts.sort_unstable_by_key(|cut| cut.at);
    cuts.dedup_by_key(|cut| cut.at);
    cuts
}

fn segments_between(length: usize, cuts: Vec<Cut>) -> Vec<Segment> {
    let mut starts: Vec<Cut> = std::iter::once(Cut { at: 0, onset: Onset::Articulated }).chain(cuts).collect();
    starts.push(Cut { at: length, onset: Onset::Articulated });
    starts
        .windows(2)
        .map(|pair| Segment { frames: pair[0].at..pair[1].at, settled: pair[0].at..pair[1].at, onset: pair[0].onset })
        .filter(|segment| !segment.frames.is_empty())
        .collect()
}

fn joined(pitches: &[Option<f32>], segments: Vec<Segment>) -> Vec<Segment> {
    let led_in = merged_into_last(
        segments,
        |last, next| next.onset == Onset::NewPitch && leads_in(pitches, last, next),
        |last, next| Segment {
            frames: last.frames.start..next.frames.end,
            settled: next.settled.clone(),
            onset: last.onset,
        },
    );
    let let_go = merged_into_last(
        led_in,
        |_, next| next.onset == Onset::NewPitch && !is_held(pitches, &next.settled),
        |last, next| Segment { frames: last.frames.start..next.frames.end, ..last.clone() },
    );
    merged_into_last(
        let_go,
        |last, next| next.onset == Onset::NewPitch && same_pitch(pitches, last, next),
        |last, next| Segment {
            frames: last.frames.start..next.frames.end,
            settled: last.settled.start..next.settled.end,
            onset: last.onset,
        },
    )
}

fn merged_into_last(
    segments: Vec<Segment>,
    belongs: impl Fn(&Segment, &Segment) -> bool,
    merge: impl Fn(&Segment, &Segment) -> Segment,
) -> Vec<Segment> {
    segments.into_iter().fold(Vec::new(), |mut merged: Vec<Segment>, next| {
        match merged.last_mut() {
            Some(last) if belongs(last, &next) => *last = merge(last, &next),
            _ => merged.push(next),
        }
        merged
    })
}

fn leads_in(pitches: &[Option<f32>], last: &Segment, next: &Segment) -> bool {
    !is_held(pitches, &last.settled) || is_attack_on(pitches, last, next)
}

fn is_attack_on(pitches: &[Option<f32>], last: &Segment, next: &Segment) -> bool {
    last.onset == Onset::Articulated
        && last.frames.len() < ATTACK_FRAMES
        && within(pitches, last, next, ATTACK_REACH_SEMITONES)
}

fn same_pitch(pitches: &[Option<f32>], last: &Segment, next: &Segment) -> bool {
    within(pitches, last, next, NEW_PITCH_SEMITONES)
}

fn within(pitches: &[Option<f32>], last: &Segment, next: &Segment, semitones: f32) -> bool {
    match (settled_pitch(pitches, &last.settled), settled_pitch(pitches, &next.settled)) {
        (Some(last), Some(next)) => (last - next).abs() < semitones,
        _ => false,
    }
}

fn settled_pitch(pitches: &[Option<f32>], settled: &Range<usize>) -> Option<f32> {
    mean(&held_pitches(&pitches[settled.clone()]))
}

fn is_held(pitches: &[Option<f32>], frames: &Range<usize>) -> bool {
    held_pitches(&pitches[frames.clone()]).len() >= HOLD_FRAMES
}

fn held_pitches(pitches: &[Option<f32>]) -> Vec<f32> {
    let mut voiced = voiced(pitches);
    if voiced.is_empty() {
        return voiced;
    }
    let centre = median(voiced.clone());
    voiced.retain(|pitch| (pitch - centre).abs() <= HELD_BAND_SEMITONES);
    voiced
}

fn held_in(pitches: &[Option<f32>], segment: Segment) -> Option<Held> {
    let voiced: Vec<usize> = segment.frames.clone().filter(|&n| pitches[n].is_some()).collect();
    if voiced.len() < SHORTEST_NOTE_FRAMES {
        return None;
    }
    let pitch = settled_pitch(pitches, &segment.settled)?;
    Some(Held { frames: voiced[0]..voiced[voiced.len() - 1] + 1, pitch })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 16_000;
    const VIBRATO_HZ: f32 = 5.5;
    const RAMP_SECONDS: f32 = 0.01;

    #[derive(Debug, Clone, Copy)]
    struct Part {
        seconds: f32,
        from: f32,
        to: f32,
        vibrato: f32,
        level: f32,
    }

    fn held(pitch: f32, seconds: f32) -> Part {
        Part { seconds, from: pitch, to: pitch, vibrato: 0.0, level: 0.3 }
    }

    fn slide(from: f32, to: f32, seconds: f32) -> Part {
        Part { seconds, from, to, vibrato: 0.0, level: 0.3 }
    }

    fn with_vibrato(pitch: f32, depth: f32, seconds: f32) -> Part {
        Part { vibrato: depth, ..held(pitch, seconds) }
    }

    fn dip(pitch: f32, seconds: f32) -> Part {
        Part { level: 0.03, ..held(pitch, seconds) }
    }

    fn silence(seconds: f32) -> Part {
        Part { level: 0.0, ..held(60.0, seconds) }
    }

    fn hz_of(midi: f32) -> f32 {
        440.0 * 2f32.powf((midi - 69.0) / 12.0)
    }

    fn sung(parts: &[Part], rate: u32, harmonics: usize) -> Vec<f32> {
        let mut phase = 0.0_f64;
        let mut level = 0.0_f32;
        let mut samples = Vec::new();
        for part in parts {
            let count = (part.seconds * rate as f32).round() as usize;
            let ramp = (RAMP_SECONDS * rate as f32) as usize;
            let level_before = level;
            for n in 0..count {
                let through = n as f32 / count as f32;
                let t = n as f32 / rate as f32;
                let pitch = part.from
                    + (part.to - part.from) * through
                    + part.vibrato * (std::f32::consts::TAU * VIBRATO_HZ * t).sin();
                phase += f64::from(hz_of(pitch)) / f64::from(rate);
                level = if n < ramp {
                    level_before + (part.level - level_before) * n as f32 / ramp as f32
                } else {
                    part.level
                };
                let tone: f32 =
                    (1..=harmonics).map(|k| (std::f64::consts::TAU * phase * k as f64).sin() as f32 / k as f32).sum();
                samples.push(level * tone);
            }
        }
        samples
    }

    fn sine(hz: f32, seconds: f32, amplitude: f32, rate: u32) -> Vec<f32> {
        let count = (seconds * rate as f32) as usize;
        (0..count).map(|n| amplitude * (std::f32::consts::TAU * hz * n as f32 / rate as f32).sin()).collect()
    }

    fn quiet_noise(seconds: f32, amplitude: f32) -> Vec<f32> {
        let mut state = 0x2545_f491_u32;
        (0..(seconds * RATE as f32) as usize)
            .map(|_| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                amplitude * ((state >> 8) as f32 / (1 << 23) as f32 - 1.0)
            })
            .collect()
    }

    fn starts_and_pitches(notes: &[SungNote], rate: u32) -> Vec<(f32, f32)> {
        notes.iter().map(|note| (note.start as f32 / rate as f32, note.pitch)).collect()
    }

    fn rounded_pitches(notes: &[SungNote]) -> Vec<f32> {
        notes.iter().map(|note| note.pitch.round()).collect()
    }

    fn cents_out(pitch: f32, hz: f32) -> f32 {
        (pitch - midi_of(hz)) * 100.0
    }

    #[test]
    fn steady_sines_from_80_to_800_hz_are_each_one_note_within_10_cents() {
        for rate in [16_000, 44_100, 48_000] {
            for hz in [80.0, 110.0, 165.0, 220.0, 330.0, 440.0, 600.0, 800.0] {
                let notes = hear(&sine(hz, 0.5, 0.5, rate), rate);

                assert_eq!(notes.len(), 1, "{hz} Hz at {rate}: {notes:?}");
                let cents = cents_out(notes[0].pitch, hz);
                assert!(cents.abs() <= 10.0, "{hz} Hz at {rate} is {cents} cents out");
            }
        }
    }

    #[test]
    fn a_steady_sine_is_one_note_from_start_to_end_with_its_level_as_loudness() {
        let notes = hear(&sine(220.0, 1.0, 0.5, RATE), RATE);

        let note = notes[0];
        assert!(note.start < RATE as usize / 25, "starts at {}", note.start);
        assert!(note.start + note.length > RATE as usize * 24 / 25, "ends at {}", note.start + note.length);
        assert!((note.loudness - 0.5 / 2f32.sqrt()).abs() < 0.01, "loudness {}", note.loudness);
    }

    #[test]
    fn a_sine_sweep_between_two_held_pitches_gives_just_those_two_notes() {
        let parts = [silence(0.2), held(57.0, 0.4), slide(57.0, 69.0, 1.0), held(69.0, 0.4), silence(0.2)];

        let notes = hear(&sung(&parts, RATE, 1), RATE);

        assert_eq!(rounded_pitches(&notes), vec![57.0, 69.0], "{notes:?}");
    }

    #[test]
    fn a_synthetic_sung_phrase_gives_exactly_its_notes() {
        let rate = 44_100;
        let parts = [
            silence(0.2),
            held(60.0, 0.4),
            held(62.0, 0.4),
            held(64.0, 0.4),
            silence(0.25),
            held(67.0, 0.35),
            slide(67.0, 69.0, 0.12),
            held(69.0, 0.4),
            silence(0.25),
            with_vibrato(65.0, 0.35, 0.8),
            silence(0.25),
            held(62.0, 0.35),
            dip(62.0, 0.04),
            held(62.0, 0.35),
            silence(0.3),
        ];
        let expected = [
            (0.2, 0.6, 60.0),
            (0.6, 1.0, 62.0),
            (1.0, 1.4, 64.0),
            (1.65, 2.06, 67.0),
            (2.06, 2.52, 69.0),
            (2.77, 3.57, 65.0),
            (3.82, 4.17, 62.0),
            (4.21, 4.56, 62.0),
        ];

        let notes = hear(&sung(&parts, rate, 5), rate);

        assert_eq!(notes.len(), expected.len(), "{notes:?}");
        for (note, (expected_start, expected_end, expected_pitch)) in notes.iter().zip(expected) {
            let (start, end) = (note.start as f32 / rate as f32, (note.start + note.length) as f32 / rate as f32);
            assert!((note.pitch - expected_pitch).abs() <= 0.15, "{note:?} for {expected_pitch}");
            assert!((start - expected_start).abs() <= 0.07, "{start} for {expected_start}: {note:?}");
            assert!((end - expected_end).abs() <= 0.07, "{end} for {expected_end}: {note:?}");
        }
    }

    #[test]
    fn vibrato_is_one_note_at_its_average_pitch() {
        let notes = hear(&sung(&[silence(0.1), with_vibrato(57.0, 0.4, 1.5), silence(0.1)], RATE, 5), RATE);

        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!((notes[0].pitch - 57.0).abs() <= 0.1, "{notes:?}");
    }

    #[test]
    fn a_repeated_pitch_with_a_dip_between_is_two_notes() {
        let parts = [silence(0.1), held(55.0, 0.3), dip(55.0, 0.04), held(55.0, 0.3), silence(0.1)];

        let notes = hear(&sung(&parts, RATE, 5), RATE);

        let heard = starts_and_pitches(&notes, RATE);
        assert_eq!(heard.len(), 2, "{heard:?}");
        assert!((heard[1].0 - 0.4).abs() <= 0.04, "{heard:?}");
    }

    #[test]
    fn a_new_pitch_held_for_less_than_80_ms_is_not_a_note() {
        let parts = [silence(0.1), held(60.0, 0.4), held(64.0, 0.05), held(60.0, 0.4), silence(0.1)];

        let notes = hear(&sung(&parts, RATE, 5), RATE);

        assert_eq!(rounded_pitches(&notes), vec![60.0], "{notes:?}");
    }

    #[test]
    fn a_short_first_note_slurred_into_a_new_pitch_is_kept() {
        let parts = [silence(0.2), held(60.0, 0.12), held(64.0, 0.4), held(67.0, 0.4), silence(0.2)];

        let notes = hear(&sung(&parts, RATE, 5), RATE);

        let heard = starts_and_pitches(&notes, RATE);
        let pitches: Vec<f32> = heard.iter().map(|(_, pitch)| pitch.round()).collect();
        assert_eq!(pitches, vec![60.0, 64.0, 67.0], "{heard:?}");
        assert!((heard[1].0 - 0.32).abs() <= 0.04, "{heard:?}");
    }

    #[test]
    fn a_loud_click_does_not_make_a_quiet_take_quiet() {
        let mut samples = sung(&[silence(0.2), Part { level: 0.01, ..held(57.0, 1.0) }, silence(0.2)], RATE, 5);
        let click_at = RATE as usize / 10;
        samples[click_at..click_at + RATE as usize / 40].iter_mut().enumerate().for_each(|(n, sample)| {
            *sample = if n % 3 == 0 { 0.9 } else { -0.45 };
        });

        let notes = hear(&samples, RATE);

        assert_eq!(rounded_pitches(&notes), vec![57.0], "{notes:?}");
    }

    #[test]
    fn noise_below_the_quiet_level_gives_no_notes() {
        let quietest = 10f32.powf(QUIETEST_DBFS / 20.0);
        let noise = quiet_noise(2.0, quietest);

        assert!(rms(&noise) < quietest);
        assert_eq!(hear(&noise, RATE), Vec::new());
    }

    #[test]
    fn silence_and_too_few_samples_give_no_notes() {
        assert_eq!(hear(&[0.0; 32_000], RATE), Vec::new());
        assert_eq!(hear(&sine(220.0, 0.01, 0.5, RATE), RATE), Vec::new());
        assert_eq!(hear(&[], RATE), Vec::new());
    }

    #[test]
    fn the_latest_window_reports_a_steady_tones_pitch_and_level() {
        for rate in [16_000, 48_000] {
            let heard = hear_latest(&sine(330.0, 0.25, 0.4, rate), rate);

            let cents = cents_out(heard.pitch.unwrap(), 330.0);
            assert!(cents.abs() <= 10.0, "{cents} cents at {rate}");
            assert!((heard.level - 0.4 / 2f32.sqrt()).abs() < 0.01, "level {} at {rate}", heard.level);
        }
    }

    #[test]
    fn the_latest_window_of_a_tone_that_stopped_is_silent() {
        let mut samples = sine(330.0, 0.25, 0.4, RATE);
        samples.extend(std::iter::repeat_n(0.0, RATE as usize / 10));

        assert_eq!(hear_latest(&samples, RATE), Heard { pitch: None, level: 0.0 });
    }

    #[test]
    fn the_latest_window_of_silence_has_no_pitch() {
        assert_eq!(hear_latest(&[0.0; 8_000], RATE), Heard { pitch: None, level: 0.0 });
        assert_eq!(hear_latest(&[], RATE), Heard { pitch: None, level: 0.0 });
    }
}
