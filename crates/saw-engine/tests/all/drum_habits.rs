use saw_core::TimeSignature;
use saw_engine::{DrumHabits, Rhythm, drum_habits, drum_habits_at_each_tempo, rhythm};

use crate::built_signals::Noise;

const RATE: u32 = 44_100;
const LEAD_IN_SECONDS: f32 = 0.37;
const TAIL_SECONDS: f32 = 0.5;
const SHARE_WITHIN: f32 = 0.01;
const DOWNBEAT_WITHIN_SECONDS: f32 = 0.015;
const BPM_WITHIN_SHARE: f32 = 0.02;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Drum {
    Kick,
    Snare,
    Hat,
}

impl Drum {
    fn seconds(self) -> f32 {
        match self {
            Drum::Kick => 0.2,
            Drum::Snare => 0.15,
            Drum::Hat => 0.05,
        }
    }
}

struct Voices {
    noise: Noise,
    snare_low: f32,
    hat_low: f32,
}

impl Voices {
    fn new() -> Self {
        Self { noise: Noise(5), snare_low: 0.0, hat_low: 0.0 }
    }

    fn sample(&mut self, drum: Drum, t: f32) -> f32 {
        let noise = self.noise.next();
        match drum {
            Drum::Kick => 0.8 * (-t / 0.05).exp() * (std::f32::consts::TAU * (50.0 + 90.0 * (-t / 0.012).exp()) * t).sin(),
            Drum::Snare => {
                self.snare_low += 0.45 * (noise - self.snare_low);
                0.8 * (-t / 0.04).exp() * (self.snare_low + 0.4 * (std::f32::consts::TAU * 190.0 * t).sin())
            }
            Drum::Hat => {
                self.hat_low += 0.6 * (noise - self.hat_low);
                0.25 * (-t / 0.012).exp() * (noise - self.hat_low)
            }
        }
    }
}

type Bar = Vec<(usize, Drum)>;

#[derive(Debug, Clone)]
struct Kit {
    bpm: f32,
    meter: TimeSignature,
    bars: Vec<Bar>,
    times_round: usize,
    skipped_beats: usize,
    eighths_swung: f32,
}

impl Kit {
    fn new(bpm: f32, meter: TimeSignature, bars: Vec<Bar>) -> Self {
        Self { bpm, meter, bars, times_round: 8, skipped_beats: 0, eighths_swung: 50.0 }
    }

    fn steps_per_beat(&self) -> usize {
        16 / self.meter.denominator as usize
    }

    fn steps_per_bar(&self) -> usize {
        self.steps_per_beat() * self.meter.numerator as usize
    }

    fn beat_seconds(&self) -> f32 {
        60.0 / self.bpm
    }

    fn step_in_beats(&self, step: usize) -> f32 {
        let per_beat = self.steps_per_beat();
        let (beat, within) = (step / per_beat, (step % per_beat) as f32 / per_beat as f32);
        let swung = if within < 0.5 { within * self.eighths_swung / 50.0 } else { self.eighths_swung / 100.0 + (within - 0.5) * (100.0 - self.eighths_swung) / 50.0 };
        beat as f32 + swung
    }

    fn first_whole_bar(&self) -> f32 {
        let beats_per_bar = self.meter.numerator as usize;
        let skipped_bars = self.skipped_beats.div_ceil(beats_per_bar);
        LEAD_IN_SECONDS + (skipped_bars * beats_per_bar - self.skipped_beats) as f32 * self.beat_seconds()
    }

    fn hits(&self) -> Vec<(f32, Drum)> {
        let skipped = self.skipped_beats as f32;
        (0..self.times_round * self.bars.len())
            .flat_map(|n| {
                let bar_start = (n * self.meter.numerator as usize) as f32;
                self.bars[n % self.bars.len()].iter().map(move |&(step, drum)| (bar_start + self.step_in_beats(step), drum))
            })
            .filter(|&(beats, _)| beats >= skipped)
            .map(|(beats, drum)| (LEAD_IN_SECONDS + (beats - skipped) * self.beat_seconds(), drum))
            .collect()
    }

    fn samples(&self) -> Vec<f32> {
        let rate = RATE as f32;
        let hits = self.hits();
        let end = hits.iter().map(|(at, _)| at).fold(0.0f32, |a, b| a.max(*b)) + TAIL_SECONDS;
        let mut samples = vec![0.0; (end * rate) as usize];
        let mut voices = Voices::new();
        for (at, drum) in hits {
            let start = (at * rate).round() as usize;
            for (n, sample) in samples.iter_mut().skip(start).take((drum.seconds() * rate) as usize).enumerate() {
                *sample += voices.sample(drum, n as f32 / rate);
            }
        }
        samples
    }

