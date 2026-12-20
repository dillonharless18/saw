use saw_core::Key;
use saw_engine::{MeasuredKey, measure_key};

const RATES: [u32; 3] = [22_050, 44_100, 48_000];
const RATE: u32 = 44_100;
const NOTE_SECONDS: f32 = 0.5;
const STRONG: f32 = 0.6;
const WEAK: f32 = 0.3;
const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Mode {
    Major,
    Minor,
}

impl Mode {
    fn id(self) -> &'static str {
        match self {
            Mode::Major => "major",
            Mode::Minor => "minor",
        }
    }

    fn third(self) -> u8 {
        match self {
            Mode::Major => 4,
            Mode::Minor => 3,
        }
    }

    fn sixth(self) -> u8 {
        match self {
            Mode::Major => 9,
            Mode::Minor => 8,
        }
    }

    fn relative_root(self, root: u8) -> u8 {
        match self {
            Mode::Major => (root + 9) % 12,
            Mode::Minor => (root + 3) % 12,
        }
    }

    fn other(self) -> Mode {
        match self {
            Mode::Major => Mode::Minor,
            Mode::Minor => Mode::Major,
        }
    }
}

fn key(root: u8, mode: Mode) -> Key {
    Key::new(root, mode.id()).unwrap()
}

fn every_key() -> impl Iterator<Item = (u8, Mode)> {
    (0..12).flat_map(|root| [(root, Mode::Major), (root, Mode::Minor)])
}

fn named(root: u8, mode: Mode) -> String {
    format!("{} {}", NOTE_NAMES[root as usize], mode.id())
}

fn hz(midi: u8, cents_off: f32) -> f32 {
    440.0 * 2f32.powf((midi as f32 + cents_off / 100.0 - 69.0) / 12.0)
}

fn tone(midi: u8, cents_off: f32, t: f32) -> f32 {
    let fade = (t / 0.01).min(1.0) * (-t / 0.8).exp();
    (1..=4)
        .map(|h| (std::f32::consts::TAU * hz(midi, cents_off) * h as f32 * t).sin() / h as f32)
        .sum::<f32>()
        * fade
}

fn played(moments: &[Vec<u8>], rate: u32) -> Vec<f32> {
    played_tuned(moments, rate, 0.0)
}

fn played_tuned(moments: &[Vec<u8>], rate: u32, cents_off: f32) -> Vec<f32> {
    let per_note = (NOTE_SECONDS * rate as f32) as usize;
    moments
        .iter()
        .flat_map(|notes| {
            (0..per_note).map(move |n| {
                let t = n as f32 / rate as f32;
                notes
                    .iter()
                    .map(|&midi| tone(midi, cents_off, t))
                    .sum::<f32>()
                    * 0.15
            })
        })
        .collect()
}

fn triad(root: u8, third: u8) -> Vec<u8> {
    vec![root + 36, root + 48, root + 48 + third, root + 55]
}

fn cadence(root: u8, mode: Mode) -> Vec<Vec<u8>> {
    let tonic = triad(root, mode.third());
    let subdominant = triad(root + 5, mode.third());
    let dominant = triad(root + 7, 4);
    vec![tonic.clone(), subdominant, dominant, tonic.clone(), tonic]
}

fn scale_over_a_drone(root: u8, mode: Mode) -> Vec<Vec<u8>> {
    let steps = [0, 2, mode.third(), 5, 7, mode.sixth(), 11, 12];
    let up_and_down = steps.iter().chain(steps.iter().rev().skip(1));
    up_and_down
        .map(|&step| vec![root + 36, root + 60 + step])
        .collect()
}

