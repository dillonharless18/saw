use saw_core::KnobScale;

use crate::dial::Dial;
use crate::effect::Effect;
use crate::gains::{flushed, glided, level_glide};
use crate::hundredths::{hundredths_at, in_hundredths};
use crate::knobs::Knobs;
use crate::stereo::Stereo;

const TUNED_AT_SAMPLE_RATE: f32 = 44_100.0;
const COMB_FRAMES_AS_TUNED: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
const ALLPASS_FRAMES_AS_TUNED: [usize; 4] = [556, 441, 341, 225];
const RIGHT_SIDE_LONGER_BY_AS_TUNED: usize = 23;
const SHORTEST_LINE: usize = 1;
const INPUT_GAIN: f32 = 0.015;
const DAMPING: f32 = 0.2;
const ALLPASS_FEEDBACK: f32 = 0.5;
const FEEDBACK_AT_THE_SMALLEST_SIZE: f32 = 0.7;
const FEEDBACK_GAINED_ACROSS_THE_SIZES: f32 = 0.28;
const WET_AT_FULL_MIX: f32 = 2.0;
const FRACTION_KNOB: KnobScale = KnobScale::linear(0.0, 1.0);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReverbSetting {
    pub size: f32,
    pub mix: f32,
}

impl ReverbSetting {
    pub const WITHOUT_STATE: ReverbSetting = ReverbSetting { size: 0.5, mix: 0.5 };
    pub const AS_ADDED: ReverbSetting = ReverbSetting { size: 0.5, mix: 0.4 };

    pub fn from_state(state: &[u8]) -> ReverbSetting {
        ReverbSetting { size: hundredths_at(state, 0).unwrap_or(ReverbSetting::WITHOUT_STATE.size), mix: hundredths_at(state, 1).unwrap_or(ReverbSetting::WITHOUT_STATE.mix) }
    }

    pub fn state(self) -> [u8; 2] {
        [self.size, self.mix].map(in_hundredths)
    }

    pub fn with_knob_at(self, (control, position): (u32, f32)) -> ReverbSetting {
        match control {
            Reverb::SIZE => ReverbSetting { size: FRACTION_KNOB.units_at(position), ..self },
            Reverb::MIX => ReverbSetting { mix: FRACTION_KNOB.units_at(position), ..self },
            _ => self,
        }
    }

    fn glided_to(self, aim: ReverbSetting, glide: f32) -> ReverbSetting {
        ReverbSetting { size: glided(self.size, aim.size, glide), mix: glided(self.mix, aim.mix, glide) }
    }

    fn feedback(self) -> f32 {
        FEEDBACK_AT_THE_SMALLEST_SIZE + FEEDBACK_GAINED_ACROSS_THE_SIZES * self.size
    }

    fn wet_gain(self) -> f32 {
        WET_AT_FULL_MIX * self.mix
    }

    fn dry_gain(self) -> f32 {
        1.0 - self.mix
    }
}

#[derive(Debug, Clone)]
pub struct ReverbDial(Dial<2>);

impl ReverbDial {
    fn at(setting: ReverbSetting) -> ReverbDial {
        ReverbDial(Dial::at([setting.size, setting.mix]))
    }

    pub fn turn_to(&self, setting: ReverbSetting) {
        self.0.turn_to([setting.size, setting.mix]);
    }

    pub fn setting(&self) -> ReverbSetting {
        let [size, mix] = self.0.read();
        ReverbSetting { size, mix }
    }
}

pub struct Reverb {
    left: Tank,
    right: Tank,
    now: ReverbSetting,
    aim: ReverbDial,
    glide: f32,
    started: bool,
}

impl Reverb {
    pub const SIZE: u32 = 0;
    pub const MIX: u32 = 1;
    pub const KNOBS: u32 = 2;

