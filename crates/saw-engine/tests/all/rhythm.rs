use saw_core::Grid;
use saw_engine::{Rhythm, Swing, rhythm};

const RATE: u32 = 44_100;
const RATES: [u32; 3] = [22_050, 44_100, 48_000];
const SECONDS: f32 = 14.0;
const LEAD_IN_SECONDS: f32 = 0.31;
const BPM_WITHIN: f32 = 0.01;
const BEAT_WITHIN_SECONDS: f32 = 0.012;
const PERCENT_WITHIN: f32 = 2.5;

struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1 << 23) as f32 - 1.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Sound {
    Kick,
    Click,
    Hat,
}

impl Sound {
    fn seconds(self) -> f32 {
        match self {
            Sound::Kick => 0.15,
            Sound::Click => 0.02,
            Sound::Hat => 0.04,
        }
    }

    fn sample(self, t: f32, noise: &mut Noise) -> f32 {
        match self {
            Sound::Kick => 0.8 * (-t / 0.04).exp() * (std::f32::consts::TAU * (50.0 + 80.0 * (-t / 0.01).exp()) * t).sin(),
            Sound::Click => 0.5 * (-t / 0.004).exp() * (std::f32::consts::TAU * 1_500.0 * t).sin(),
            Sound::Hat => 0.2 * (-t / 0.01).exp() * noise.next(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum OffBeats {
    None,
    Eighths(f32),
    Sixteenths(f32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Track {
    bpm: f32,
    off_beats: OffBeats,
    kick_every: usize,
    rate: u32,
}

impl Track {
    fn clicks(bpm: f32) -> Self {
        Self { bpm, off_beats: OffBeats::None, kick_every: 1, rate: RATE }
    }

    fn swung(bpm: f32, off_beats: OffBeats) -> Self {
        Self { bpm, off_beats, kick_every: 1, rate: RATE }
    }

    fn at(self, rate: u32) -> Self {
        Self { rate, ..self }
    }

    fn beat_seconds(&self) -> f32 {
        60.0 / self.bpm
    }

    fn beats(&self) -> Vec<f32> {
        (0..).map(|n| LEAD_IN_SECONDS + n as f32 * self.beat_seconds()).take_while(|&at| at < SECONDS - 0.2).collect()
    }

    fn off_beat_fractions(&self) -> Vec<f32> {
        match self.off_beats {
            OffBeats::None => vec![],
            OffBeats::Eighths(percent) => vec![percent / 100.0],
            OffBeats::Sixteenths(percent) => vec![percent / 200.0, 0.5, 0.5 + percent / 200.0],
        }
    }

    fn hits(&self) -> Vec<(f32, Sound)> {
        self.beats()
            .into_iter()
            .enumerate()
            .flat_map(|(n, at)| {
                let on_the_beat = if n % self.kick_every == 0 { vec![(at, Sound::Kick), (at, Sound::Click)] } else { vec![(at, Sound::Click)] };
                let off = self.off_beat_fractions().into_iter().map(move |fraction| (at + fraction * self.beat_seconds(), Sound::Hat));
                on_the_beat.into_iter().chain(off)
            })
            .collect()
    }

    fn samples(&self) -> Vec<f32> {
        let rate = self.rate as f32;
        let mut samples = vec![0.0; (SECONDS * rate) as usize];
        let mut noise = Noise(7);
        for (at, sound) in self.hits() {
            let start = (at * rate).round() as usize;
            let length = (sound.seconds() * rate) as usize;
            for (n, sample) in samples.iter_mut().skip(start).take(length).enumerate() {
                *sample += sound.sample(n as f32 / rate, &mut noise);
            }
        }
        samples
    }

    fn measured(&self) -> Rhythm {
        rhythm(&self.samples(), self.rate).unwrap_or_else(|| panic!("no rhythm read from {self:?}"))
    }
}

fn assert_bpm(read: f32, bpm: f32, what: &str) {
    assert!((read - bpm).abs() <= bpm * BPM_WITHIN, "{what}: read {read} bpm, played {bpm}");
}

fn assert_swing(read: Option<Swing>, step: Grid, percent: f32, what: &str) {
    let swing = read.unwrap_or_else(|| panic!("{what}: no swing read"));
    assert_eq!(swing.step, step, "{what}: {swing:?}");
    assert!((swing.percent - percent).abs() <= PERCENT_WITHIN, "{what}: read {swing:?}, played {percent}");
}

#[test]
fn a_click_track_reads_at_the_tempo_played() {
    for rate in RATES {
        for bpm in [70.0, 84.0, 98.0, 120.0, 133.0, 150.0, 162.0] {
            assert_bpm(Track::clicks(bpm).at(rate).measured().bpm, bpm, &format!("clicks at {bpm}, {rate} Hz"));
        }
    }
}

#[test]
fn a_tempo_between_whole_numbers_reads_between_them() {
    let read = Track::clicks(127.5).measured().bpm;
    assert!((read - 127.5).abs() <= 0.3, "read {read}");
}

#[test]
fn the_beat_grid_lands_on_the_beats_played() {
    let tracks = RATES.into_iter().flat_map(|rate| [Track::clicks(96.0).at(rate), Track::swung(124.0, OffBeats::Eighths(62.0)).at(rate)]);
    for track in tracks {
        let played = track.beats();
        let read = track.measured().beats;
        assert!(read.len().abs_diff(played.len()) <= 1, "{track:?}: {} beats read, {} played", read.len(), played.len());
        for at in &read {
            let nearest = played.iter().map(|p| (p - at).abs()).fold(f32::MAX, f32::min);
            assert!(nearest <= BEAT_WITHIN_SECONDS, "{track:?}: a beat read at {at}s is {nearest}s from any played");
        }
    }
}

#[test]
fn the_other_tempos_are_the_half_and_the_double() {
    let read = Track::clicks(120.0).measured();
    let mut others = read.other_tempos;
    others.sort_by(f32::total_cmp);
    assert_bpm(others[0], 60.0, "the half");
    assert_bpm(others[1], 240.0, "the double");
}

#[test]
fn clicks_faster_than_the_preference_reaches_read_at_half_with_the_played_tempo_first_among_the_others() {
    let read = Track::clicks(174.0).measured();
    assert_bpm(read.bpm, 87.0, "the half");
    assert_bpm(read.other_tempos[0], 174.0, "the played tempo, first of the others");
}

#[test]
fn a_kick_on_one_and_three_does_not_halve_the_tempo() {
    let trap = Track { kick_every: 2, ..Track::clicks(128.0) };
    let read = trap.measured();
    assert_bpm(read.bpm, 128.0, "the beat");
    assert_bpm(read.other_tempos[0], 64.0, "the half, first of the others");
}

#[test]
fn straight_eighths_read_as_fifty_percent() {
    for bpm in [90.0, 120.0] {
        assert_swing(Track::swung(bpm, OffBeats::Eighths(50.0)).measured().swing, Grid::Eighth, 50.0, &format!("{bpm}"));
    }
}

#[test]
fn swung_eighths_read_at_their_percent() {
    for bpm in [88.0, 112.0, 136.0] {
        for percent in [56.0, 62.0, 67.0, 75.0] {
            let track = Track::swung(bpm, OffBeats::Eighths(percent));
            let read = track.measured();
            assert_bpm(read.bpm, bpm, &format!("{track:?}"));
            assert_swing(read.swing, Grid::Eighth, percent, &format!("{track:?}"));
        }
    }
}

#[test]
fn swung_sixteenths_read_at_their_percent() {
    for bpm in [84.0, 100.0] {
        for percent in [50.0, 58.0, 66.0, 72.0] {
            let track = Track::swung(bpm, OffBeats::Sixteenths(percent));
            let read = track.measured();
            assert_bpm(read.bpm, bpm, &format!("{track:?}"));
            assert_swing(read.swing, Grid::Sixteenth, percent, &format!("{track:?}"));
        }
    }
}

#[test]
fn a_loosely_played_track_over_hiss_still_reads() {
    let track = Track::swung(104.0, OffBeats::Eighths(64.0));
    let mut noise = Noise(11);
    let loose: Vec<f32> = track.samples().into_iter().map(|sample| sample + 0.01 * noise.next()).collect();
    let mut nudged = vec![0.0; loose.len()];
    let nudge_most = (0.006 * RATE as f32) as usize;
    let beat = (track.beat_seconds() * RATE as f32) as usize;
    for (n, chunk) in loose.chunks(beat / 2).enumerate() {
        let nudge = (n * 7_919) % (2 * nudge_most + 1);
        let start = (n * (beat / 2) + nudge).saturating_sub(nudge_most);
        for (k, sample) in chunk.iter().enumerate() {
            if let Some(slot) = nudged.get_mut(start + k) {
                *slot += sample;
            }
        }
    }
    let read = rhythm(&nudged, RATE).expect("a rhythm");
    assert_bpm(read.bpm, 104.0, "loose");
    assert_swing(read.swing, Grid::Eighth, 64.0, "loose");
}

#[test]
fn nothing_between_the_beats_reads_no_swing() {
    assert_eq!(Track::clicks(110.0).measured().swing, None);
}

#[test]
fn silence_and_a_single_hit_read_no_rhythm() {
    let silence = vec![0.0; (SECONDS * RATE as f32) as usize];
    assert_eq!(rhythm(&silence, RATE), None);
    let mut one_hit = silence.clone();
    let mut noise = Noise(3);
    for (n, sample) in one_hit.iter_mut().skip(RATE as usize).take(2_000).enumerate() {
        *sample = Sound::Kick.sample(n as f32 / RATE as f32, &mut noise);
    }
    assert_eq!(rhythm(&one_hit, RATE), None);
}

#[test]
fn no_samples_or_fewer_than_one_frame_read_no_rhythm() {
    assert_eq!(rhythm(&[], RATE), None);
    assert_eq!(rhythm(&[0.5; 10], RATE), None);
}
