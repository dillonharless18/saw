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
const BPM_WITHIN_SHARE: f32 = 0.02;
const TIMES_TIMED: usize = 5;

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

    fn read_at(&self, played_bpm: f32) -> f32 {
        self.read_over(played_bpm, SECONDS_PLAYED)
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
    let wrong: Vec<(f32, f32)> = played_tempos().map(|bpm| (bpm, groove.read_at(bpm))).filter(|&(bpm, read)| reading(read, bpm) == Reading::Wrong).collect();
    assert!(wrong.is_empty(), "{}: (played, read) {wrong:?}", groove.name);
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

fn off_by_a_third_or_a_quarter(read: f32, played: f32) -> bool {
    [2.0 / 3.0, 0.75, 4.0 / 3.0, 1.5].iter().any(|ratio| (read / played - ratio).abs() <= BPM_WITHIN_SHARE * ratio)
}

#[test]
fn a_short_rock_loop_never_reads_a_third_or_a_quarter_off_its_tempo() {
    for groove in [rock(), busy_rock()] {
        let off: Vec<(f32, f32)> = played_tempos().map(|bpm| (bpm, groove.read_over(bpm, SECONDS_OF_A_SHORT_LOOP))).filter(|&(bpm, read)| off_by_a_third_or_a_quarter(read, bpm)).collect();
        assert!(off.is_empty(), "{} over {SECONDS_OF_A_SHORT_LOOP} s: (played, read) {off:?}", groove.name);
    }
}

fn median(mut took: Vec<Duration>) -> Duration {
    took.sort();
    took[took.len() / 2]
}

#[test]
#[ignore = "prints the table of readings and the time a song-long example takes, for the plan: run with --run-ignored only --no-capture"]
fn the_table_of_grooves() {
    for groove in grooves() {
        let marked = played_tempos().map(|bpm| {
            let read = groove.read_at(bpm);
            let mark = match reading(read, bpm) {
                Reading::Played => "",
                Reading::HalfOrDouble => "~",
                Reading::Wrong => "!",
            };
            format!(" {bpm:.0}:{read:.0}{mark}")
        });
        println!("{:<18}{}", groove.name, marked.collect::<String>());
    }
    for groove in grooves() {
        let marked = played_tempos().map(|bpm| {
            let read = groove.read_over(bpm, SECONDS_OF_A_SHORT_LOOP);
            let mark = match reading(read, bpm) {
                Reading::Played => "",
                Reading::HalfOrDouble => "~",
                Reading::Wrong => "!",
            };
            format!(" {bpm:.0}:{read:.0}{mark}")
        });
        println!("{:<10} {SECONDS_OF_A_SHORT_LOOP} s{}", groove.name, marked.collect::<String>());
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
