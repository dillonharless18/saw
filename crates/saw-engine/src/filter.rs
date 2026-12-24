use std::f32::consts::{PI, SQRT_2, TAU};

use saw_core::KnobScale;

use crate::dial::Dial;
use crate::effect::Effect;
use crate::gains::{flushed, glided, level_glide};
use crate::hundredths::{hundredths_at, in_hundredths};
use crate::knobs::Knobs;
use crate::stereo::Stereo;
use crate::transport::Transport;

pub const LEAST_CUTOFF_HZ: f32 = 20.0;
pub const MOST_CUTOFF_HZ: f32 = 20_000.0;
const HIGHEST_SHARE_OF_THE_RATE: f32 = 0.45;
const FLAT_DAMPING: f32 = SQRT_2;
const SHARPEST_DAMPING: f32 = 0.125;
const MODE_AT: usize = 0;
const RESONANCE_AT: usize = 1;
const CUTOFF_AT: usize = 2;
const CUTOFF_ENDS: usize = 6;
const WOBBLE_RATE_AT: usize = 6;
const WOBBLE_DEPTH_AT: usize = 7;
const WOBBLE_SHAPE_AT: usize = 8;
const STATE_BYTES: usize = 9;
const DEEPEST_WOBBLE_OCTAVES: f32 = 8.0;
const CUTOFF_KNOB: KnobScale = KnobScale::logarithmic(LEAST_CUTOFF_HZ, MOST_CUTOFF_HZ);
const FRACTION_KNOB: KnobScale = KnobScale::linear(0.0, 1.0);

fn chosen_at<T: Copy, const N: usize>(all: [T; N], position: f32) -> T {
    all[KnobScale::in_steps(0.0, (N - 1) as f32).units_at(position) as usize]
}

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WobbleRate {
    Off,
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    QuarterTriplet,
    EighthTriplet,
    SixteenthTriplet,
    DottedEighth,
}

impl WobbleRate {
    pub const ALL: [WobbleRate; 10] = [
        WobbleRate::Off,
        WobbleRate::Whole,
        WobbleRate::Half,
        WobbleRate::Quarter,
        WobbleRate::Eighth,
        WobbleRate::Sixteenth,
        WobbleRate::QuarterTriplet,
        WobbleRate::EighthTriplet,
        WobbleRate::SixteenthTriplet,
        WobbleRate::DottedEighth,
    ];