    fn measured(&self) -> DrumHabits {
        let samples = self.samples();
        let rhythm = rhythm(&samples, RATE).unwrap_or_else(|| panic!("no rhythm read from {self:?}"));
        drum_habits(&samples, RATE, &rhythm, self.meter).unwrap_or_else(|| panic!("no drum habits read from {self:?}"))
    }

    fn played_shares(&self, drum: Drum) -> Vec<f32> {
        let mut shares = vec![0.0; self.steps_per_bar()];
        for bar in &self.bars {
            for &(step, _) in bar.iter().filter(|(_, played)| *played == drum) {
                shares[step] += 1.0 / self.bars.len() as f32;
            }
        }
        shares
    }
}

fn four_four() -> TimeSignature {
    TimeSignature::new(4, 4)
}

fn groove() -> Bar {
    use Drum::*;
    vec![(0, Kick), (2, Hat), (4, Snare), (6, Hat), (10, Kick), (12, Snare), (14, Hat)]
}

fn assert_shares(read: &[f32], played: &[f32], within: f32, what: &str) {
    assert_eq!(read.len(), played.len(), "{what}: {read:?}");
    for (step, (read, played)) in read.iter().zip(played).enumerate() {
        assert!((read - played).abs() <= within, "{what}, step {step}: read {read}, played {played}; all read {read_all:?}", read_all = read);
    }
}

fn assert_kit_reads_as_played(kit: &Kit, within: f32) -> DrumHabits {
    let read = kit.measured();
    assert_shares(&read.low, &kit.played_shares(Drum::Kick), within, "kick, low");
    assert_shares(&read.mid, &kit.played_shares(Drum::Snare), within, "snare, mid");
    assert_shares(&read.high, &kit.played_shares(Drum::Hat), within, "hats, high");
    read
}

#[test]
fn a_kit_loop_reads_each_bands_hits_on_their_steps() {
    for bpm in [84.0, 110.0, 124.0, 142.0, 160.0, 176.0] {
        let kit = Kit::new(bpm, four_four(), vec![groove()]);
        let read = assert_kit_reads_as_played(&kit, SHARE_WITHIN);
        assert!(read.bars >= 6, "{bpm}: {} bars", read.bars);
    }
}

#[test]
fn the_bar_line_is_found_where_the_kick_gathers() {
    for skipped_beats in [0, 1, 2, 3] {
        let kit = Kit { skipped_beats, ..Kit::new(112.0, four_four(), vec![groove()]) };
        let read = assert_kit_reads_as_played(&kit, SHARE_WITHIN);
        assert!(
            (read.first_downbeat - kit.first_whole_bar()).abs() <= DOWNBEAT_WITHIN_SECONDS,
            "starting {skipped_beats} beats in: first downbeat read at {}, played at {}",
            read.first_downbeat,
            kit.first_whole_bar()
        );
    }
}

#[test]
fn a_bar_of_three_reads_twelve_steps() {
    use Drum::*;
    let waltz = vec![(0, Kick), (2, Hat), (4, Snare), (6, Hat), (8, Snare), (10, Hat)];
    let kit = Kit { skipped_beats: 1, ..Kit::new(132.0, TimeSignature::new(3, 4), vec![waltz]) };
    let read = assert_kit_reads_as_played(&kit, SHARE_WITHIN);
    assert_eq!(read.low.len(), 12);
}

#[test]
fn swung_hats_land_on_their_own_step() {
    for percent in [60.0, 67.0, 72.0] {
        let kit = Kit { eighths_swung: percent, ..Kit::new(100.0, four_four(), vec![groove()]) };
        assert_kit_reads_as_played(&kit, SHARE_WITHIN);
    }
}

#[test]
fn a_hit_played_in_every_other_bar_reads_as_half() {
    let mut fill = groove();
    fill.push((15, Drum::Kick));
    let kit = Kit::new(118.0, four_four(), vec![groove(), fill]);
    let read = kit.measured();
    let fills_read = read.low[15] * read.bars as f32;
    assert!((fills_read - fills_read.round()).abs() <= 0.01 && (fills_read - read.bars as f32 / 2.0).abs() <= 0.5, "{} bars: {:?}", read.bars, read.low);
    let every_bar = Kit::new(118.0, four_four(), vec![groove()]);
    let mut low = read.low.clone();
    low[15] = 0.0;
    assert_shares(&low, &every_bar.played_shares(Drum::Kick), SHARE_WITHIN, "kick, low, but the fill");
    assert_shares(&read.mid, &kit.played_shares(Drum::Snare), SHARE_WITHIN, "snare, mid");
    assert_shares(&read.high, &kit.played_shares(Drum::Hat), SHARE_WITHIN, "hats, high");
}

