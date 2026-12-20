use saw_core::Key;

use crate::decibels::amplitude;
use crate::fft::fft;

const FRAME_SECONDS: f32 = 0.37;
const LOWEST_HZ: f32 = 100.0;
const HIGHEST_HZ: f32 = 2_100.0;
const A4_HZ: f32 = 440.0;
const A4_MIDI: f32 = 69.0;
const PITCH_CLASSES: usize = 12;
const SILENT: f32 = 1e-6;
const QUIETEST_HEARD_DB: f32 = -90.0;
const HANN_PEAK_GAIN: f32 = 0.5;
const MAJOR_PROFILE: Chroma = [
    6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88,
];
const MINOR_PROFILE: Chroma = [
    6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17,
];
const MINOR_ROOT_ABOVE_ITS_RELATIVE_MAJOR: u8 = 9;

type Chroma = [f32; PITCH_CLASSES];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeasuredKey {
    pub key: Key,
    pub strength: f32,
    pub relative: Key,
    pub relative_strength: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Major,
    Minor,
}

impl Mode {
    fn profile(self) -> &'static Chroma {
        match self {
            Mode::Major => &MAJOR_PROFILE,
            Mode::Minor => &MINOR_PROFILE,
        }
    }

    fn scale_id(self) -> &'static str {
        match self {
            Mode::Major => "major",
            Mode::Minor => "minor",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Candidate {
    root: u8,
    mode: Mode,
}

impl Candidate {
    fn all() -> impl Iterator<Item = Candidate> {
        (0..PITCH_CLASSES as u8)
            .flat_map(|root| [Mode::Major, Mode::Minor].map(|mode| Candidate { root, mode }))
    }

    fn relative(self) -> Candidate {
        match self.mode {
            Mode::Major => Candidate {
                root: shifted(self.root, MINOR_ROOT_ABOVE_ITS_RELATIVE_MAJOR),
                mode: Mode::Minor,
            },
            Mode::Minor => {
                let down = PITCH_CLASSES as u8 - MINOR_ROOT_ABOVE_ITS_RELATIVE_MAJOR;
                Candidate {
                    root: shifted(self.root, down),
                    mode: Mode::Major,
                }
            }
        }
    }

    fn key(self) -> Key {
        Key::new(self.root, self.mode.scale_id()).expect("a root below 12 and a scale SAW has")
    }

    fn fit(self, chroma: &Chroma) -> f32 {
        let profile = self.mode.profile();
        let rotated: Chroma = std::array::from_fn(|class| {
            profile[(class + PITCH_CLASSES - self.root as usize) % PITCH_CLASSES]
        });
        correlation(chroma, &rotated)
    }

    fn strength(self, chroma: &Chroma) -> f32 {
        let as_peaked_as_a_key = (spread(chroma) / spread_of_a_key()).min(1.0);
        self.fit(chroma) * as_peaked_as_a_key
    }
}

fn spread_of_a_key() -> f32 {
    spread(&MAJOR_PROFILE).max(spread(&MINOR_PROFILE))
}

fn shifted(root: u8, by: u8) -> u8 {
    (root + by) % PITCH_CLASSES as u8
}

pub fn measure_key(samples: &[f32], rate: u32) -> Option<MeasuredKey> {
    let spectrum = Spectrum::averaged_over(samples, rate)?;
    let chroma = spectrum.chroma(spectrum.tuning());
    let best = Candidate::all().max_by(|a, b| a.fit(&chroma).total_cmp(&b.fit(&chroma)))?;
    let relative = best.relative();
    Some(MeasuredKey {
        key: best.key(),
        strength: best.strength(&chroma),
        relative: relative.key(),
        relative_strength: relative.strength(&chroma),
    })
}

struct Spectrum {
    hz_per_bin: f32,
    magnitude: Vec<f32>,
}

impl Spectrum {
    fn averaged_over(samples: &[f32], rate: u32) -> Option<Spectrum> {
        let size = frame_size(rate);
        if size < 2 || samples.len() < size {
            return None;
        }
        let window = hann(size);
        let (mut re, mut im) = (vec![0.0; size], vec![0.0; size]);
        let mut magnitude = vec![0.0; size / 2 + 1];
        let starts = (0..samples.len() - size + 1).step_by(size / 2);
        let frames = starts.len() as f32;
        for start in starts {
            re.iter_mut()
                .zip(&samples[start..start + size])
                .zip(&window)
                .for_each(|((re, s), w)| *re = s * w);
            im.fill(0.0);
            fft(&mut re, &mut im);
            magnitude
                .iter_mut()
                .zip(re.iter().zip(&im))
                .for_each(|(sum, (re, im))| *sum += re.hypot(*im) / frames);
        }
        let spectrum = Spectrum {
            hz_per_bin: rate as f32 / size as f32,
            magnitude,
        };
        let quietest_heard = size as f32 / 2.0 * HANN_PEAK_GAIN * amplitude(QUIETEST_HEARD_DB);
        let heard = spectrum
            .heard()
            .any(|(_, magnitude)| magnitude > quietest_heard);
        heard.then_some(spectrum)
    }

    fn heard(&self) -> impl Iterator<Item = (f32, f32)> + '_ {
        self.magnitude
            .iter()
            .enumerate()
            .map(|(bin, &magnitude)| (bin as f32 * self.hz_per_bin, magnitude))
            .filter(|(hz, _)| (LOWEST_HZ..=HIGHEST_HZ).contains(hz))
    }

    fn tuning(&self) -> f32 {
        let (along, across) = self
            .heard()
            .fold((0.0, 0.0), |(along, across), (hz, magnitude)| {
                let turn = std::f32::consts::TAU * semitones_from_a4(hz);
                (
                    along + magnitude * turn.cos(),
                    across + magnitude * turn.sin(),
                )
            });
        across.atan2(along) / std::f32::consts::TAU
    }

    fn chroma(&self, tuning: f32) -> Chroma {
        let mut chroma = [0.0; PITCH_CLASSES];
        for (hz, magnitude) in self.heard() {
            chroma[pitch_class(semitones_from_a4(hz) - tuning)] += magnitude;
        }
        chroma
    }
}

