use std::collections::HashSet;

use saw_core::{DrumBand, Grid, TimeSignature, drum_band};

use crate::beatbox::hits;
use crate::rhythm::{Rhythm, Swing};

const SIXTEENTHS_IN_A_WHOLE_NOTE: usize = 16;
const ON_THE_BEAT_WITHIN_BEATS: f32 = 0.125;
const ON_A_STEP_WITHIN_STEPS: f32 = 0.5;
const STRAIGHTEST_SWING_PERCENT: f32 = 50.0;
const MOST_SWING_PERCENT: f32 = 75.0;

#[derive(Debug, Clone, PartialEq)]
pub struct DrumHabits {
    pub first_downbeat: f32,
    pub bars: usize,
    pub low: Vec<f32>,
    pub mid: Vec<f32>,
    pub high: Vec<f32>,
}

pub fn drum_habits(samples: &[f32], rate: u32, rhythm: &Rhythm, meter: TimeSignature) -> Option<DrumHabits> {
    let banded: Vec<BandedHit> =
        hits(samples, rate).iter().map(|hit| BandedHit { seconds: hit.start as f32 / rate as f32, band: drum_band(&hit.sound) }).collect();
    habits_on_grid(&banded, &rhythm.beats, rhythm.swing, BarShape::of(meter))
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BandedHit {
    seconds: f32,
    band: DrumBand,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BarShape {
    beats: usize,
    steps_per_beat: usize,
}

impl BarShape {
    fn of(meter: TimeSignature) -> Self {
        Self {
            beats: meter.numerator as usize,
            steps_per_beat: (SIXTEENTHS_IN_A_WHOLE_NOTE / meter.denominator.max(1) as usize).max(1),
        }
    }

    fn steps(&self) -> usize {
        self.beats * self.steps_per_beat
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Step {
    bar: usize,
    step: usize,
    seconds: f32,
    width: f32,
}

fn habits_on_grid(hits: &[BandedHit], beats: &[f32], swing: Option<Swing>, shape: BarShape) -> Option<DrumHabits> {
    if shape.beats == 0 {
        return None;
    }
    let downbeat = downbeat_phase(hits, beats, shape.beats);
    let bar_starts: Vec<usize> = (downbeat..).step_by(shape.beats).take_while(|&start| start + shape.beats < beats.len()).collect();
    let first_downbeat = beats[*bar_starts.first()?];
    let steps: Vec<Step> = bar_starts
        .iter()
        .enumerate()
        .flat_map(|(bar, &start)| (0..shape.steps()).map(move |step| step_on_grid(&beats[start..=start + shape.beats], bar, step, shape, swing)))
        .collect();
    let marked: HashSet<(usize, usize, DrumBand)> =
        hits.iter().filter_map(|hit| nearest_step(&steps, hit.seconds).map(|step| (step.bar, step.step, hit.band))).collect();
    let shares = |band: DrumBand| {
        (0..shape.steps())
            .map(|step| (0..bar_starts.len()).filter(|&bar| marked.contains(&(bar, step, band))).count() as f32 / bar_starts.len() as f32)
            .collect()
    };
    Some(DrumHabits { first_downbeat, bars: bar_starts.len(), low: shares(DrumBand::Low), mid: shares(DrumBand::Mid), high: shares(DrumBand::High) })
}

fn downbeat_phase(hits: &[BandedHit], beats: &[f32], beats_per_bar: usize) -> usize {
    let mut on_each_phase = vec![(0usize, 0usize); beats_per_bar];
    for hit in hits {
        if let Some(beat) = beat_struck(beats, hit.seconds) {
            let (low, mid) = &mut on_each_phase[beat % beats_per_bar];
            match hit.band {
                DrumBand::Low => *low += 1,
                DrumBand::Mid => *mid += 1,
                DrumBand::High => {}
            }
        }
    }
    (0..beats_per_bar)
        .max_by(|&a, &b| {
            let (low_a, mid_a) = on_each_phase[a];
            let (low_b, mid_b) = on_each_phase[b];
            low_a.cmp(&low_b).then(mid_b.cmp(&mid_a)).then(b.cmp(&a))
        })
        .unwrap_or(0)
}

fn beat_struck(beats: &[f32], seconds: f32) -> Option<usize> {
    let after = beats.partition_point(|&beat| beat < seconds);
    let nearest = [after.checked_sub(1), Some(after)]
        .into_iter()
        .flatten()
        .filter(|&n| n < beats.len())
        .min_by(|&a, &b| (beats[a] - seconds).abs().total_cmp(&(beats[b] - seconds).abs()))?;
    let gap = beat_gap(beats, nearest)?;
    ((beats[nearest] - seconds).abs() <= ON_THE_BEAT_WITHIN_BEATS * gap).then_some(nearest)
}

fn beat_gap(beats: &[f32], n: usize) -> Option<f32> {
    beats.get(n + 1).or_else(|| n.checked_sub(1).and_then(|before| beats.get(before))).map(|other| (other - beats[n]).abs())
}

fn step_on_grid(bar_beats: &[f32], bar: usize, step: usize, shape: BarShape, swing: Option<Swing>) -> Step {
    let in_beats = swung(step as f32 / shape.steps_per_beat as f32, swing);
    let beat = (in_beats.floor() as usize).min(shape.beats - 1);
    let gap = bar_beats[beat + 1] - bar_beats[beat];
    Step { bar, step, seconds: bar_beats[beat] + (in_beats - beat as f32) * gap, width: gap / shape.steps_per_beat as f32 }
}

fn swung(in_beats: f32, swing: Option<Swing>) -> f32 {
    let Some((pair, percent)) = swing.and_then(|swing| Some((pair_in_beats(swing.step)?, swing.percent))) else {
        return in_beats;
    };
    let late = percent.clamp(STRAIGHTEST_SWING_PERCENT, MOST_SWING_PERCENT) / 100.0;
    let pairs = (in_beats / pair).floor();
    let within = in_beats / pair - pairs;
    let moved = if within < 0.5 { within * 2.0 * late } else { late + (within - 0.5) * 2.0 * (1.0 - late) };
    (pairs + moved) * pair
}

fn pair_in_beats(step: Grid) -> Option<f32> {
    match step {
        Grid::Eighth => Some(1.0),
        Grid::Sixteenth => Some(0.5),
        _ => None,
    }
}

fn nearest_step(steps: &[Step], seconds: f32) -> Option<Step> {
    steps
        .iter()
        .min_by(|a, b| (a.seconds - seconds).abs().total_cmp(&(b.seconds - seconds).abs()))
        .filter(|step| (step.seconds - seconds).abs() <= ON_A_STEP_WITHIN_STEPS * step.width)
        .copied()
}
