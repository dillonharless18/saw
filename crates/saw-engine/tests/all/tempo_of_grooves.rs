use std::time::{Duration, Instant};

use saw_core::{Clip, Command, Note, Pad, Project, Sound, TimeSignature};
use saw_engine::{Stereo, render_to_the_end, rhythm};

const QUARTER: u64 = 960;
const SIXTEENTH: u64 = QUARTER / 4;
const EIGHTH: u64 = QUARTER / 2;
const TRIPLET: u64 = QUARTER / 3;
const FULL: u8 = 127;
const SECONDS_PLAYED: f64 = 16.0;
const SECONDS_OF_A_SONG: f64 = 180.0;
const SECONDS_OF_A_SHORT_LOOP: f64 = 6.0;
const SWUNG_OFF_BEAT: u64 = QUARTER * 67 / 100;
const BPM_WITHIN_SHARE: f32 = 0.01;
const TIMES_TIMED: usize = 5;
const SIMPLE_RATIOS: [f32; 9] = [0.5, 2.0 / 3.0, 0.75, 0.8, 1.0, 1.25, 4.0 / 3.0, 1.5, 2.0];
const TEMPOS_BETWEEN_THE_TABLES_STEPS: [f32; 6] = [72.5, 88.8, 101.3, 117.7, 133.3, 158.9];

type Hit = (u64, Pad, u8);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Reading {
    Played,
    HalfOrDouble,
    Wrong,
}

#[derive(Debug, Clone)]
struct Groove {
    name: &'static str,
    beat_ticks: u64,
    bar_ticks: u64,
    hits: Vec<Hit>,
}

fn sixteenths(steps: &[(u64, Pad)]) -> Vec<Hit> {
    steps.iter().map(|&(step, pad)| (step * SIXTEENTH, pad, FULL)).collect()
}

fn every_in_four_four(gap: u64, from: u64, pad: Pad, velocity: u8) -> Vec<Hit> {
    (0..).map(|n| from + n * gap).take_while(|&tick| tick < 4 * QUARTER).map(|tick| (tick, pad, velocity)).collect()
}

fn four_four(name: &'static str, hits: Vec<Hit>) -> Groove {
    Groove { name, beat_ticks: QUARTER, bar_ticks: 4 * QUARTER, hits }
}

fn with(mut hits: Vec<Hit>, more: Vec<Hit>) -> Vec<Hit> {
    hits.extend(more);
    hits
}

fn rock() -> Groove {
    use Pad::*;
    four_four("rock", sixteenths(&[(0, Kick), (10, Kick), (4, Snare), (12, Snare), (2, ClosedHat), (6, ClosedHat), (10, ClosedHat), (14, ClosedHat)]))
}

fn busy_rock() -> Groove {
    four_four("busy rock", with(rock().hits, sixteenths(&[(7, Pad::Kick)])))
}

fn straight_eighths() -> Groove {
    use Pad::*;
    four_four("straight 8ths", with(sixteenths(&[(0, Kick), (8, Kick), (4, Snare), (12, Snare)]), every_in_four_four(EIGHTH, 0, ClosedHat, 90)))
}

fn swung_eighths() -> Groove {
    use Pad::*;
    let hats = (0..4).flat_map(|beat| [(beat * QUARTER, ClosedHat, 80), (beat * QUARTER + SWUNG_OFF_BEAT, ClosedHat, 80)]).collect();
    four_four("swung 8ths", with(vec![(0, Kick, FULL), (2 * QUARTER + SWUNG_OFF_BEAT, Kick, FULL), (QUARTER, Snare, FULL), (3 * QUARTER, Snare, FULL)], hats))
}

fn half_time() -> Groove {
    use Pad::*;
    four_four("half-time", with(sixteenths(&[(0, Kick), (8, Snare)]), every_in_four_four(EIGHTH, 0, ClosedHat, 90)))
}

fn four_on_the_floor() -> Groove {
    use Pad::*;
    four_four("four on the floor", with(sixteenths(&[(0, Kick), (4, Kick), (8, Kick), (12, Kick), (4, Clap), (12, Clap)]), every_in_four_four(QUARTER, EIGHTH, OpenHat, 90)))
}

fn sparse_kick() -> Groove {
    use Pad::*;
    four_four("sparse kick", with(sixteenths(&[(0, Kick), (4, Snare), (12, Snare)]), every_in_four_four(EIGHTH, 0, ClosedHat, 70)))
}

fn triplet_shuffle() -> Groove {
    use Pad::*;
    four_four("triplet shuffle", with(vec![(0, Kick, FULL), (2 * QUARTER, Kick, FULL), (QUARTER, Snare, FULL), (3 * QUARTER, Snare, FULL)], every_in_four_four(TRIPLET, 0, ClosedHat, 80)))
}

fn six_eight() -> Groove {
    use Pad::*;
    let hats = (0..6).map(|n| (n * EIGHTH, ClosedHat, 80)).collect();
    Groove { name: "6/8", beat_ticks: 3 * EIGHTH, bar_ticks: 6 * EIGHTH, hits: with(vec![(0, Kick, FULL), (3 * EIGHTH, Snare, FULL)], hats) }
}