    pub fn new(sample_rate: u32) -> Self {
        Self {
            left: Tank::new(sample_rate, 0),
            right: Tank::new(sample_rate, RIGHT_SIDE_LONGER_BY_AS_TUNED),
            now: ReverbSetting::WITHOUT_STATE,
            aim: ReverbDial::at(ReverbSetting::WITHOUT_STATE),
            glide: level_glide(sample_rate),
            started: false,
        }
    }

    pub fn from_state(sample_rate: u32, state: &[u8]) -> Self {
        Reverb::at(sample_rate, ReverbSetting::from_state(state))
    }

    pub fn at(sample_rate: u32, setting: ReverbSetting) -> Self {
        let mut reverb = Reverb::new(sample_rate);
        reverb.aim_at(setting);
        reverb.reset();
        reverb
    }

    pub fn aim_at(&mut self, setting: ReverbSetting) {
        self.aim.turn_to(setting);
    }

    pub fn dial(&self) -> ReverbDial {
        self.aim.clone()
    }

    fn starts_at(&mut self, aim: ReverbSetting) {
        if !self.started {
            self.now = aim;
            self.started = true;
        }
    }

    fn next(&mut self, dry: Stereo, aim: ReverbSetting) -> Stereo {
        self.now = self.now.glided_to(aim, self.glide);
        let input = heard_in(dry);
        let feedback = self.now.feedback();
        let tank = Stereo { left: self.left.next(input, feedback), right: self.right.next(input, feedback) };
        blended(dry, tank, self.now)
    }
}

impl Effect for Reverb {
    fn process(&mut self, audio: &mut [Stereo]) {
        let aim = self.aim.setting();
        for frame in audio {
            *frame = self.next(*frame, aim);
        }
        self.started = true;
    }

    fn process_following(&mut self, audio: &mut [Stereo], knobs: Knobs<'_>) {
        let knobs = knobs.of_the_first(Reverb::KNOBS);
        if knobs.is_empty() {
            return self.process(audio);
        }
        let saved = self.aim.setting();
        for (at, frame) in audio.iter_mut().enumerate() {
            let aim = knobs.each_at(at).fold(saved, ReverbSetting::with_knob_at);
            self.starts_at(aim);
            *frame = self.next(*frame, aim);
        }
    }

    fn reset(&mut self) {
        self.left.clear();
        self.right.clear();
        self.now = self.aim.setting();
        self.started = false;
    }

    fn latency_frames(&self) -> u32 {
        0
    }
}

fn blended(dry: Stereo, tank: Stereo, setting: ReverbSetting) -> Stereo {
    dry * setting.dry_gain() + tank * setting.wet_gain()
}

fn heard_in(dry: Stereo) -> f32 {
    let summed = (dry.left + dry.right) * INPUT_GAIN;
    if summed.is_finite() { summed } else { 0.0 }
}

fn frames_at(as_tuned: usize, sample_rate: u32) -> usize {
    let scaled = (as_tuned as f32 * sample_rate as f32 / TUNED_AT_SAMPLE_RATE).round() as usize;
    scaled.max(SHORTEST_LINE)
}

struct Comb {
    line: DelayLine,
    filtered: f32,
}

impl Comb {
    fn next(&mut self, input: f32, feedback: f32) -> f32 {
        let (out, filtered, stored) = comb_step(self.line.delayed(), self.filtered, input, feedback);
        self.filtered = flushed(filtered);
        self.line.store(stored);
        out
    }
}

fn comb_step(delayed: f32, filtered: f32, input: f32, feedback: f32) -> (f32, f32, f32) {
    let filtered = delayed * (1.0 - DAMPING) + filtered * DAMPING;
    (delayed, filtered, input + filtered * feedback)
}

struct Allpass {
    line: DelayLine,
}

impl Allpass {
    fn next(&mut self, input: f32) -> f32 {
        let (out, stored) = allpass_step(self.line.delayed(), input);
        self.line.store(stored);
        out
    }
}