fn assert_reads(measured: Option<MeasuredKey>, root: u8, mode: Mode, what: &str) {
    let measured = measured.unwrap_or_else(|| panic!("{what} in {}: no key", named(root, mode)));
    assert_eq!(
        measured.key,
        key(root, mode),
        "{what} in {}: read {:?} at {}",
        named(root, mode),
        measured.key,
        measured.strength
    );
    assert_eq!(
        measured.relative,
        key(mode.relative_root(root), mode.other()),
        "{what} in {}",
        named(root, mode)
    );
    assert!(
        measured.strength >= STRONG,
        "{what} in {}: strength {}",
        named(root, mode),
        measured.strength
    );
    assert!(
        measured.relative_strength < measured.strength,
        "{what} in {}: relative {} against {}",
        named(root, mode),
        measured.relative_strength,
        measured.strength
    );
}

#[test]
fn a_cadence_reads_its_key_with_the_relative_as_the_alternative_in_all_24_keys() {
    for (root, mode) in every_key() {
        assert_reads(
            measure_key(&played(&cadence(root, mode), RATE), RATE),
            root,
            mode,
            "a cadence",
        );
    }
}

#[test]
fn a_scale_over_a_tonic_drone_reads_its_key_in_all_24_keys() {
    for (root, mode) in every_key() {
        assert_reads(
            measure_key(&played(&scale_over_a_drone(root, mode), RATE), RATE),
            root,
            mode,
            "a scale",
        );
    }
}

#[test]
fn a_cadence_reads_its_key_at_every_rate_in_all_24_keys() {
    for rate in RATES {
        for (root, mode) in every_key() {
            assert_reads(
                measure_key(&played(&cadence(root, mode), rate), rate),
                root,
                mode,
                &format!("at {rate}"),
            );
        }
    }
}

#[test]
fn a_natural_minor_scale_reads_its_key_or_offers_it_as_the_relative() {
    for root in 0..12 {
        let steps = [0, 2, 3, 5, 7, 8, 10, 12];
        let up_and_down: Vec<Vec<u8>> = steps
            .iter()
            .chain(steps.iter().rev().skip(1))
            .map(|&step| vec![root + 36, root + 60 + step])
            .collect();
        let measured = measure_key(&played(&up_and_down, RATE), RATE).unwrap();
        let minor = key(root, Mode::Minor);
        assert!(
            measured.key == minor || measured.relative == minor,
            "{}: read {:?} with {:?}",
            named(root, Mode::Minor),
            measured.key,
            measured.relative
        );
    }
}

#[test]
fn music_tuned_up_to_45_cents_off_a440_still_reads_its_key() {
    for cents_off in [-45.0, 45.0] {
        for (root, mode) in every_key() {
            let samples = played_tuned(&cadence(root, mode), RATE, cents_off);
            assert_reads(
                measure_key(&samples, RATE),
                root,
                mode,
                &format!("{cents_off} cents off"),
            );
        }
    }
}

#[test]
fn every_note_at_once_reads_as_a_weak_key() {
    let all_twelve: Vec<u8> = (60..72).collect();
    let measured = measure_key(&played(&[all_twelve.clone(), all_twelve], RATE), RATE).unwrap();
    assert!(measured.strength < WEAK, "strength {}", measured.strength);
}

#[test]
fn silence_and_audio_too_short_to_hear_have_no_key() {
    assert_eq!(measure_key(&vec![0.0; RATE as usize * 3], RATE), None);
    assert_eq!(measure_key(&played(&[vec![60]], RATE)[..100], RATE), None);
    assert_eq!(measure_key(&[], RATE), None);
}

#[test]
fn noise_far_below_hearing_has_no_key() {
    let mut seed = 1u32;
    let faint: Vec<f32> = (0..RATE * 3)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((seed >> 8) as f32 / (1 << 23) as f32 - 1.0) * 1e-6
        })
        .collect();
    assert_eq!(measure_key(&faint, RATE), None);
}

#[test]
fn a_rate_too_low_to_hold_a_frame_has_no_key() {
    let samples = played(&cadence(0, Mode::Major), RATE);
    for rate in [0, 1, 5] {
        assert_eq!(measure_key(&samples, rate), None, "at {rate}");
    }
}