fn swung_eighths_at(name: &'static str, percent: u64) -> Groove {
    use Pad::*;
    let off_beat = QUARTER * percent / 100;
    let hats = (0..4).flat_map(|beat| [(beat * QUARTER, ClosedHat, 80), (beat * QUARTER + off_beat, ClosedHat, 70)]).collect();
    four_four(name, with(vec![(0, Kick, FULL), (2 * QUARTER + off_beat, Kick, FULL), (QUARTER, Snare, FULL), (3 * QUARTER, Snare, FULL)], hats))
}

fn funk_sixteenths() -> Groove {
    use Pad::*;
    let hats = (0..16).map(|n| (n / 2 * EIGHTH + n % 2 * EIGHTH * 62 / 100, ClosedHat, if n % 4 == 0 { 90 } else { 60 })).collect();
    four_four("funk 16ths", with(sixteenths(&[(0, Kick), (3, Kick), (10, Kick), (4, Snare), (12, Snare), (14, Snare)]), hats))
}

fn one_drop() -> Groove {
    use Pad::*;
    let hats = (0..4).flat_map(|beat| [(beat * QUARTER, ClosedHat, 80), (beat * QUARTER + SWUNG_OFF_BEAT, ClosedHat, 70)]).collect();
    four_four("one drop", with(vec![(2 * QUARTER, Kick, FULL), (2 * QUARTER, Rim, FULL)], hats))
}

fn waltz() -> Groove {
    use Pad::*;
    let hats = (0..6).map(|n| (n * EIGHTH, ClosedHat, 70)).collect();
    Groove { name: "waltz", beat_ticks: QUARTER, bar_ticks: 3 * QUARTER, hits: with(vec![(0, Kick, FULL), (QUARTER, Snare, 100), (2 * QUARTER, Snare, 100)], hats) }
}

fn pushed_rock() -> Groove {
    four_four("pushed rock", with(rock().hits, sixteenths(&[(7, Pad::Kick), (15, Pad::Kick)])))
}

fn swung_eighths_played_late_and_unevenly() -> Groove {
    let lateness = [24, 14, 32, 18, 26, 12, 36, 20];
    let softer = [0, 12, 4, 20, 8, 16];
    let hits = swung_eighths().hits.iter().enumerate().map(|(n, &(tick, pad, velocity))| (tick + lateness[n % lateness.len()], pad, velocity - softer[n % softer.len()])).collect();
    four_four("swung 8ths played late and unevenly", hits)
}

fn grooves_the_table_does_not_hold() -> [Groove; 7] {
    [swung_eighths_at("swung 8ths at 60%", 60), swung_eighths_at("swung 8ths at 75%", 75), funk_sixteenths(), one_drop(), waltz(), pushed_rock(), swung_eighths_played_late_and_unevenly()]
}

fn grooves() -> [Groove; 9] {
    [rock(), busy_rock(), straight_eighths(), swung_eighths(), half_time(), four_on_the_floor(), sparse_kick(), triplet_shuffle(), six_eight()]
}

impl Groove {
    fn samples(&self, played_bpm: f32, seconds: f64) -> (Vec<f32>, u32) {
        let project_bpm = f64::from(played_bpm) * self.beat_ticks as f64 / QUARTER as f64;
        let mut project = Project::new(project_bpm, TimeSignature::new(4, 4));
        let bars = (seconds * project_bpm / 240.0).ceil() as u32 + 1;
        project.apply(Command::SetLength { bars }).expect("a length within the most bars");
        let end = u64::from(bars - 1) * 4 * QUARTER;
        let notes = (0..)
            .map(|n| n * self.bar_ticks)
            .take_while(|&start| start < end)
            .flat_map(|start| self.hits.iter().map(move |&(tick, pad, velocity)| Note::new(pad.pitch(), start + tick, SIXTEENTH, velocity)))
            .collect();
        let clip = project.add_clip(Clip::midi(end, notes));
        let track = project.add_track_playing("Drums", Sound::DrumKit);
        project.place_clip(track, clip, 0);
        let render = render_to_the_end(&project, &[]);
        (render.frames.iter().map(|frame: &Stereo| 0.5 * (frame.left + frame.right)).collect(), render.sample_rate)
    }

    fn read_over(&self, played_bpm: f32, seconds: f64) -> f32 {
        let (samples, rate) = self.samples(played_bpm, seconds);
        rhythm(&samples, rate).map_or(0.0, |read| read.bpm)
    }
}

fn reading(read: f32, played: f32) -> Reading {
    let near = |ratio: f32| (read / played - ratio).abs() <= BPM_WITHIN_SHARE * ratio;
    if near(1.0) {
        Reading::Played
    } else if near(0.5) || near(2.0) {
        Reading::HalfOrDouble
    } else {
        Reading::Wrong
    }
}

fn played_tempos() -> impl Iterator<Item = f32> {
    (70..=180).step_by(5).map(|bpm| bpm as f32)
}