fn allpass_step(delayed: f32, input: f32) -> (f32, f32) {
    (delayed - input, input + delayed * ALLPASS_FEEDBACK)
}

struct Tank {
    combs: [Comb; COMB_FRAMES_AS_TUNED.len()],
    allpasses: [Allpass; ALLPASS_FRAMES_AS_TUNED.len()],
}

impl Tank {
    fn new(sample_rate: u32, longer_by_as_tuned: usize) -> Self {
        let line = |as_tuned: usize| DelayLine::new(frames_at(as_tuned + longer_by_as_tuned, sample_rate));
        Self {
            combs: COMB_FRAMES_AS_TUNED.map(|frames| Comb { line: line(frames), filtered: 0.0 }),
            allpasses: ALLPASS_FRAMES_AS_TUNED.map(|frames| Allpass { line: line(frames) }),
        }
    }

    fn next(&mut self, input: f32, feedback: f32) -> f32 {
        let combed = self.combs.iter_mut().map(|comb| comb.next(input, feedback)).sum();
        self.allpasses.iter_mut().fold(combed, |sound, allpass| allpass.next(sound))
    }

    fn clear(&mut self) {
        for comb in &mut self.combs {
            comb.line.clear();
            comb.filtered = 0.0;
        }
        for allpass in &mut self.allpasses {
            allpass.line.clear();
        }
    }

    #[cfg(test)]
    fn comb_lengths(&self) -> Vec<usize> {
        self.combs.iter().map(|comb| comb.line.frames.len()).collect()
    }
}

struct DelayLine {
    frames: Box<[f32]>,
    at: usize,
}

impl DelayLine {
    fn new(length: usize) -> Self {
        Self { frames: vec![0.0; length].into_boxed_slice(), at: 0 }
    }

    fn delayed(&self) -> f32 {
        self.frames[self.at]
    }

    fn store(&mut self, value: f32) {
        self.frames[self.at] = flushed(value);
        self.at += 1;
        if self.at == self.frames.len() {
            self.at = 0;
        }
    }

    fn clear(&mut self) {
        self.frames.fill(0.0);
        self.at = 0;
    }
}

#[cfg(test)]
mod given {
    use super::ReverbSetting;
    use crate::stereo::Stereo;

    pub const HEARD: f32 = 1e-3;
    pub const BELOW_HEARING: f32 = 1e-5;
    pub const SMOOTH: f32 = 1e-3;
    pub const STEP_MARGIN: f32 = 1.05;
    pub const SMALL: ReverbSetting = ReverbSetting { size: 0.0, mix: 0.5 };
    pub const LARGE: ReverbSetting = ReverbSetting { size: 1.0, mix: 0.5 };
    pub const SILENT_MIX: ReverbSetting = ReverbSetting { size: 0.5, mix: 0.0 };
    pub const LARGE_AND_LOUD: ReverbSetting = ReverbSetting { size: 1.0, mix: 1.0 };
    pub const FULLY_WET: ReverbSetting = ReverbSetting { size: 0.5, mix: 1.0 };

    pub fn last_heard(audio: &[Stereo]) -> usize {
        audio.iter().rposition(|s| s.left.abs().max(s.right.abs()) > HEARD).unwrap_or(0)
    }

    pub fn largest_step(audio: &[Stereo]) -> f32 {
        audio.windows(2).fold(0.0, |m, pair| m.max((pair[1].left - pair[0].left).abs()).max((pair[1].right - pair[0].right).abs()))
    }

    pub fn apart(a: &[Stereo], b: &[Stereo]) -> Vec<Stereo> {
        a.iter().zip(b).map(|(a, b)| Stereo { left: a.left - b.left, right: a.right - b.right }).collect()
    }

    pub fn steps_allowed_after_a_change(unchanged: &[Stereo], from: ReverbSetting, to: ReverbSetting) -> f32 {
        largest_step(unchanged) * (to.mix / from.mix).max(1.0) * STEP_MARGIN
    }
}