#[test]
fn a_kick_and_a_hat_struck_together_read_as_the_kick_alone() {
    use Drum::*;
    let together = vec![(0, Kick), (0, Hat), (2, Hat), (4, Snare), (6, Hat), (10, Kick), (12, Snare), (14, Hat)];
    let read = Kit::new(110.0, four_four(), vec![together]).measured();
    assert!((read.low[0] - 1.0).abs() <= SHARE_WITHIN, "{:?}", read.low);
    assert!(read.high[0] <= SHARE_WITHIN, "{:?}", read.high);
}

#[test]
fn a_grid_without_a_whole_bar_reads_no_habits() {
    let kit = Kit { times_round: 1, ..Kit::new(120.0, four_four(), vec![groove()]) };
    let beats: Vec<f32> = (0..4).map(|n| LEAD_IN_SECONDS + n as f32 * kit.beat_seconds()).collect();
    let one_bar = Rhythm { bpm: 120.0, other_tempos: [60.0, 240.0], beats, swing: None };
    assert_eq!(drum_habits(&kit.samples(), RATE, &one_bar, kit.meter), None);
}

fn busy_groove() -> Bar {
    use Drum::*;
    vec![(0, Kick), (2, Hat), (4, Snare), (6, Hat), (7, Kick), (10, Kick), (12, Snare), (14, Hat)]
}

#[test]
fn a_rock_groove_on_the_test_kit_reads_at_its_tempo_or_its_half_or_double() {
    for (name, bar) in [("groove", groove()), ("busy groove", busy_groove())] {
        for bpm in (70..=180).step_by(10).map(|bpm| bpm as f32) {
            let read = rhythm(&Kit::new(bpm, four_four(), vec![bar.clone()]).samples(), RATE).expect("a rhythm").bpm;
            let ratio = read / bpm;
            assert!([0.5, 1.0, 2.0].iter().any(|played| (ratio - played).abs() <= BPM_WITHIN_SHARE * played), "{name} at {bpm} read {read}");
        }
    }
}

#[test]
fn the_last_beat_read_is_the_last_beat_played_not_the_fill_kick_after_it() {
    let mut fill = groove();
    fill.push((15, Drum::Kick));
    let kit = Kit::new(118.0, four_four(), vec![groove(), fill]);
    let read = rhythm(&kit.samples(), RATE).expect("a rhythm");
    let last = *read.beats.last().expect("beats");
    let last_played = LEAD_IN_SECONDS + (kit.times_round * kit.bars.len() * kit.meter.numerator as usize - 1) as f32 * kit.beat_seconds();
    assert!((last - last_played).abs() <= DOWNBEAT_WITHIN_SECONDS, "the last beat read at {last}s, the last played at {last_played}s");
}

fn shares_on(steps: &[usize], share: f32) -> Vec<f32> {
    let mut shares = vec![0.0; 16];
    for step in steps {
        shares[*step] = share;
    }
    shares
}

#[test]
fn at_half_the_tempo_read_a_bar_spans_two_played_bars_on_eighth_steps() {
    let kit = Kit::new(100.0, four_four(), vec![groove()]);
    let samples = kit.samples();
    let rhythm = rhythm(&samples, RATE).unwrap();

    let half = drum_habits_at_each_tempo(&samples, RATE, &rhythm, kit.meter).half.expect("habits at half the tempo");

    assert_shares(&half.low, &shares_on(&[0, 5, 8, 13], 1.0), SHARE_WITHIN, "kick at half");
    assert_shares(&half.mid, &shares_on(&[2, 6, 10, 14], 1.0), SHARE_WITHIN, "snare at half");
}

#[test]
fn at_double_the_tempo_read_a_bar_is_half_a_played_bar_on_thirty_second_steps() {
    let kit = Kit::new(100.0, four_four(), vec![groove()]);
    let samples = kit.samples();
    let rhythm = rhythm(&samples, RATE).unwrap();

    let double = drum_habits_at_each_tempo(&samples, RATE, &rhythm, kit.meter).double.expect("habits at double the tempo");

    assert_shares(&double.low, &shares_on(&[0, 4], 0.5), 0.07, "kick at double, alternating halves of the played bar");
    assert_shares(&double.mid, &shares_on(&[8], 1.0), 0.07, "snare at double");
}

#[test]
fn as_read_the_habits_at_each_tempo_are_the_habits() {
    let kit = Kit::new(100.0, four_four(), vec![groove()]);
    let samples = kit.samples();
    let rhythm = rhythm(&samples, RATE).unwrap();

    assert_eq!(drum_habits_at_each_tempo(&samples, RATE, &rhythm, kit.meter).as_read, drum_habits(&samples, RATE, &rhythm, kit.meter));
}