fn frame_size(rate: u32) -> usize {
    let samples = FRAME_SECONDS * rate as f32;
    if samples < 1.0 {
        return 0;
    }
    let above = (samples as usize).next_power_of_two();
    let below = above / 2;
    if below > 0 && (samples / below as f32) < (above as f32 / samples) {
        below
    } else {
        above
    }
}

fn hann(size: usize) -> Vec<f32> {
    (0..size)
        .map(|n| 0.5 - 0.5 * (std::f32::consts::TAU * n as f32 / size as f32).cos())
        .collect()
}

fn semitones_from_a4(hz: f32) -> f32 {
    PITCH_CLASSES as f32 * (hz / A4_HZ).log2()
}

fn pitch_class(semitones_from_a4: f32) -> usize {
    (A4_MIDI + semitones_from_a4)
        .round()
        .rem_euclid(PITCH_CLASSES as f32) as usize
}

fn mean(chroma: &Chroma) -> f32 {
    chroma.iter().sum::<f32>() / PITCH_CLASSES as f32
}

fn spread(chroma: &Chroma) -> f32 {
    let mean = mean(chroma);
    let variance = chroma.iter().map(|c| (c - mean).powi(2)).sum::<f32>() / PITCH_CLASSES as f32;
    variance.sqrt() / mean
}

fn correlation(a: &Chroma, b: &Chroma) -> f32 {
    let (mean_a, mean_b) = (mean(a), mean(b));
    let (mut both, mut only_a, mut only_b) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        let (dx, dy) = (x - mean_a, y - mean_b);
        both += dx * dy;
        only_a += dx * dx;
        only_b += dy * dy;
    }
    let spread = (only_a * only_b).sqrt();
    if spread <= SILENT { 0.0 } else { both / spread }
}