#[cfg(test)]
mod tests {
    use saw_core::{Automated, AutomationPoint, Curve, TrackId};

    use super::given::*;
    use super::*;
    use crate::effect::through;
    use crate::frame_curve::FrameCurve;
    use crate::knobs::KnobFrameCurve;
    use crate::stereo::bits_of;
    use crate::transport::Transport;

    const SAMPLE_RATE: u32 = 16_000;
    const A_SECOND: usize = SAMPLE_RATE as usize;
    const A_TENTH: usize = A_SECOND / 10;
    const IMPULSE: Stereo = Stereo { left: 1.0, right: 1.0 };
    const ROUNDING: f32 = 1e-6;

    fn at(setting: ReverbSetting) -> Reverb {
        Reverb::at(SAMPLE_RATE, setting)
    }

    fn an_impulse_through(reverb: &mut Reverb, frames: usize) -> Vec<Stereo> {
        let mut audio = vec![Stereo::SILENCE; frames];
        audio[0] = IMPULSE;
        reverb.process(&mut audio);
        audio
    }

    fn held_at(control: u32, position: f32) -> KnobFrameCurve {
        let curve = Curve::checked(vec![AutomationPoint::straight(0, position)], Automated::Volume(TrackId(1))).unwrap();
        KnobFrameCurve { control, curve: FrameCurve::of(&curve, |tick| tick) }
    }

    fn playing() -> Transport {
        Transport { playing: true, ..Transport::STOPPED_AT_THE_START }
    }

    #[test]
    fn size_and_mix_each_follow_their_position_and_any_other_knob_is_left_alone() {
        let saved = ReverbSetting { size: 0.5, mix: 0.4 };
        assert_eq!(saved.with_knob_at((Reverb::SIZE, 0.9)), ReverbSetting { size: 0.9, mix: 0.4 });
        assert_eq!(saved.with_knob_at((Reverb::MIX, 0.1)), ReverbSetting { size: 0.5, mix: 0.1 });
        assert_eq!(saved.with_knob_at((Reverb::MIX + 1, 0.1)), saved);
    }

    #[test]
    fn a_reverb_following_curves_on_size_and_mix_sounds_as_one_saved_at_those_values() {
        let curves = [held_at(Reverb::SIZE, 0.9), held_at(Reverb::MIX, 0.7)];
        let mut following = at(ReverbSetting { size: 0.1, mix: 0.2 });
        let mut audio = vec![Stereo::SILENCE; A_TENTH];
        audio[0] = IMPULSE;
        following.process_following(&mut audio, Knobs::following(&curves, playing()));
        assert_eq!(audio, an_impulse_through(&mut at(ReverbSetting { size: 0.9, mix: 0.7 }), A_TENTH));
    }

    #[test]
    fn with_no_curves_following_is_processing_bit_for_bit() {
        let mut following = at(ReverbSetting::AS_ADDED);
        let mut audio = vec![Stereo::SILENCE; A_TENTH];
        audio[0] = IMPULSE;
        following.process_following(&mut audio, Knobs::NONE);
        assert_eq!(bits_of(&audio), bits_of(&an_impulse_through(&mut at(ReverbSetting::AS_ADDED), A_TENTH)));
    }

    fn tail_of_an_impulse(reverb: &mut Reverb, frames: usize) -> Vec<Stereo> {
        an_impulse_through(reverb, frames).split_off(1)
    }

    fn silence_through(reverb: &mut Reverb, frames: usize) -> Vec<Stereo> {
        let mut audio = vec![Stereo::SILENCE; frames];
        reverb.process(&mut audio);
        audio
    }

    fn is_exact_silence(audio: &[Stereo]) -> bool {
        audio.iter().all(|frame| *frame == Stereo::SILENCE)
    }

    fn peak(audio: &[Stereo]) -> f32 {
        audio.iter().fold(0.0, |m, s| m.max(s.left.abs()).max(s.right.abs()))
    }