fn assert_reads_its_tempo_or_its_half_or_double(groove: Groove) {
    for seconds in [SECONDS_PLAYED, SECONDS_OF_A_SHORT_LOOP] {
        let wrong: Vec<(f32, f32)> = played_tempos().map(|bpm| (bpm, groove.read_over(bpm, seconds))).filter(|&(bpm, read)| reading(read, bpm) == Reading::Wrong).collect();
        assert!(wrong.is_empty(), "{} over {seconds} s: (played, read) {wrong:?}", groove.name);
    }
}

#[test]
fn a_rock_groove_reads_its_tempo_or_its_half_or_double() {
    assert_reads_its_tempo_or_its_half_or_double(rock());
}

#[test]
fn a_rock_groove_with_a_kick_before_three_reads_its_tempo_or_its_half_or_double() {
    assert_reads_its_tempo_or_its_half_or_double(busy_rock());
}

#[test]
fn straight_eighths_read_their_tempo_or_its_half_or_double() {
    assert_reads_its_tempo_or_its_half_or_double(straight_eighths());
}

#[test]
fn swung_eighths_read_their_tempo_or_its_half_or_double() {
    assert_reads_its_tempo_or_its_half_or_double(swung_eighths());
}

#[test]
fn a_half_time_groove_reads_its_tempo_or_its_half_or_double() {
    assert_reads_its_tempo_or_its_half_or_double(half_time());
}

#[test]
fn four_on_the_floor_reads_its_tempo_or_its_half_or_double() {
    assert_reads_its_tempo_or_its_half_or_double(four_on_the_floor());
}

#[test]
fn a_sparse_kick_reads_its_tempo_or_its_half_or_double() {
    assert_reads_its_tempo_or_its_half_or_double(sparse_kick());
}

#[test]
fn a_triplet_shuffle_reads_its_beat_not_a_straight_one() {
    assert_reads_its_tempo_or_its_half_or_double(triplet_shuffle());
}

#[test]
fn six_eight_reads_its_dotted_quarter_not_a_straight_beat() {
    assert_reads_its_tempo_or_its_half_or_double(six_eight());
}

fn a_simple_ratio_of(read: f32, played: f32) -> bool {
    SIMPLE_RATIOS.iter().any(|ratio| (read / played - ratio).abs() <= BPM_WITHIN_SHARE * ratio)
}

fn assert_never_a_few_percent_off_over(seconds: f64) {
    for groove in grooves_the_table_does_not_hold() {
        let off: Vec<(f32, f32)> = TEMPOS_BETWEEN_THE_TABLES_STEPS.iter().map(|&bpm| (bpm, groove.read_over(bpm, seconds))).filter(|&(bpm, read)| !a_simple_ratio_of(read, bpm)).collect();
        assert!(off.is_empty(), "{} over {seconds} s: (played, read) {off:?}", groove.name);
    }
}

#[test]
fn grooves_the_table_does_not_hold_are_never_a_few_percent_off_over_4_s() {
    assert_never_a_few_percent_off_over(4.0);
}

#[test]
fn grooves_the_table_does_not_hold_are_never_a_few_percent_off_over_6_s() {
    assert_never_a_few_percent_off_over(6.0);
}

#[test]
fn grooves_the_table_does_not_hold_are_never_a_few_percent_off_over_8_s() {
    assert_never_a_few_percent_off_over(8.0);
}

#[test]
fn grooves_the_table_does_not_hold_are_never_a_few_percent_off_over_10_s() {
    assert_never_a_few_percent_off_over(10.0);
}

fn median(mut took: Vec<Duration>) -> Duration {
    took.sort();
    took[took.len() / 2]
}

fn marked_readings(groove: &Groove, seconds: f64) -> String {
    played_tempos()
        .map(|bpm| {
            let read = groove.read_over(bpm, seconds);
            let mark = match reading(read, bpm) {
                Reading::Played => "",
                Reading::HalfOrDouble => "~",
                Reading::Wrong => "!",
            };
            format!(" {bpm:.0}:{read:.0}{mark}")
        })
        .collect()
}

#[test]
#[ignore = "prints the table of readings and the time a song-long example takes, for the plan: run with --run-ignored only --no-capture"]
fn the_table_of_grooves() {
    for groove in grooves() {
        println!("{:<18}{}", groove.name, marked_readings(&groove, SECONDS_PLAYED));
    }
    for groove in grooves() {
        println!("{:<10} {SECONDS_OF_A_SHORT_LOOP} s{}", groove.name, marked_readings(&groove, SECONDS_OF_A_SHORT_LOOP));
    }
    let (song, rate) = rock().samples(140.0, SECONDS_OF_A_SONG);
    let took = (0..TIMES_TIMED)
        .map(|_| {
            let started = Instant::now();
            assert!(rhythm(&song, rate).is_some());
            started.elapsed()
        })
        .collect();
    println!("reading {SECONDS_OF_A_SONG} s of rock at 140: median {:?} of {TIMES_TIMED}", median(took));
}
