use std::f32::consts::{PI, SQRT_2};

use crate::dial::Dial;
use crate::effect::Effect;
use crate::gains::{flushed, glided, level_glide};
use crate::hundredths::{hundredths_at, in_hundredths};
use crate::stereo::Stereo;

pub const LEAST_CUTOFF_HZ: f32 = 20.0;
pub const MOST_CUTOFF_HZ: f32 = 20_000.0;
const HIGHEST_SHARE_OF_THE_RATE: f32 = 0.45;
const FLAT_DAMPING: f32 = SQRT_2;
const SHARPEST_DAMPING: f32 = 0.125;
const MODE_AT: usize = 0;
const RESONANCE_AT: usize = 1;
const CUTOFF_AT: usize = 2;
const STATE_BYTES: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterMode {
    LowPass = 0,
    BandPass = 1,
    HighPass = 2,
}

impl FilterMode {
    pub const ALL: [FilterMode; 3] = [FilterMode::LowPass, FilterMode::BandPass, FilterMode::HighPass];

    pub fn at(index: usize) -> Option<FilterMode> {
        FilterMode::ALL.get(index).copied()
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            FilterMode::LowPass => "Low-pass",
            FilterMode::BandPass => "Band-pass",
            FilterMode::HighPass => "High-pass",
        }
    }

    pub fn fully_open_hz(self) -> f32 {
        match self {
            FilterMode::LowPass => MOST_CUTOFF_HZ,
            FilterMode::BandPass => (LEAST_CUTOFF_HZ * MOST_CUTOFF_HZ).sqrt(),
            FilterMode::HighPass => LEAST_CUTOFF_HZ,
        }
    }

    fn mix(self) -> Mix {
        match self {
            FilterMode::LowPass => Mix { input: 0.0, band: 0.0, band_damped: 0.0, low: 1.0 },
            FilterMode::BandPass => Mix { input: 0.0, band: 1.0, band_damped: 0.0, low: 0.0 },
            FilterMode::HighPass => Mix { input: 1.0, band: 0.0, band_damped: -1.0, low: -1.0 },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FilterSetting {
    pub mode: FilterMode,
    pub cutoff_hz: f32,
    pub resonance: f32,
}

impl FilterSetting {
    pub const AS_ADDED: FilterSetting = FilterSetting { mode: FilterMode::LowPass, cutoff_hz: MOST_CUTOFF_HZ, resonance: 0.0 };

    pub fn from_state(state: &[u8]) -> FilterSetting {
        let mode = state.get(MODE_AT).and_then(|&byte| FilterMode::at(usize::from(byte))).unwrap_or(FilterSetting::AS_ADDED.mode);
        let resonance = hundredths_at(state, RESONANCE_AT).unwrap_or(FilterSetting::AS_ADDED.resonance);
        let cutoff_hz = cutoff_in(state).unwrap_or_else(|| mode.fully_open_hz());
        FilterSetting { mode, cutoff_hz, resonance }
    }

    pub fn state(self) -> [u8; STATE_BYTES] {
        let [a, b, c, d] = cutoff_kept_within_range(self.cutoff_hz).to_le_bytes();
        [self.mode.index() as u8, in_hundredths(self.resonance), a, b, c, d]
    }

    pub fn switched_to(self, mode: FilterMode) -> FilterSetting {
        let cutoff_hz = if self.cutoff_hz == self.mode.fully_open_hz() { mode.fully_open_hz() } else { self.cutoff_hz };
        FilterSetting { mode, cutoff_hz, ..self }
    }

    fn shape(self) -> Shape {
        Shape { octaves: cutoff_kept_within_range(self.cutoff_hz).log2(), damping: damping_at(self.resonance), mix: self.mode.mix() }
    }

    fn on_the_dial(self) -> [f32; 3] {
        [self.mode.index() as f32, self.cutoff_hz, self.resonance]
    }

    fn off_the_dial([mode, cutoff_hz, resonance]: [f32; 3]) -> FilterSetting {
        FilterSetting { mode: FilterMode::at(mode as usize).unwrap_or(FilterSetting::AS_ADDED.mode), cutoff_hz, resonance }
    }
}

fn cutoff_in(state: &[u8]) -> Option<f32> {
    let bytes: [u8; 4] = state.get(CUTOFF_AT..STATE_BYTES)?.try_into().ok()?;
    Some(f32::from_le_bytes(bytes)).filter(|hz| (LEAST_CUTOFF_HZ..=MOST_CUTOFF_HZ).contains(hz))
}

fn cutoff_kept_within_range(hz: f32) -> f32 {
    if hz.is_nan() { MOST_CUTOFF_HZ } else { hz.clamp(LEAST_CUTOFF_HZ, MOST_CUTOFF_HZ) }
}

fn damping_at(resonance: f32) -> f32 {
    FLAT_DAMPING * (SHARPEST_DAMPING / FLAT_DAMPING).powf(resonance.clamp(0.0, 1.0))
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Mix {
    input: f32,
    band: f32,
    band_damped: f32,
    low: f32,
}

impl Mix {
    fn glided_to(self, aim: Mix, glide: f32) -> Mix {
        Mix {
            input: glided(self.input, aim.input, glide),
            band: glided(self.band, aim.band, glide),
            band_damped: glided(self.band_damped, aim.band_damped, glide),
            low: glided(self.low, aim.low, glide),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Shape {
    octaves: f32,
    damping: f32,
    mix: Mix,
}

impl Shape {
    fn glided_to(self, aim: Shape, glide: f32) -> Shape {
        Shape { octaves: glided(self.octaves, aim.octaves, glide), damping: glided(self.damping, aim.damping, glide), mix: self.mix.glided_to(aim.mix, glide) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Coefficients {
    a1: f32,
    a2: f32,
    a3: f32,
    input: f32,
    band: f32,
    low: f32,
}

impl Coefficients {
    fn of(shape: Shape, sample_rate: f32) -> Coefficients {
        let hz = shape.octaves.exp2().min(sample_rate * HIGHEST_SHARE_OF_THE_RATE);
        let g = (PI * hz / sample_rate).tan();
        let k = shape.damping;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        Coefficients { a1, a2, a3: g * a2, input: shape.mix.input, band: shape.mix.band + shape.mix.band_damped * k, low: shape.mix.low }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Integrators {
    band: f32,
    low: f32,
}

fn stepped(held: Integrators, input: f32, at: &Coefficients) -> (Integrators, f32) {
    let input = if input.is_finite() { input } else { 0.0 };
    let toward_low = input - held.low;
    let band = at.a1 * held.band + at.a2 * toward_low;
    let low = held.low + at.a2 * held.band + at.a3 * toward_low;
    let next = Integrators { band: flushed(2.0 * band - held.band), low: flushed(2.0 * low - held.low) };
    (next, at.input * input + at.band * band + at.low * low)
}

#[derive(Debug, Clone)]
pub struct FilterDial(Dial<3>);

impl FilterDial {
    fn at(setting: FilterSetting) -> FilterDial {
        FilterDial(Dial::at(setting.on_the_dial()))
    }

    pub fn turn_to(&self, setting: FilterSetting) {
        self.0.turn_to(setting.on_the_dial());
    }

    pub fn setting(&self) -> FilterSetting {
        FilterSetting::off_the_dial(self.0.read())
    }
}

pub struct Filter {
    left: Integrators,
    right: Integrators,
    now: Shape,
    at: Coefficients,
    aim: FilterDial,
    sample_rate: f32,
    glide: f32,
}

impl Filter {
    pub fn from_state(sample_rate: u32, state: &[u8]) -> Filter {
        Filter::at(sample_rate, FilterSetting::from_state(state))
    }

    pub fn at(sample_rate: u32, setting: FilterSetting) -> Filter {
        let now = setting.shape();
        Filter {
            left: Integrators::default(),
            right: Integrators::default(),
            now,
            at: Coefficients::of(now, sample_rate as f32),
            aim: FilterDial::at(setting),
            sample_rate: sample_rate as f32,
            glide: level_glide(sample_rate),
        }
    }

    pub fn dial(&self) -> FilterDial {
        self.aim.clone()
    }

    fn glided_toward(&mut self, aim: Shape) {
        let next = self.now.glided_to(aim, self.glide);
        if next != self.now {
            self.now = next;
            self.at = Coefficients::of(next, self.sample_rate);
        }
    }

    fn next(&mut self, frame: Stereo, aim: Shape) -> Stereo {
        self.glided_toward(aim);
        let (left, heard_left) = stepped(self.left, frame.left, &self.at);
        let (right, heard_right) = stepped(self.right, frame.right, &self.at);
        (self.left, self.right) = (left, right);
        Stereo { left: heard_left, right: heard_right }
    }
}

impl Effect for Filter {
    fn process(&mut self, audio: &mut [Stereo]) {
        let aim = self.aim.setting().shape();
        for frame in audio {
            *frame = self.next(*frame, aim);
        }
    }

    fn reset(&mut self) {
        self.left = Integrators::default();
        self.right = Integrators::default();
        self.now = self.aim.setting().shape();
        self.at = Coefficients::of(self.now, self.sample_rate);
    }

    fn latency_frames(&self) -> u32 {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn bytes(mode: u8, resonance: u8, cutoff_hz: f32) -> Vec<u8> {
        [vec![mode, resonance], cutoff_hz.to_le_bytes().to_vec()].concat()
    }

    #[test]
    fn its_state_bytes_are_mode_resonance_and_the_cutoff_in_hz_and_read_back_as_written() {
        let setting = FilterSetting { mode: FilterMode::HighPass, cutoff_hz: 400.0, resonance: 0.37 };
        assert_eq!(setting.state().to_vec(), bytes(2, 37, 400.0));
        assert_eq!(FilterSetting::from_state(&setting.state()), setting);
    }

    #[test]
    fn empty_state_bytes_read_as_a_low_pass_fully_open_with_no_resonance() {
        assert_eq!(FilterSetting::from_state(&[]), FilterSetting::AS_ADDED);
        assert_eq!(FilterSetting::AS_ADDED, FilterSetting { mode: FilterMode::LowPass, cutoff_hz: 20_000.0, resonance: 0.0 });
    }

    #[test]
    fn a_bad_byte_takes_its_default_and_a_bad_cutoff_is_fully_open_for_the_mode() {
        assert_eq!(FilterSetting::from_state(&bytes(9, 200, 400.0)), FilterSetting { mode: FilterMode::LowPass, cutoff_hz: 400.0, resonance: 0.0 });
        assert_eq!(FilterSetting::from_state(&bytes(2, 50, f32::NAN)).cutoff_hz, 20.0);
        assert_eq!(FilterSetting::from_state(&bytes(0, 50, 5.0)).cutoff_hz, 20_000.0);
        assert_eq!(FilterSetting::from_state(&bytes(1, 50, f32::INFINITY)).cutoff_hz, FilterMode::BandPass.fully_open_hz());
        assert_eq!(FilterSetting::from_state(&[2, 50, 1]).cutoff_hz, 20.0, "a cutoff cut short");
    }

    #[test]
    fn bytes_after_the_sixth_are_left_for_later_settings() {
        let read = FilterSetting::from_state(&[bytes(1, 10, 1000.0), vec![7, 7]].concat());
        assert_eq!(read, FilterSetting { mode: FilterMode::BandPass, cutoff_hz: 1000.0, resonance: 0.1 });
    }

    #[test]
    fn a_setting_out_of_range_is_kept_within_it_when_written() {
        let wild = FilterSetting { mode: FilterMode::LowPass, cutoff_hz: 90_000.0, resonance: 3.0 };
        assert_eq!(FilterSetting::from_state(&wild.state()), FilterSetting { mode: FilterMode::LowPass, cutoff_hz: 20_000.0, resonance: 1.0 });
    }

    #[test]
    fn switching_mode_keeps_a_cutoff_that_was_turned_and_moves_one_left_fully_open_to_the_new_modes_open_end() {
        let open = FilterSetting::AS_ADDED;
        assert_eq!(open.switched_to(FilterMode::HighPass), FilterSetting { mode: FilterMode::HighPass, cutoff_hz: 20.0, resonance: 0.0 });
        let turned = FilterSetting { mode: FilterMode::LowPass, cutoff_hz: 400.0, resonance: 0.3 };
        assert_eq!(turned.switched_to(FilterMode::BandPass), FilterSetting { mode: FilterMode::BandPass, ..turned });
    }

    #[test]
    fn each_mode_has_a_name_and_its_place_among_all_of_them() {
        assert_eq!(FilterMode::ALL.map(FilterMode::name), ["Low-pass", "Band-pass", "High-pass"]);
        assert_eq!(FilterMode::ALL.map(FilterMode::index), [0, 1, 2]);
    }

    #[test]
    fn no_resonance_is_flat_and_full_resonance_is_sharp_but_still_damped() {
        assert_eq!(damping_at(0.0), SQRT_2);
        assert!((damping_at(1.0) - 0.125).abs() < 1e-6);
        assert!(damping_at(0.5) < damping_at(0.25) && damping_at(1.0) > 0.0);
    }

    #[test]
    fn the_dial_carries_the_whole_setting() {
        let filter = Filter::at(RATE, FilterSetting::AS_ADDED);
        let turned = FilterSetting { mode: FilterMode::BandPass, cutoff_hz: 432.0, resonance: 0.5 };
        filter.dial().turn_to(turned);
        assert_eq!(filter.dial().setting(), turned);
    }

    #[test]
    fn a_reset_forgets_what_rang_and_jumps_to_the_aim() {
        let mut filter = Filter::at(RATE, FilterSetting { mode: FilterMode::LowPass, cutoff_hz: 200.0, resonance: 1.0 });
        let mut ringing = [Stereo::centred(1.0); 64];
        filter.process(&mut ringing);
        filter.reset();
        let mut silence = [Stereo::SILENCE; 64];
        filter.process(&mut silence);
        assert_eq!(silence, [Stereo::SILENCE; 64]);
    }

    #[test]
    fn a_sample_that_is_not_a_number_is_heard_as_silence_and_leaves_the_filter_sound() {
        let mut filter = Filter::at(RATE, FilterSetting { mode: FilterMode::BandPass, cutoff_hz: 1000.0, resonance: 0.5 });
        let mut audio = [Stereo { left: f32::NAN, right: f32::INFINITY }, Stereo::centred(0.5), Stereo::centred(-0.5)];
        filter.process(&mut audio);
        assert!(audio.iter().all(|frame| frame.left.is_finite() && frame.right.is_finite()), "{audio:?}");
    }
}