    fn peak_of(audio: &[Stereo], side: impl Fn(Stereo) -> f32) -> f32 {
        audio.iter().fold(0.0, |m, &s| m.max(side(s).abs()))
    }

    #[test]
    fn silence_in_gives_exact_silence_out() {
        assert!(is_exact_silence(&silence_through(&mut at(ReverbSetting::WITHOUT_STATE), A_SECOND)));
    }

    #[test]
    fn an_impulse_leaves_a_tail_on_both_sides_that_differ_and_die_away() {
        let tail = tail_of_an_impulse(&mut at(ReverbSetting::WITHOUT_STATE), 4 * A_SECOND);
        let first_half_second = &tail[..A_SECOND / 2];
        assert!(peak_of(first_half_second, |s| s.left) > HEARD, "the left rings");
        assert!(peak_of(first_half_second, |s| s.right) > HEARD, "the right rings");
        assert!(first_half_second.iter().any(|s| (s.left - s.right).abs() > HEARD), "the sides differ");
        assert!(peak(&tail[A_SECOND..2 * A_SECOND]) < peak(first_half_second), "it decays");
        assert!(peak(&tail[3 * A_SECOND..]) < BELOW_HEARING, "it dies away below hearing");
    }

    #[test]
    fn nothing_comes_out_before_the_shortest_comb_has_passed_the_impulse_on() {
        let tail = tail_of_an_impulse(&mut at(ReverbSetting::WITHOUT_STATE), A_TENTH);
        let shortest_after_the_impulse = frames_at(COMB_FRAMES_AS_TUNED[0], SAMPLE_RATE) - 1;
        assert!(is_exact_silence(&tail[..shortest_after_the_impulse]));
        assert!(peak(&tail[shortest_after_the_impulse..]) > 0.0);
    }

    #[test]
    fn a_larger_size_rings_longer() {
        let small = tail_of_an_impulse(&mut at(SMALL), 8 * A_SECOND);
        let large = tail_of_an_impulse(&mut at(LARGE), 8 * A_SECOND);
        assert!(last_heard(&large) > 2 * last_heard(&small), "{} against {}", last_heard(&large), last_heard(&small));
    }

    #[test]
    fn at_mix_zero_the_sound_comes_through_exactly_dry() {
        let heard = an_impulse_through(&mut at(SILENT_MIX), A_SECOND);
        assert_eq!(heard[0], IMPULSE);
        assert!(is_exact_silence(&heard[1..]));
    }

    #[test]
    fn at_full_mix_nothing_dry_is_heard() {
        let heard = an_impulse_through(&mut at(FULLY_WET), A_TENTH);
        assert_eq!(heard[0], Stereo::SILENCE);
    }

    #[test]
    fn the_dry_sound_is_heard_less_the_mix() {
        for (mix, dry) in [(0.25, 0.75), (0.5, 0.5), (1.0, 0.0)] {
            let heard = an_impulse_through(&mut at(ReverbSetting { mix, ..ReverbSetting::WITHOUT_STATE }), A_TENTH);
            assert_eq!(heard[0], IMPULSE * dry, "mix {mix}");
        }
    }

    #[test]
    fn the_wet_sound_is_the_mix_times_twice_the_tank() {
        let half = tail_of_an_impulse(&mut at(ReverbSetting::WITHOUT_STATE), A_TENTH);
        let full = tail_of_an_impulse(&mut at(FULLY_WET), A_TENTH);
        assert!(peak(&full) > HEARD);
        assert!(half.iter().zip(&full).all(|(half, full)| *full == *half * 2.0));
    }

    #[test]
    fn size_and_mix_are_read_from_the_state_bytes_as_hundredths() {
        assert_eq!(ReverbSetting::from_state(&[0, 100]), ReverbSetting { size: 0.0, mix: 1.0 });
        assert_eq!(ReverbSetting::from_state(&[25, 75]), ReverbSetting { size: 0.25, mix: 0.75 });
    }