    pub fn at(index: usize) -> Option<WobbleRate> {
        WobbleRate::ALL.get(index).copied()
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            WobbleRate::Off => "Off",
            WobbleRate::Whole => "1/1",
            WobbleRate::Half => "1/2",
            WobbleRate::Quarter => "1/4",
            WobbleRate::Eighth => "1/8",
            WobbleRate::Sixteenth => "1/16",
            WobbleRate::QuarterTriplet => "1/4T",
            WobbleRate::EighthTriplet => "1/8T",
            WobbleRate::SixteenthTriplet => "1/16T",
            WobbleRate::DottedEighth => "1/8.",
        }
    }

    pub fn quarter_notes(self) -> Option<f64> {
        match self {
            WobbleRate::Off => None,
            WobbleRate::Whole => Some(4.0),
            WobbleRate::Half => Some(2.0),
            WobbleRate::Quarter => Some(1.0),
            WobbleRate::Eighth => Some(0.5),
            WobbleRate::Sixteenth => Some(0.25),
            WobbleRate::QuarterTriplet => Some(2.0 / 3.0),
            WobbleRate::EighthTriplet => Some(1.0 / 3.0),
            WobbleRate::SixteenthTriplet => Some(1.0 / 6.0),
            WobbleRate::DottedEighth => Some(0.75),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WobbleShape {
    Sine,
    Triangle,
    SawDown,
    Square,
}

impl WobbleShape {
    pub const ALL: [WobbleShape; 4] = [WobbleShape::Sine, WobbleShape::Triangle, WobbleShape::SawDown, WobbleShape::Square];

    pub fn at(index: usize) -> Option<WobbleShape> {
        WobbleShape::ALL.get(index).copied()
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            WobbleShape::Sine => "Sine",
            WobbleShape::Triangle => "Triangle",
            WobbleShape::SawDown => "Saw down",
            WobbleShape::Square => "Square",
        }
    }

    fn dip(self, phase: f32) -> f32 {
        match self {
            WobbleShape::Sine => (1.0 - (TAU * phase).cos()) / 2.0,
            WobbleShape::Triangle => 1.0 - (1.0 - 2.0 * phase).abs(),
            WobbleShape::SawDown => phase,
            WobbleShape::Square => {
                if phase < 0.5 {
                    0.0
                } else {
                    1.0
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wobble {
    pub rate: WobbleRate,
    pub depth: f32,
    pub shape: WobbleShape,
}

impl Wobble {
    pub const AS_ADDED: Wobble = Wobble { rate: WobbleRate::Off, depth: 0.5, shape: WobbleShape::Sine };

    fn from_state(state: &[u8]) -> Wobble {
        Wobble {
            rate: state.get(WOBBLE_RATE_AT).and_then(|&byte| WobbleRate::at(usize::from(byte))).unwrap_or(Wobble::AS_ADDED.rate),
            depth: hundredths_at(state, WOBBLE_DEPTH_AT).unwrap_or(Wobble::AS_ADDED.depth),
            shape: state.get(WOBBLE_SHAPE_AT).and_then(|&byte| WobbleShape::at(usize::from(byte))).unwrap_or(Wobble::AS_ADDED.shape),
        }
    }

    fn octaves_down(self, quarter_notes_into_the_bar: Option<f64>) -> f32 {
        match (self.rate.quarter_notes(), quarter_notes_into_the_bar) {
            (Some(length), Some(into_the_bar)) => self.depth.clamp(0.0, 1.0) * DEEPEST_WOBBLE_OCTAVES * self.shape.dip((into_the_bar / length).fract() as f32),
            _ => 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FilterSetting {
    pub mode: FilterMode,
    pub cutoff_hz: f32,
    pub resonance: f32,
    pub wobble: Wobble,
}

impl FilterSetting {
    pub const AS_ADDED: FilterSetting = FilterSetting { mode: FilterMode::LowPass, cutoff_hz: MOST_CUTOFF_HZ, resonance: 0.0, wobble: Wobble::AS_ADDED };

    pub fn from_state(state: &[u8]) -> FilterSetting {
        let mode = state.get(MODE_AT).and_then(|&byte| FilterMode::at(usize::from(byte))).unwrap_or(FilterSetting::AS_ADDED.mode);
        let resonance = hundredths_at(state, RESONANCE_AT).unwrap_or(FilterSetting::AS_ADDED.resonance);
        let cutoff_hz = cutoff_in(state).unwrap_or_else(|| mode.fully_open_hz());
        FilterSetting { mode, cutoff_hz, resonance, wobble: Wobble::from_state(state) }
    }

    pub fn state(self) -> [u8; STATE_BYTES] {
        let [a, b, c, d] = cutoff_kept_within_range(self.cutoff_hz).to_le_bytes();
        let wobble = self.wobble;
        [self.mode.index() as u8, in_hundredths(self.resonance), a, b, c, d, wobble.rate.index() as u8, in_hundredths(wobble.depth), wobble.shape.index() as u8]
    }

    pub fn with_knob_at(self, (control, position): (u32, f32)) -> FilterSetting {
        let wobble = self.wobble;
        match control {
            Filter::MODE => self.switched_to(chosen_at(FilterMode::ALL, position)),
            Filter::CUTOFF => FilterSetting { cutoff_hz: CUTOFF_KNOB.units_at(position), ..self },
            Filter::RESONANCE => FilterSetting { resonance: FRACTION_KNOB.units_at(position), ..self },
            Filter::WOBBLE_RATE => FilterSetting { wobble: Wobble { rate: chosen_at(WobbleRate::ALL, position), ..wobble }, ..self },
            Filter::WOBBLE_DEPTH => FilterSetting { wobble: Wobble { depth: FRACTION_KNOB.units_at(position), ..wobble }, ..self },
            Filter::WOBBLE_SHAPE => FilterSetting { wobble: Wobble { shape: chosen_at(WobbleShape::ALL, position), ..wobble }, ..self },
            _ => self,
        }
    }

    pub fn switched_to(self, mode: FilterMode) -> FilterSetting {
        let cutoff_hz = if self.cutoff_hz == self.mode.fully_open_hz() { mode.fully_open_hz() } else { self.cutoff_hz };
        FilterSetting { mode, cutoff_hz, ..self }
    }

    fn shape(self) -> Shape {
        Shape { octaves: cutoff_kept_within_range(self.cutoff_hz).log2(), damping: damping_at(self.resonance), mix: self.mode.mix() }
    }

    fn on_the_dial(self) -> [f32; 6] {
        let wobble = self.wobble;
        [self.mode.index() as f32, self.cutoff_hz, self.resonance, wobble.rate.index() as f32, wobble.depth, wobble.shape.index() as f32]
    }

    fn off_the_dial([mode, cutoff_hz, resonance, rate, depth, shape]: [f32; 6]) -> FilterSetting {
        let wobble = Wobble {
            rate: WobbleRate::at(rate as usize).unwrap_or(Wobble::AS_ADDED.rate),
            depth,
            shape: WobbleShape::at(shape as usize).unwrap_or(Wobble::AS_ADDED.shape),
        };
        FilterSetting { mode: FilterMode::at(mode as usize).unwrap_or(FilterSetting::AS_ADDED.mode), cutoff_hz, resonance, wobble }
    }
}

fn cutoff_in(state: &[u8]) -> Option<f32> {
    let bytes: [u8; 4] = state.get(CUTOFF_AT..CUTOFF_ENDS)?.try_into().ok()?;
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
    fn dipped_by(self, octaves: f32) -> Shape {
        Shape { octaves: (self.octaves - octaves).max(LEAST_CUTOFF_HZ.log2()), ..self }
    }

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
pub struct FilterDial(Dial<6>);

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
    told: Transport,
    frames_a_second: u32,
    sample_rate: f32,
    glide: f32,
    started: bool,
}

impl Filter {
    pub const MODE: u32 = 0;
    pub const CUTOFF: u32 = 1;
    pub const RESONANCE: u32 = 2;
    pub const WOBBLE_RATE: u32 = 3;
    pub const WOBBLE_DEPTH: u32 = 4;
    pub const WOBBLE_SHAPE: u32 = 5;
    pub const KNOBS: u32 = 6;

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
            told: Transport::STOPPED_AT_THE_START,
            frames_a_second: sample_rate,
            sample_rate: sample_rate as f32,
            glide: level_glide(sample_rate),
            started: false,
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

    fn starts_at(&mut self, aim: Shape) {
        if !self.started {
            self.now = aim;
            self.at = Coefficients::of(aim, self.sample_rate);
            self.started = true;
        }
    }

    fn dipped_at(&self, still: Shape, wobble: Wobble, at: usize) -> Shape {
        let into_the_bar = self.told.moved_by(at as i64).quarter_notes_into_the_bar(self.frames_a_second);
        still.dipped_by(wobble.octaves_down(into_the_bar))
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
    fn told(&mut self, now: Transport) {
        self.told = now;
    }

    fn process(&mut self, audio: &mut [Stereo]) {
        let setting = self.aim.setting();
        let still = setting.shape();
        for (at, frame) in audio.iter_mut().enumerate() {
            *frame = self.next(*frame, self.dipped_at(still, setting.wobble, at));
        }
        self.started = true;
    }

    fn process_following(&mut self, audio: &mut [Stereo], knobs: Knobs<'_>) {
        let knobs = knobs.of_the_first(Filter::KNOBS);
        if knobs.is_empty() {
            return self.process(audio);
        }
        let saved = self.aim.setting();
        for (at, frame) in audio.iter_mut().enumerate() {
            let setting = knobs.each_at(at).fold(saved, FilterSetting::with_knob_at);
            let aim = self.dipped_at(setting.shape(), setting.wobble, at);
            self.starts_at(aim);
            *frame = self.next(*frame, aim);
        }
    }

    fn reset(&mut self) {
        self.left = Integrators::default();
        self.right = Integrators::default();
        self.now = self.aim.setting().shape();
        self.at = Coefficients::of(self.now, self.sample_rate);
        self.started = false;
    }

    fn latency_frames(&self) -> u32 {
        0
    }
}

#[cfg(test)]
mod tests {
    use saw_core::{Automated, AutomationPoint, Curve, TrackId};

    use super::*;
    use crate::frame_curve::FrameCurve;
    use crate::knobs::KnobFrameCurve;
    use crate::stereo::bits_of;

    const RATE: u32 = 48_000;

    const STILL: Wobble = Wobble::AS_ADDED;

    fn bytes(mode: u8, resonance: u8, cutoff_hz: f32) -> Vec<u8> {
        [vec![mode, resonance], cutoff_hz.to_le_bytes().to_vec()].concat()
    }

    fn wobbling(rate: WobbleRate, depth: f32, shape: WobbleShape) -> Wobble {
        Wobble { rate, depth, shape }
    }

    #[test]
    fn its_state_bytes_are_mode_resonance_and_the_cutoff_in_hz_and_read_back_as_written() {
        let setting = FilterSetting { mode: FilterMode::HighPass, cutoff_hz: 400.0, resonance: 0.37, wobble: wobbling(WobbleRate::EighthTriplet, 0.7, WobbleShape::Square) };
        assert_eq!(setting.state().to_vec(), [bytes(2, 37, 400.0), vec![7, 70, 3]].concat());
        assert_eq!(FilterSetting::from_state(&setting.state()), setting);
    }

    #[test]
    fn empty_state_bytes_read_as_a_low_pass_fully_open_with_no_resonance() {
        assert_eq!(FilterSetting::from_state(&[]), FilterSetting::AS_ADDED);
        assert_eq!(FilterSetting::AS_ADDED, FilterSetting { mode: FilterMode::LowPass, cutoff_hz: 20_000.0, resonance: 0.0, wobble: STILL });
    }

    #[test]
    fn a_bad_byte_takes_its_default_and_a_bad_cutoff_is_fully_open_for_the_mode() {
        assert_eq!(FilterSetting::from_state(&bytes(9, 200, 400.0)), FilterSetting { mode: FilterMode::LowPass, cutoff_hz: 400.0, resonance: 0.0, wobble: STILL });
        assert_eq!(FilterSetting::from_state(&bytes(2, 50, f32::NAN)).cutoff_hz, 20.0);
        assert_eq!(FilterSetting::from_state(&bytes(0, 50, 5.0)).cutoff_hz, 20_000.0);
        assert_eq!(FilterSetting::from_state(&bytes(1, 50, f32::INFINITY)).cutoff_hz, FilterMode::BandPass.fully_open_hz());
        assert_eq!(FilterSetting::from_state(&[2, 50, 1]).cutoff_hz, 20.0, "a cutoff cut short");
    }

    #[test]
    fn a_filter_saved_before_it_could_wobble_reads_with_its_wobble_off_at_depth_50_as_a_sine() {
        let read = FilterSetting::from_state(&bytes(1, 10, 1000.0));
        assert_eq!(read, FilterSetting { mode: FilterMode::BandPass, cutoff_hz: 1000.0, resonance: 0.1, wobble: STILL });
        assert_eq!(STILL, wobbling(WobbleRate::Off, 0.5, WobbleShape::Sine));
    }

    #[test]
    fn a_bad_wobble_byte_takes_its_default_and_bytes_after_the_ninth_are_left_for_later_settings() {
        assert_eq!(FilterSetting::from_state(&[bytes(0, 0, 900.0), vec![10, 101, 4]].concat()).wobble, STILL);
        assert_eq!(FilterSetting::from_state(&[bytes(0, 0, 900.0), vec![4]].concat()).wobble, wobbling(WobbleRate::Eighth, 0.5, WobbleShape::Sine));
        assert_eq!(FilterSetting::from_state(&[bytes(0, 0, 900.0), vec![9, 30, 2, 7, 7]].concat()).wobble, wobbling(WobbleRate::DottedEighth, 0.3, WobbleShape::SawDown));
    }

    #[test]
    fn a_setting_out_of_range_is_kept_within_it_when_written() {
        let wild = FilterSetting { mode: FilterMode::LowPass, cutoff_hz: 90_000.0, resonance: 3.0, wobble: wobbling(WobbleRate::Half, 2.0, WobbleShape::Sine) };
        assert_eq!(FilterSetting::from_state(&wild.state()), FilterSetting { mode: FilterMode::LowPass, cutoff_hz: 20_000.0, resonance: 1.0, wobble: wobbling(WobbleRate::Half, 1.0, WobbleShape::Sine) });
    }

    #[test]
    fn switching_mode_keeps_a_cutoff_that_was_turned_and_moves_one_left_fully_open_to_the_new_modes_open_end() {
        let open = FilterSetting::AS_ADDED;
        assert_eq!(open.switched_to(FilterMode::HighPass), FilterSetting { mode: FilterMode::HighPass, cutoff_hz: 20.0, ..open });
        let turned = FilterSetting { mode: FilterMode::LowPass, cutoff_hz: 400.0, resonance: 0.3, wobble: STILL };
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
        let turned = FilterSetting { mode: FilterMode::BandPass, cutoff_hz: 432.0, resonance: 0.5, wobble: wobbling(WobbleRate::SixteenthTriplet, 0.25, WobbleShape::Triangle) };
        filter.dial().turn_to(turned);
        assert_eq!(filter.dial().setting(), turned);
    }

    #[test]
    fn a_reset_forgets_what_rang_and_jumps_to_the_aim() {
        let mut filter = Filter::at(RATE, FilterSetting { mode: FilterMode::LowPass, cutoff_hz: 200.0, resonance: 1.0, wobble: STILL });
        let mut ringing = [Stereo::centred(1.0); 64];
        filter.process(&mut ringing);
        filter.reset();
        let mut silence = [Stereo::SILENCE; 64];
        filter.process(&mut silence);
        assert_eq!(silence, [Stereo::SILENCE; 64]);
    }

    #[test]
    fn a_sample_that_is_not_a_number_is_heard_as_silence_and_leaves_the_filter_sound() {
        let mut filter = Filter::at(RATE, FilterSetting { mode: FilterMode::BandPass, cutoff_hz: 1000.0, resonance: 0.5, wobble: STILL });
        let mut audio = [Stereo { left: f32::NAN, right: f32::INFINITY }, Stereo::centred(0.5), Stereo::centred(-0.5)];
        filter.process(&mut audio);
        assert!(audio.iter().all(|frame| frame.left.is_finite() && frame.right.is_finite()), "{audio:?}");
    }

    #[test]
    fn each_rate_has_a_name_and_a_length_in_quarter_notes_and_off_has_none() {
        assert_eq!(WobbleRate::ALL.map(WobbleRate::name), ["Off", "1/1", "1/2", "1/4", "1/8", "1/16", "1/4T", "1/8T", "1/16T", "1/8."]);
        assert_eq!(WobbleRate::ALL.map(|rate| rate.quarter_notes().map(|length| (length * 12.0).round())), [None, Some(48.0), Some(24.0), Some(12.0), Some(6.0), Some(3.0), Some(8.0), Some(4.0), Some(2.0), Some(9.0)]);
        assert_eq!(WobbleRate::ALL.map(WobbleRate::index), std::array::from_fn(|at| at));
    }

    #[test]
    fn each_shape_has_a_name_and_is_open_on_the_beat() {
        assert_eq!(WobbleShape::ALL.map(WobbleShape::name), ["Sine", "Triangle", "Saw down", "Square"]);
        let along = [0.0, 0.25, 0.5, 0.75];
        let dips = |shape: WobbleShape| along.map(|phase| (shape.dip(phase) * 100.0).round() / 100.0);
        assert_eq!(dips(WobbleShape::Sine), [0.0, 0.5, 1.0, 0.5]);
        assert_eq!(dips(WobbleShape::Triangle), [0.0, 0.5, 1.0, 0.5]);
        assert_eq!(dips(WobbleShape::SawDown), [0.0, 0.25, 0.5, 0.75]);
        assert_eq!(dips(WobbleShape::Square), [0.0, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn the_wobble_dips_up_to_eight_octaves_at_full_depth_in_step_with_its_place_in_the_bar() {
        let eighths = wobbling(WobbleRate::Eighth, 1.0, WobbleShape::Sine);
        assert_eq!(eighths.octaves_down(Some(0.0)), 0.0);
        assert!((eighths.octaves_down(Some(0.25)) - 8.0).abs() < 1e-5);
        assert!((eighths.octaves_down(Some(1.75)) - 8.0).abs() < 1e-5, "the same place in a later eighth");
        assert!((wobbling(WobbleRate::Eighth, 0.5, WobbleShape::Sine).octaves_down(Some(0.25)) - 4.0).abs() < 1e-5);
    }

    #[test]
    fn the_wobble_is_still_when_off_or_stopped() {
        assert_eq!(STILL.octaves_down(Some(0.25)), 0.0);
        assert_eq!(wobbling(WobbleRate::Eighth, 1.0, WobbleShape::Square).octaves_down(None), 0.0);
    }

    #[test]
    fn a_dip_never_takes_the_cutoff_below_20_hz() {
        let low = FilterSetting { cutoff_hz: 40.0, ..FilterSetting::AS_ADDED }.shape();
        assert_eq!(low.dipped_by(8.0).octaves, LEAST_CUTOFF_HZ.log2());
        assert_eq!(low.dipped_by(0.0), low);
    }

    fn near(one: f32, other: f32) -> bool {
        (one - other).abs() <= other.abs() * 1e-4
    }

    #[test]
    fn a_curved_cutoff_moves_evenly_through_the_octaves_and_resonance_and_depth_follow_their_position() {
        let turned = FilterSetting { cutoff_hz: 900.0, resonance: 0.3, wobble: wobbling(WobbleRate::Eighth, 0.5, WobbleShape::Sine), ..FilterSetting::AS_ADDED };
        assert!(near(turned.with_knob_at((Filter::CUTOFF, 0.0)).cutoff_hz, 20.0));
        assert!(near(turned.with_knob_at((Filter::CUTOFF, 0.5)).cutoff_hz, (20.0f32 * 20_000.0).sqrt()));
        assert!(near(turned.with_knob_at((Filter::CUTOFF, 1.0)).cutoff_hz, 20_000.0));
        assert_eq!(turned.with_knob_at((Filter::RESONANCE, 0.75)), FilterSetting { resonance: 0.75, ..turned });
        assert_eq!(turned.with_knob_at((Filter::WOBBLE_DEPTH, 0.2)).wobble, wobbling(WobbleRate::Eighth, 0.2, WobbleShape::Sine));
    }

    #[test]
    fn a_curved_stepped_knob_takes_the_nearest_step_and_the_mode_switches_as_a_hand_would() {
        let open = FilterSetting::AS_ADDED;
        assert_eq!(open.with_knob_at((Filter::WOBBLE_RATE, 4.0 / 9.0 + 0.04)).wobble.rate, WobbleRate::Eighth);
        assert_eq!(open.with_knob_at((Filter::WOBBLE_RATE, 1.0)).wobble.rate, WobbleRate::DottedEighth);
        assert_eq!(open.with_knob_at((Filter::WOBBLE_SHAPE, 0.4)).wobble.shape, WobbleShape::Triangle);
        assert_eq!(open.with_knob_at((Filter::MODE, 0.8)), open.switched_to(FilterMode::HighPass));
        assert_eq!(open.with_knob_at((Filter::MODE, 0.5)).mode, FilterMode::BandPass);
        assert_eq!(open.with_knob_at((Filter::WOBBLE_SHAPE + 1, 0.5)), open, "a knob the filter has not");
    }

    #[test]
    fn curves_on_mode_and_cutoff_together_keep_the_cutoffs_curve_since_mode_is_put_first() {
        let curved = [(Filter::MODE, 1.0), (Filter::CUTOFF, 1.0)].into_iter().fold(FilterSetting::AS_ADDED, FilterSetting::with_knob_at);
        assert_eq!((curved.mode, curved.cutoff_hz), (FilterMode::HighPass, 20_000.0));
    }

    fn ramp(control: u32, from: (u64, f32), to: (u64, f32)) -> KnobFrameCurve {
        let points = vec![AutomationPoint::straight(from.0, from.1), AutomationPoint::straight(to.0, to.1)];
        KnobFrameCurve { control, curve: FrameCurve::of(&Curve::checked(points, Automated::Volume(TrackId(1))).unwrap(), |tick| tick) }
    }

    #[test]
    fn with_no_curves_following_is_processing_bit_for_bit() {
        let setting = FilterSetting { cutoff_hz: 700.0, resonance: 0.8, wobble: wobbling(WobbleRate::Sixteenth, 0.6, WobbleShape::Triangle), ..FilterSetting::AS_ADDED };
        let heard = |follow: bool| {
            let mut filter = Filter::at(RATE, setting);
            let mut audio: Vec<Stereo> = (0..2_048).map(|at| Stereo::centred(((at * 37) % 101) as f32 / 101.0 - 0.5)).collect();
            for (run, frames) in audio.chunks_mut(512).enumerate() {
                filter.told(playing_at(30_000 + 512 * run as u64));
                if follow { filter.process_following(frames, Knobs::NONE) } else { filter.process(frames) }
            }
            bits_of(&audio)
        };
        assert_eq!(heard(true), heard(false));
    }

    #[test]
    fn a_filter_following_curves_on_the_wobbles_rate_and_shape_sounds_as_one_saved_at_their_nearest_steps() {
        let saved = FilterSetting { cutoff_hz: 3_000.0, resonance: 0.4, wobble: wobbling(WobbleRate::Off, 0.8, WobbleShape::Sine), ..FilterSetting::AS_ADDED };
        let there = FilterSetting { wobble: wobbling(WobbleRate::Sixteenth, 0.8, WobbleShape::Square), ..saved };
        let curves = [ramp(Filter::WOBBLE_RATE, (0, 0.53), (0, 0.53)), ramp(Filter::WOBBLE_SHAPE, (0, 0.9), (0, 0.9))];
        let heard = |setting: FilterSetting, curves: &[KnobFrameCurve]| {
            let mut filter = Filter::at(RATE, setting);
            let mut audio: Vec<Stereo> = (0..4_096).map(|at| Stereo::centred(((at * 37) % 101) as f32 / 101.0 - 0.5)).collect();
            for (run, frames) in audio.chunks_mut(512).enumerate() {
                let now = playing_at(512 * run as u64);
                filter.told(now);
                filter.process_following(frames, Knobs::following(curves, now));
            }
            bits_of(&audio)
        };
        assert_eq!(heard(saved, &curves), heard(there, &[]));
    }

    #[test]
    fn a_filter_following_curves_only_on_knobs_it_does_not_have_is_heard_as_one_following_none() {
        let curves: Vec<KnobFrameCurve> = (Filter::KNOBS..Filter::KNOBS + 128).map(|control| ramp(control, (0, 0.1), (48_000, 0.9))).collect();
        let heard = |curves: &[KnobFrameCurve]| {
            let mut filter = Filter::at(RATE, FilterSetting { cutoff_hz: 900.0, resonance: 0.6, ..FilterSetting::AS_ADDED });
            let mut audio: Vec<Stereo> = (0..2_048).map(|n| Stereo::centred(if n % 64 < 32 { 0.5 } else { -0.5 })).collect();
            for (run, frames) in audio.chunks_mut(512).enumerate() {
                filter.process_following(frames, Knobs::following(curves, playing_at(512 * run as u64)));
            }
            bits_of(&audio)
        };
        assert_eq!(heard(&curves), heard(&[]));
    }

    #[test]
    fn a_curve_on_the_cutoff_moves_the_point_the_wobble_dips_from() {
        let wobble = wobbling(WobbleRate::Quarter, 0.5, WobbleShape::Square);
        let curves = [ramp(Filter::CUTOFF, (0, 0.6), (0, 0.6))];
        let mut filter = Filter::at(RATE, FilterSetting { cutoff_hz: 20_000.0, wobble, ..FilterSetting::AS_ADDED });
        let half_a_beat_on = playing_at(18_000);
        filter.told(half_a_beat_on);
        filter.process_following(&mut [Stereo::SILENCE; 4_096], Knobs::following(&curves, half_a_beat_on));
        let curved = FilterSetting::AS_ADDED.with_knob_at((Filter::CUTOFF, 0.6)).cutoff_hz.log2();
        assert!((filter.now.octaves - (curved - 4.0)).abs() < 0.05, "{} against {}", filter.now.octaves, curved - 4.0);
    }

    #[test]
    fn a_filter_first_heard_on_a_curve_starts_at_the_curves_value_not_its_saved_cutoff() {
        let curves = [ramp(Filter::CUTOFF, (0, 0.2), (0, 0.2))];
        let mut filter = Filter::at(RATE, FilterSetting::AS_ADDED);
        filter.process_following(&mut [Stereo::SILENCE; 1], Knobs::following(&curves, playing_at(0)));
        assert_eq!(filter.now.octaves, FilterSetting::AS_ADDED.with_knob_at((Filter::CUTOFF, 0.2)).shape().octaves);
    }

    #[test]
    fn a_curve_reached_after_the_filter_was_heard_glides_to_it() {
        let curves = [ramp(Filter::CUTOFF, (0, 0.2), (0, 0.2))];
        let mut filter = Filter::at(RATE, FilterSetting::AS_ADDED);
        filter.process(&mut [Stereo::SILENCE; 1]);
        filter.process_following(&mut [Stereo::SILENCE; 1], Knobs::following(&curves, playing_at(0)));
        assert!(filter.now.octaves > FilterSetting::AS_ADDED.with_knob_at((Filter::CUTOFF, 0.2)).shape().octaves + 1.0);
    }

    fn playing_at(frame: u64) -> Transport {
        Transport { playing: true, frame, tempo_bpm: 120.0, meter: saw_core::TimeSignature::new(4, 4), looped: None }
    }

    #[test]
    fn told_the_song_is_playing_a_wobbling_filter_moves_and_told_it_stopped_it_rests_at_its_cutoff() {
        let wobble = wobbling(WobbleRate::Quarter, 1.0, WobbleShape::Square);
        let setting = FilterSetting { cutoff_hz: 8_000.0, wobble, ..FilterSetting::AS_ADDED };
        let heard = |now: Transport| {
            let mut filter = Filter::at(RATE, setting);
            filter.told(now);
            let mut audio = [Stereo::centred(0.5); 2_048];
            filter.process(&mut audio);
            filter.now.octaves
        };
        let half_a_beat_on = playing_at(12_000);
        assert!((heard(half_a_beat_on) - (8_000.0f32.log2() - 8.0)).abs() < 0.5, "dipped near the bottom");
        assert_eq!(heard(Transport { playing: false, ..half_a_beat_on }), 8_000.0f32.log2());
    }
}