    #[test]
    fn empty_state_bytes_saved_before_a_new_reverb_had_any_read_as_size_50_and_mix_50() {
        assert_eq!(ReverbSetting::from_state(&[]), ReverbSetting { size: 0.5, mix: 0.5 });
    }

    #[test]
    fn a_reverb_as_added_is_size_50_and_mix_40_in_its_state_bytes() {
        assert_eq!(ReverbSetting::AS_ADDED.state(), [50, 40]);
    }

    #[test]
    fn a_missing_or_out_of_range_byte_takes_its_default_and_the_other_is_kept() {
        assert_eq!(ReverbSetting::from_state(&[20]), ReverbSetting { size: 0.2, mix: 0.5 });
        assert_eq!(ReverbSetting::from_state(&[101, 30]), ReverbSetting { size: 0.5, mix: 0.3 });
        assert_eq!(ReverbSetting::from_state(&[30, 255]), ReverbSetting { size: 0.3, mix: 0.5 });
    }

    #[test]
    fn bytes_after_size_and_mix_are_left_for_later_settings() {
        assert_eq!(ReverbSetting::from_state(&[10, 90, 7, 255, 0]), ReverbSetting::from_state(&[10, 90]));
    }

    #[test]
    fn any_bytes_at_all_give_a_setting_within_range() {
        for first in 0..=u8::MAX {
            for second in [0, 50, 100, 101, u8::MAX] {
                let setting = ReverbSetting::from_state(&[first, second]);
                assert!((0.0..=1.0).contains(&setting.size) && (0.0..=1.0).contains(&setting.mix), "{first} {second}");
            }
        }
    }

    #[test]
    fn a_setting_written_to_state_bytes_reads_back_the_same() {
        for setting in [ReverbSetting::WITHOUT_STATE, SMALL, LARGE, SILENT_MIX, LARGE_AND_LOUD, ReverbSetting { size: 0.37, mix: 0.81 }] {
            assert_eq!(ReverbSetting::from_state(&setting.state()), setting);
        }
        assert_eq!(ReverbSetting { size: -1.0, mix: 2.0 }.state(), [0, 100]);
    }

    #[test]
    fn a_reverb_from_state_bytes_starts_at_that_setting_with_no_glide() {
        let reverb = Reverb::from_state(SAMPLE_RATE, &[100, 0]);
        assert_eq!((reverb.now, reverb.dial().setting()), (ReverbSetting { size: 1.0, mix: 0.0 }, ReverbSetting { size: 1.0, mix: 0.0 }));
    }

    fn ringing_then_changed(to: ReverbSetting) -> (Vec<Stereo>, Vec<Stereo>) {
        let mut unchanged = at(ReverbSetting::WITHOUT_STATE);
        let mut changed = at(ReverbSetting::WITHOUT_STATE);
        tail_of_an_impulse(&mut unchanged, A_TENTH);
        tail_of_an_impulse(&mut changed, A_TENTH);
        changed.aim_at(to);
        let heard_unchanged = silence_through(&mut unchanged, A_TENTH);
        let heard_changed = silence_through(&mut changed, A_TENTH);
        (heard_unchanged, heard_changed)
    }

    #[test]
    fn a_change_of_size_or_mix_while_ringing_glides_with_no_jump() {
        for to in [SMALL, LARGE, SILENT_MIX, LARGE_AND_LOUD] {
            let (unchanged, changed) = ringing_then_changed(to);
            let difference = apart(&changed, &unchanged);
            assert!(peak(&difference) > HEARD, "{to:?} is heard");
            assert!(difference[0].left.abs().max(difference[0].right.abs()) < SMOOTH, "{to:?} starts from where it was");
            let steps_allowed = steps_allowed_after_a_change(&unchanged, ReverbSetting::WITHOUT_STATE, to);
            assert!(largest_step(&changed) <= steps_allowed, "{to:?} steps by {} against {steps_allowed}", largest_step(&changed));
        }
    }

    #[test]
    fn a_dial_turned_from_another_thread_is_heard_as_aiming_the_reverb_is() {
        let (_, aimed) = ringing_then_changed(LARGE_AND_LOUD);
        let mut turned = at(ReverbSetting::WITHOUT_STATE);
        tail_of_an_impulse(&mut turned, A_TENTH);
        let dial = turned.dial();
        std::thread::spawn(move || dial.turn_to(LARGE_AND_LOUD)).join().expect("the dial turns");
        assert_eq!(silence_through(&mut turned, A_TENTH), aimed);
    }

    #[test]
    fn a_dial_reads_back_where_it_was_turned() {
        let dial = at(ReverbSetting::WITHOUT_STATE).dial();
        dial.turn_to(ReverbSetting { size: 0.37, mix: 0.81 });
        assert_eq!(dial.setting(), ReverbSetting { size: 0.37, mix: 0.81 });
    }

    #[test]
    fn a_reset_clears_the_tail_and_takes_the_aim_at_once() {
        let mut reverb = at(ReverbSetting::WITHOUT_STATE);
        tail_of_an_impulse(&mut reverb, A_TENTH);
        reverb.aim_at(LARGE);
        reverb.reset();
        assert!(is_exact_silence(&silence_through(&mut reverb, A_SECOND)));
        assert_eq!(reverb.now, LARGE);
    }

    #[test]
    fn a_side_that_is_not_a_finite_number_is_taken_as_silence_and_the_tail_stays_finite() {
        let mut reverb = at(ReverbSetting::WITHOUT_STATE);
        for side in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            through(&mut reverb, Stereo { left: side, right: 0.5 });
        }
        let tail = tail_of_an_impulse(&mut reverb, A_SECOND);
        assert!(tail.iter().all(|frame| frame.left.is_finite() && frame.right.is_finite()));
        assert!(peak(&tail) > HEARD);
    }

    #[test]
    fn a_long_tail_ends_in_exact_silence_rather_than_running_on_in_ever_smaller_numbers() {
        let tail = tail_of_an_impulse(&mut at(SMALL), 20 * A_SECOND);
        assert!(is_exact_silence(&tail[19 * A_SECOND..]));
    }

    #[test]
    fn the_lines_are_tuned_at_44_1_khz_and_scaled_to_the_sample_rate_the_right_side_longer() {
        let at_44_1 = Reverb::new(44_100);
        assert_eq!(at_44_1.left.comb_lengths(), COMB_FRAMES_AS_TUNED.to_vec());
        assert_eq!(at_44_1.right.comb_lengths(), COMB_FRAMES_AS_TUNED.map(|frames| frames + RIGHT_SIDE_LONGER_BY_AS_TUNED).to_vec());
        assert_eq!(Reverb::new(88_200).left.comb_lengths(), COMB_FRAMES_AS_TUNED.map(|frames| 2 * frames).to_vec());
        assert_eq!(frames_at(ALLPASS_FRAMES_AS_TUNED[3], 1), SHORTEST_LINE);
    }

    #[test]
    fn a_comb_passes_on_what_it_delayed_and_stores_the_input_with_its_damped_feedback() {
        let (out, filtered, stored) = comb_step(1.0, 0.5, 0.25, 0.5);
        assert_eq!(out, 1.0);
        assert!((filtered - 0.9).abs() < ROUNDING, "{filtered}");
        assert!((stored - 0.7).abs() < ROUNDING, "{stored}");
    }

    #[test]
    fn an_allpass_passes_on_what_it_delayed_less_the_input_and_stores_the_input_with_half_the_delayed() {
        assert_eq!(allpass_step(1.0, 0.25), (0.75, 0.75));
    }
}
