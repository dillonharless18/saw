use crate::used_up_to::UsedUpTo;
use std::f32::consts::TAU;

use saw_core::{MIDI_MAX, SINE_HARMONICS, Sound, SoundSettings, Wave};

use crate::FADE_SECONDS;
use crate::gains::kept_each_frame;
use crate::route::Route;
use crate::stereo::Stereo;

pub const CHORD_VOICES: usize = 16;
pub const ONE_NOTE_VOICES: usize = 64;

const SETTLED_BELOW: f32 = 1e-6;

const FULL: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Slide {
    from: f32,
    to: f32,
    steps: u32,
    taken: u32,
}

impl Slide {
    const fn still(at: f32) -> Slide {
        Slide { from: at, to: at, steps: 0, taken: 0 }
    }

    fn over(from: f32, to: f32, steps: u32) -> Slide {
        Slide { from, to, steps, taken: 0 }
    }

    fn now(self) -> f32 {
        if self.is_moving() { self.from + (self.to - self.from) * self.taken as f32 / self.steps as f32 } else { self.to }
    }

    fn is_moving(self) -> bool {
        self.taken < self.steps
    }

    fn stepped(self) -> Slide {
        Slide { taken: (self.taken + 1).min(self.steps), ..self }
    }
}

const FEWEST_SAMPLES_A_CYCLE: f32 = 2.5;
const VIBRATO_HZ: f32 = 5.2;
const VIBRATO_IN_S: f32 = 0.35;

const FM_BEND_LEFT_ONCE_SETTLED: f32 = 0.3;
const FM_OVERTONE_CEILING_OF_RATE: f32 = 0.45;

const SYNTH: SoundSettings = Sound::Synth.default_settings().unwrap();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteKey {
    pub track: u32,
    pub pitch: u8,
    pub start_tick: u64,
}

#[derive(Clone, Copy)]
pub struct Place {
    pub end_frame: u64,
    pub level_slot: usize,
    pub settings: SoundSettings,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Stage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Missed {
    FadedOutWhileHeld,
    DyingAway,
    Held,
}

#[derive(Clone, Copy)]
struct Voice {
    stage: Stage,
    key: NoteKey,
    route: Route,
    end_frame: u64,
    phase: f32,
    phase_step: f32,
    second_phase: f32,
    second_step: f32,
    pitch: Slide,
    vibrato_phase: f32,
    vibrato_come_in: f32,
    breath_noise: u32,
    fm_depth: f32,
    velocity_gain: Slide,
    env: f32,
    lowpass: f32,
    settings: SoundSettings,
    attack_step: f32,
    decay_step: f32,
    release_step: f32,
    settled_lowpass_coeff: f32,
    lowpass_opening_above_settled: f32,
    opening_left: f32,
    opening_left_falls_by: f32,
}

impl Voice {
    fn is_held(&self) -> bool {
        !matches!(self.stage, Stage::Idle | Stage::Release)
    }

    fn is_idle(&self) -> bool {
        self.stage == Stage::Idle
    }

    fn how_missed(&self) -> Missed {
        if self.stage == Stage::Sustain && self.env <= 0.0 {
            Missed::FadedOutWhileHeld
        } else if !self.is_held() {
            Missed::DyingAway
        } else {
            Missed::Held
        }
    }

    fn tune(&mut self, pitch: f32, settings: SoundSettings, sample_rate: f32) {
        let sr = sample_rate;
        let freq = hz_of(pitch);
        let (first, second) = oscillators_against_the_pitch(settings.wave);
        self.phase_step = freq * first / sr;
        self.second_step = freq * second / sr;
        self.fm_depth = match settings.wave {
            Wave::Fm { depth, ratio } => fm_depth_within_the_ceiling(depth, ratio, freq, sr),
            Wave::Saw | Wave::TwoSaws { .. } | Wave::Pulse { .. } | Wave::Sines { .. } => 0.0,
        };
    }

    fn strike(&mut self, key: NoteKey, settings: SoundSettings, velocity: u8, sample_rate: f32) {
        let sr = sample_rate;
        let cutoff_coeff = lowpass_coeff_at(settings.settled_cutoff_hz, sr);
        self.stage = Stage::Attack;
        self.breath_noise = breath_seed(key);
        self.pitch = Slide::still(key.pitch as f32);
        self.velocity_gain = Slide::still(velocity_gain_of(velocity));
        self.settings = settings;
        self.attack_step = 1.0 / (settings.attack_s * sr);
        self.decay_step = (1.0 - settings.sustain_level) / (settings.decay_s * sr);
        self.release_step = 1.0 / (settings.release_s * sr);
        self.settled_lowpass_coeff = cutoff_coeff;
        self.lowpass_opening_above_settled = lowpass_coeff_at(settings.opening_cutoff_hz, sr) - cutoff_coeff;
        self.opening_left = 1.0;
        self.opening_left_falls_by = kept_each_frame(settings.opening_fades_s, sr);
        self.tune(key.pitch as f32, settings, sr);
    }

    #[expect(clippy::too_many_arguments, reason = "the audio thread starts a note in one call; grouping its eight values for this one caller would reshape engine code for no gain")]
    fn take_over(&mut self, key: NoteKey, settings: SoundSettings, level_slot: usize, velocity: u8, end_frame: u64, steps: u32, sample_rate: f32) {
        let (env, gain) = envelope_within_full(self.env, self.velocity_gain.now());
        let opening_left = self.opening_left;
        *self = Voice {
            key,
            route: Route::Track(level_slot),
            end_frame,
            vibrato_phase: 0.0,
            vibrato_come_in: 0.0,
            ..*self
        };
        self.strike(key, settings, velocity, sample_rate);
        (self.stage, self.env, self.velocity_gain) = taken_over_from(env * gain, self.velocity_gain.now(), steps);
        self.opening_left = opening_from(opening_left, self.env);
    }

    fn held_on(&self, track: u32) -> Option<NoteKey> {
        Some(self.key).filter(|held| self.is_held() && held.track == track)
    }

    fn can_glide_to(&self, key: NoteKey, settings: SoundSettings) -> bool {
        self.held_on(key.track).is_some() && self.settings == settings
    }

    fn glide_to(&mut self, key: NoteKey, level_slot: usize, velocity: u8, end_frame: u64, steps: u32, sample_rate: f32) {
        let (env, gain) = envelope_within_full(self.env, self.velocity_gain.now());
        *self = Voice {
            key,
            route: Route::Track(level_slot),
            end_frame,
            env,
            pitch: Slide::over(self.pitch.now(), key.pitch as f32, steps),
            velocity_gain: Slide::over(gain, velocity_gain_of(velocity), steps),
            ..*self
        };
        self.tune(self.pitch.now(), self.settings, sample_rate);
    }

    fn next_glide(&mut self, sample_rate: f32) {
        self.velocity_gain = self.velocity_gain.stepped();
        if self.pitch.is_moving() {
            self.pitch = self.pitch.stepped();
            self.tune(self.pitch.now(), self.settings, sample_rate);
        }
    }

    fn next_sample(&mut self, frame: u64, sample_rate: f32) -> f32 {
        if self.is_idle() {
            return 0.0;
        }
        if frame >= self.end_frame {
            self.stage = Stage::Release;
        }
        let Some((stage, env)) = self.next_envelope() else {
            *self = Voice::IDLE;
            return 0.0;
        };
        (self.stage, self.env) = (stage, env);
        self.next_glide(sample_rate);
        let vibrato = self.next_vibrato_ratio(sample_rate);
        let (step, second_step) = (self.phase_step * vibrato, self.second_step * vibrato);
        let wave = self.wave(step, second_step);
        advance(&mut self.second_phase, second_step);
        let raw = self.with_breath(wave);
        let sine = sine_under_the_saw(self.phase, self.settings.sine_under);
        advance(&mut self.phase, step);
        self.next_lowpass(raw);
        (self.lowpass + sine) * self.env * self.velocity_gain.now() * self.settings.gain
    }

    fn next_envelope(&self) -> Option<(Stage, f32)> {
        match self.stage {
            Stage::Idle => None,
            Stage::Attack => {
                let env = self.env + self.attack_step;
                Some(if env >= 1.0 { (Stage::Decay, 1.0) } else { (Stage::Attack, env) })
            }
            Stage::Decay => {
                let (env, sustain_level) = (self.env - self.decay_step, self.settings.sustain_level);
                Some(if env <= sustain_level { (Stage::Sustain, sustain_level) } else { (Stage::Decay, env) })
            }
            Stage::Sustain => Some((Stage::Sustain, self.env)),
            Stage::Release => {
                let env = self.env - self.release_step;
                if env <= 0.0 { None } else { Some((Stage::Release, env)) }
            }
        }
    }

    fn next_vibrato_ratio(&mut self, sample_rate: f32) -> f32 {
        if self.settings.vibrato_depth > 0.0 {
            advance(&mut self.vibrato_phase, VIBRATO_HZ / sample_rate);
            self.vibrato_come_in = (self.vibrato_come_in + 1.0 / (VIBRATO_IN_S * sample_rate)).min(1.0);
            ON_PITCH + self.settings.vibrato_depth * self.vibrato_come_in * (TAU * self.vibrato_phase).sin()
        } else {
            ON_PITCH
        }
    }

    fn wave(&self, step: f32, second_step: f32) -> f32 {
        match self.settings.wave {
            Wave::Saw => poly_blep_saw(self.phase, step),
            Wave::TwoSaws { .. } => 0.5 * (poly_blep_saw(self.phase, step) + poly_blep_saw(self.second_phase, second_step)),
            Wave::Pulse { width } => pulse_as_a_saw_less_itself_later(self.phase, width, step),
            Wave::Fm { .. } => (TAU * self.phase + self.fm_bend() * (TAU * self.second_phase).sin()).sin(),
            Wave::Sines { levels } => stacked_sines(levels, self.phase, self.phase_step),
        }
    }

    fn fm_bend(&self) -> f32 {
        self.fm_depth * self.velocity_gain.now() * (FM_BEND_LEFT_ONCE_SETTLED + (1.0 - FM_BEND_LEFT_ONCE_SETTLED) * self.opening_left)
    }

    fn with_breath(&mut self, wave: f32) -> f32 {
        if self.settings.breath > 0.0 {
            wave + self.settings.breath * next_white_noise(&mut self.breath_noise)
        } else {
            wave
        }
    }

    fn next_lowpass(&mut self, raw: f32) {
        self.lowpass += (self.settled_lowpass_coeff + self.lowpass_opening_above_settled * self.opening_left) * (raw - self.lowpass);
        self.opening_left = opening_left_after(self.opening_left, self.opening_left_falls_by);
    }

    const IDLE: Voice = Voice {
        stage: Stage::Idle,
        key: NoteKey {
            track: 0,
            pitch: 0,
            start_tick: 0,
        },
        route: Route::Track(0),
        end_frame: 0,
        phase: 0.0,
        phase_step: 0.0,
        second_phase: 0.0,
        second_step: 0.0,
        pitch: Slide::still(0.0),
        vibrato_phase: 0.0,
        vibrato_come_in: 0.0,
        breath_noise: NEVER_ZERO,
        fm_depth: 0.0,
        velocity_gain: Slide::still(0.0),
        env: 0.0,
        lowpass: 0.0,
        settings: SYNTH,
        attack_step: 0.0,
        decay_step: 0.0,
        release_step: 0.0,
        settled_lowpass_coeff: 0.0,
        lowpass_opening_above_settled: 0.0,
        opening_left: 0.0,
        opening_left_falls_by: 0.0,
    };
}

fn missed_least(voices: &[Voice]) -> usize {
    (0..voices.len())
        .min_by(|&a, &b| {
            let (a, b) = (&voices[a], &voices[b]);
            a.how_missed().cmp(&b.how_missed()).then(a.env.total_cmp(&b.env))
        })
        .unwrap_or(0)
}

pub const TOP_VELOCITY: f32 = MIDI_MAX as f32;

fn velocity_gain_of(velocity: u8) -> f32 {
    velocity as f32 / TOP_VELOCITY
}

fn attack_from(loudness: f32, velocity_gain: f32) -> (Stage, f32) {
    let env = if velocity_gain > 0.0 { loudness / velocity_gain } else { 0.0 };
    if env >= FULL { (Stage::Decay, env) } else { (Stage::Attack, env) }
}

fn settle_steps(glide_frames: u32, sample_rate: f32) -> u32 {
    glide_frames.max((FADE_SECONDS * sample_rate).round() as u32)
}

fn taken_over_from(loudness: f32, own_gain: f32, steps: u32) -> (Stage, f32, Slide) {
    let starting_gain = loudness.max(own_gain);
    let (stage, env) = attack_from(loudness, starting_gain);
    (stage, env, Slide::over(starting_gain, own_gain, steps))
}

fn envelope_within_full(env: f32, velocity_gain: f32) -> (f32, f32) {
    if env > FULL { (FULL, (env * velocity_gain).min(FULL)) } else { (env, velocity_gain) }
}

fn opening_from(opening_left: f32, env: f32) -> f32 {
    opening_left.max(FULL - env.min(FULL))
}

pub fn takes_over(held: Option<NoteKey>, new: NoteKey) -> bool {
    match held {
        None => true,
        Some(held) if new.start_tick == held.start_tick => new.pitch < held.pitch,
        Some(held) => new.start_tick > held.start_tick,
    }
}

fn voice_of_track(voices: &[Voice], track: u32) -> usize {
    voices
        .iter()
        .position(|v| !v.is_idle() && v.key.track == track)
        .or_else(|| voices.iter().position(Voice::is_idle))
        .unwrap_or_else(|| missed_least(voices))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Voicing {
    Chords,
    OneNotePerTrack,
}

pub struct Synth<const VOICES: usize> {
    voices: [Voice; VOICES],
    reached: UsedUpTo,
    sample_rate: f32,
    voicing: Voicing,
}

impl<const VOICES: usize> Synth<VOICES> {
    pub fn new(sample_rate: u32, voicing: Voicing) -> Self {
        Self {
            voices: [Voice::IDLE; VOICES],
            reached: UsedUpTo::NOTHING,
            sample_rate: sample_rate as f32,
            voicing,
        }
    }

    pub fn note_on(&mut self, key: NoteKey, settings: SoundSettings, level_slot: usize, velocity: u8, end_frame: u64, glide_frames: u32) {
        match self.voicing {
            Voicing::Chords => self.strike_a_free_voice(key, settings, level_slot, velocity, end_frame),
            Voicing::OneNotePerTrack => self.take_the_tracks_voice(key, settings, level_slot, velocity, end_frame, glide_frames),
        }
    }

    fn strike_a_free_voice(&mut self, key: NoteKey, settings: SoundSettings, level_slot: usize, velocity: u8, end_frame: u64) {
        if self.holds(key, settings) {
            return;
        }
        let slot = self
            .voices
            .iter()
            .position(Voice::is_idle)
            .unwrap_or_else(|| missed_least(&self.voices));
        let sample_rate = self.sample_rate;
        let voice = self.voice_at(slot);
        *voice = Voice {
            key,
            route: Route::Track(level_slot),
            end_frame,
            ..Voice::IDLE
        };
        voice.strike(key, settings, velocity, sample_rate);
    }

    fn take_the_tracks_voice(&mut self, key: NoteKey, settings: SoundSettings, level_slot: usize, velocity: u8, end_frame: u64, glide_frames: u32) {
        let sample_rate = self.sample_rate;
        let voice = self.voice_at(voice_of_track(&self.voices, key.track));
        if takes_over(voice.held_on(key.track), key) {
            voice.take_over(key, settings, level_slot, velocity, end_frame, settle_steps(glide_frames, sample_rate), sample_rate);
        }
    }

    pub fn glide_on(&mut self, key: NoteKey, settings: SoundSettings, level_slot: usize, velocity: u8, end_frame: u64, glide_frames: u32) {
        let slot = voice_of_track(&self.voices, key.track);
        let voice = &self.voices[slot];
        if self.voicing == Voicing::OneNotePerTrack && voice.can_glide_to(key, settings) && takes_over(voice.held_on(key.track), key) {
            let sample_rate = self.sample_rate;
            self.voice_at(slot).glide_to(key, level_slot, velocity, end_frame, glide_frames, sample_rate);
        } else {
            self.note_on(key, settings, level_slot, velocity, end_frame, glide_frames);
        }
    }

    fn voice_at(&mut self, slot: usize) -> &mut Voice {
        self.reached.mark(slot);
        &mut self.voices[slot]
    }

    fn holds(&self, key: NoteKey, settings: SoundSettings) -> bool {
        self.voices.iter().any(|v| v.is_held() && v.key == key && v.settings == settings)
    }

    pub fn retain(
        &mut self,
        place_of: impl Fn(NoteKey) -> Option<Place>,
        rerouted: impl Fn(Route, u32) -> Route,
    ) {
        for v in self.sounding_mut() {
            match place_of(v.key).filter(|place| v.is_held() && place.settings == v.settings) {
                Some(place) => {
                    v.end_frame = place.end_frame;
                    v.route = v.route.moved_to(place.level_slot);
                }
                None => {
                    v.stage = Stage::Release;
                    v.route = rerouted(v.route, v.key.track);
                }
            }
        }
    }

    pub fn release_key(&mut self, track: u32, pitch: u8) {
        for v in self.voices.iter_mut().filter(|v| v.is_held() && v.key.track == track && v.key.pitch == pitch) {
            v.stage = Stage::Release;
        }
    }

    pub fn release_the_track(&mut self, track: u32) {
        for v in self.sounding_mut().filter(|v| v.key.track == track) {
            v.stage = Stage::Release;
        }
    }

    pub fn reroute(&mut self, rerouted: impl Fn(Route, u32) -> Route) {
        for v in self.sounding_mut() {
            v.route = rerouted(v.route, v.key.track);
        }
    }

    pub fn is_silent(&self) -> bool {
        self.voices.iter().all(Voice::is_idle)
    }

    #[cfg(test)]
    pub fn pitches_on(&self, track: u32) -> impl Iterator<Item = f32> + '_ {
        self.voices.iter().filter(move |v| !v.is_idle() && v.key.track == track).map(|v| v.pitch.now())
    }

    pub fn release_all(&mut self) {
        for v in self.sounding_mut() {
            v.stage = Stage::Release;
        }
    }

    pub fn reset(&mut self) {
        self.voices = [Voice::IDLE; VOICES];
        self.reached = UsedUpTo::NOTHING;
    }

    pub fn next_samples(&mut self, frame: u64) -> impl Iterator<Item = (Route, Stereo)> + '_ {
        let sample_rate = self.sample_rate;
        self.sounding_mut().map(move |voice| (voice.route, Stereo::centred(voice.next_sample(frame, sample_rate))))
    }

    fn sounding_mut(&mut self) -> impl Iterator<Item = &mut Voice> + '_ {
        self.reached.of_mut(&mut self.voices).iter_mut().filter(|v| !v.is_idle())
    }
}

const A4_HZ: f32 = 440.0;
const A4_PITCH: f32 = 69.0;
const SEMITONES_AN_OCTAVE: f32 = 12.0;

fn hz_of(pitch: f32) -> f32 {
    A4_HZ * 2f32.powf((pitch - A4_PITCH) / SEMITONES_AN_OCTAVE)
}

const NO_SECOND_OSCILLATOR: f32 = 0.0;

fn oscillators_against_the_pitch(wave: Wave) -> (f32, f32) {
    match wave {
        Wave::TwoSaws { apart } => (1.0 - apart, 1.0 + apart),
        Wave::Fm { ratio, .. } => (1.0, ratio),
        Wave::Saw | Wave::Pulse { .. } | Wave::Sines { .. } => (1.0, NO_SECOND_OSCILLATOR),
    }
}

fn fm_depth_within_the_ceiling(depth: f32, ratio: f32, hz: f32, sample_rate: f32) -> f32 {
    depth.min(((FM_OVERTONE_CEILING_OF_RATE * sample_rate / hz - 1.0) / ratio - 1.0).max(0.0))
}

const ON_PITCH: f32 = 1.0;

fn pulse_as_a_saw_less_itself_later(phase: f32, width: f32, step: f32) -> f32 {
    let later = if phase + width < 1.0 { phase + width } else { phase + width - 1.0 };
    poly_blep_saw(phase, step) - poly_blep_saw(later, step)
}

fn stacked_sines(levels: [f32; SINE_HARMONICS.len()], phase: f32, unwavering_step: f32) -> f32 {
    let mut sum = 0.0;
    for (times, level) in SINE_HARMONICS.iter().zip(levels) {
        if plays_truly(*times, unwavering_step) {
            sum += level * (TAU * times * phase).sin();
        }
    }
    sum
}

fn plays_truly(harmonic: f32, step: f32) -> bool {
    harmonic * step * FEWEST_SAMPLES_A_CYCLE < 1.0
}

fn sine_under_the_saw(phase: f32, amount: f32) -> f32 {
    if amount > 0.0 { -(TAU * phase).sin() * amount } else { 0.0 }
}

fn opening_left_after(opening_left: f32, opening_left_falls_by: f32) -> f32 {
    if opening_left > SETTLED_BELOW { opening_left * opening_left_falls_by } else { 0.0 }
}

fn breath_seed(key: NoteKey) -> u32 {
    ((key.start_tick as u32).wrapping_mul(2_654_435_761) ^ (u32::from(key.pitch) << 8) ^ (key.track << 16)) | NEVER_ZERO
}

const NEVER_ZERO: u32 = 1;

pub(crate) fn lowpass_coeff_at(hz: f32, sample_rate: f32) -> f32 {
    1.0 - (-TAU * hz / sample_rate).exp()
}

fn next_white_noise(state: &mut u32) -> f32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    *state as f32 / (u32::MAX as f32 / 2.0) - 1.0
}

fn advance(phase: &mut f32, step: f32) {
    *phase += step;
    if *phase >= 1.0 {
        *phase -= 1.0;
    }
}

fn poly_blep_saw(phase: f32, step: f32) -> f32 {
    let mut value = 2.0 * phase - 1.0;
    if phase < step {
        let t = phase / step;
        value -= t + t - t * t - 1.0;
    } else if phase > 1.0 - step {
        let t = (phase - 1.0) / step;
        value -= t * t + t + t + 1.0;
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASS: SoundSettings = Sound::Bass.default_settings().unwrap();

    fn voice(stage: Stage, env: f32) -> Voice {
        Voice {
            stage,
            env,
            attack_step: 0.25,
            decay_step: 0.25,
            release_step: 0.25,
            settings: SoundSettings { sustain_level: 0.5, ..SYNTH },
            ..Voice::IDLE
        }
    }

    #[test]
    fn an_attack_rises_by_its_step_and_on_reaching_full_moves_on_to_the_decay() {
        assert_eq!(voice(Stage::Attack, 0.5).next_envelope(), Some((Stage::Attack, 0.75)));
        assert_eq!(voice(Stage::Attack, 0.75).next_envelope(), Some((Stage::Decay, 1.0)));
        assert_eq!(voice(Stage::Attack, 0.9).next_envelope(), Some((Stage::Decay, 1.0)));
    }

    #[test]
    fn a_decay_falls_by_its_step_and_on_reaching_the_sustain_level_holds_there() {
        assert_eq!(voice(Stage::Decay, 1.0).next_envelope(), Some((Stage::Decay, 0.75)));
        assert_eq!(voice(Stage::Decay, 0.75).next_envelope(), Some((Stage::Sustain, 0.5)));
        assert_eq!(voice(Stage::Decay, 0.6).next_envelope(), Some((Stage::Sustain, 0.5)));
        assert_eq!(voice(Stage::Sustain, 0.5).next_envelope(), Some((Stage::Sustain, 0.5)));
    }

    #[test]
    fn a_release_falls_by_its_step_and_is_over_once_it_reaches_silence() {
        assert_eq!(voice(Stage::Release, 0.5).next_envelope(), Some((Stage::Release, 0.25)));
        assert_eq!(voice(Stage::Release, 0.25).next_envelope(), None);
        assert_eq!(voice(Stage::Idle, 0.0).next_envelope(), None);
    }

    #[test]
    fn a_voice_past_its_notes_end_releases_and_once_released_is_idle_and_silent() {
        let mut releasing = Voice { end_frame: 10, ..voice(Stage::Sustain, 0.5) };
        releasing.next_sample(10, 48_000.0);
        assert_eq!((releasing.stage, releasing.env), (Stage::Release, 0.25));
        assert_eq!(releasing.next_sample(11, 48_000.0), 0.0);
        assert_eq!(releasing.stage, Stage::Idle);
    }

    #[test]
    fn a_notes_start_falls_by_its_closing_until_all_but_settled_and_then_is_gone() {
        assert_eq!(opening_left_after(1.0, 0.5), 0.5);
        assert_eq!(opening_left_after(2.0 * SETTLED_BELOW, 0.5), SETTLED_BELOW);
        assert_eq!(opening_left_after(SETTLED_BELOW, 0.5), 0.0);
    }

    #[test]
    fn a_notes_breath_is_seeded_the_same_every_time_another_for_another_track_and_never_zero() {
        let key = NoteKey { track: 1, pitch: 60, start_tick: 960 };
        assert_eq!(breath_seed(key), breath_seed(key));
        assert_ne!(breath_seed(key), breath_seed(NoteKey { track: 2, ..key }));
        assert_ne!(breath_seed(NoteKey { track: 0, pitch: 0, start_tick: 0 }), 0);
    }

    #[test]
    fn the_voice_stolen_is_one_faded_out_then_the_quietest_dying_away_then_the_quietest_held() {
        let mut voices = [voice(Stage::Sustain, 0.5); CHORD_VOICES];
        voices[3] = voice(Stage::Attack, 0.0);
        voices[5] = voice(Stage::Sustain, 0.3);
        assert_eq!(missed_least(&voices), 3);
        voices[7] = voice(Stage::Release, 0.9);
        voices[9] = voice(Stage::Release, 0.4);
        assert_eq!(missed_least(&voices), 9);
        voices[11] = voice(Stage::Sustain, 0.0);
        assert_eq!(missed_least(&voices), 11);
    }

    #[test]
    fn a_half_wide_pulse_is_a_square_low_for_the_first_half_and_high_for_the_second() {
        assert_eq!(pulse_as_a_saw_less_itself_later(0.25, 0.5, 0.001), -1.0);
        assert_eq!(pulse_as_a_saw_less_itself_later(0.75, 0.5, 0.001), 1.0);
    }

    #[test]
    fn a_harmonic_plays_only_while_a_cycle_of_it_is_enough_samples() {
        assert!(plays_truly(1.0, 0.1));
        assert!(!plays_truly(4.0, 0.1));
        assert!(!plays_truly(6.0, 0.1));
    }

    #[test]
    fn the_sine_under_the_saw_falls_from_zero_as_the_saw_rises_from_its_lowest() {
        assert_eq!(sine_under_the_saw(0.25, 0.5), -0.5);
        assert_eq!(sine_under_the_saw(0.25, 0.0), 0.0);
        assert_eq!(poly_blep_saw(0.25, 0.001), -0.5);
    }

    #[test]
    fn every_fm_wave_is_bent_by_a_whole_number_times_its_pitch_so_that_the_note_keeps_its_pitch() {
        for settings in saw_core::SOUNDS.into_iter().filter_map(Sound::default_settings) {
            if let Wave::Fm { ratio, .. } = settings.wave {
                assert_eq!(ratio, ratio.round(), "{settings:?}");
            }
        }
    }

    #[test]
    fn a_high_fm_note_is_bent_less_so_that_its_overtones_stop_at_the_ceiling() {
        let (depth, ratio, sample_rate) = (3.0, 4.0, 48_000.0);
        let low = hz_of(57.0);
        assert_eq!(fm_depth_within_the_ceiling(depth, ratio, low, sample_rate), depth);
        let high = hz_of(96.0);
        let bent = fm_depth_within_the_ceiling(depth, ratio, high, sample_rate);
        assert!(bent < depth);
        let highest_overtone = high * (1.0 + ratio * (bent + 1.0));
        assert!((highest_overtone / (FM_OVERTONE_CEILING_OF_RATE * sample_rate) - 1.0).abs() < 1e-5);
        assert_eq!(fm_depth_within_the_ceiling(depth, ratio, hz_of(127.0), sample_rate), 0.0);
    }

    const HELD: NoteKey = NoteKey { track: 1, pitch: 40, start_tick: 960 };
    const GLIDE_STEPS: u32 = 50;
    const SAMPLE_RATE: f32 = 1_000.0;

    #[test]
    fn a_note_takes_over_from_one_that_started_before_it_whatever_its_pitch() {
        assert!(takes_over(None, HELD));
        assert!(takes_over(Some(HELD), NoteKey { start_tick: 961, pitch: 20, ..HELD }));
        assert!(takes_over(Some(HELD), NoteKey { start_tick: 961, pitch: 60, ..HELD }));
        assert!(!takes_over(Some(HELD), NoteKey { start_tick: 959, pitch: 60, ..HELD }));
        assert!(!takes_over(Some(HELD), NoteKey { start_tick: 959, pitch: 20, ..HELD }));
    }

    #[test]
    fn of_notes_that_start_together_the_lowest_is_kept_whatever_order_they_come_in() {
        assert!(takes_over(Some(HELD), NoteKey { pitch: 39, ..HELD }));
        assert!(!takes_over(Some(HELD), NoteKey { pitch: 41, ..HELD }));
        assert!(!takes_over(Some(HELD), HELD));
    }

    #[test]
    fn a_note_taking_over_starts_its_attack_as_loud_as_the_voice_was() {
        assert_eq!(attack_from(0.0, 0.5), (Stage::Attack, 0.0));
        assert_eq!(attack_from(0.4, 0.8), (Stage::Attack, 0.5));
        assert_eq!(attack_from(0.4, 0.4), (Stage::Decay, 1.0));
        assert_eq!(attack_from(0.6, 0.4), (Stage::Decay, 1.5));
        assert_eq!(attack_from(0.4, 0.0), (Stage::Attack, 0.0));
    }

    #[test]
    fn a_note_taking_over_from_a_voice_louder_than_it_starts_full_at_that_loudness_and_slides_to_its_own_and_otherwise_attacks_from_it() {
        assert_eq!(taken_over_from(0.8, 0.25, GLIDE_STEPS), (Stage::Decay, 1.0, Slide::over(0.8, 0.25, GLIDE_STEPS)));
        assert_eq!(taken_over_from(0.2, 1.0, GLIDE_STEPS), (Stage::Attack, 0.2, Slide::over(1.0, 1.0, GLIDE_STEPS)));
        assert_eq!(taken_over_from(0.5, 0.5, GLIDE_STEPS), (Stage::Decay, 1.0, Slide::over(0.5, 0.5, GLIDE_STEPS)));
        assert_eq!(taken_over_from(0.0, 0.5, GLIDE_STEPS), (Stage::Attack, 0.0, Slide::over(0.5, 0.5, GLIDE_STEPS)));
        assert_eq!(taken_over_from(0.8, 0.25, 0).2.now(), 0.25);
    }

    const A_FADE_AT_48_KHZ: u32 = 960;
    const A_FADE_AT_44_1_KHZ: u32 = 882;

    #[test]
    fn a_take_over_settles_over_the_glide_time_but_never_faster_than_a_fade() {
        assert_eq!(settle_steps(2_400, 48_000.0), 2_400);
        assert_eq!(settle_steps(0, 48_000.0), A_FADE_AT_48_KHZ);
        assert_eq!(settle_steps(0, 44_100.0), A_FADE_AT_44_1_KHZ);
    }

    #[test]
    fn an_envelope_over_full_goes_into_the_velocity_gain_before_a_glide_and_the_loudness_never_passes_full() {
        assert_eq!(envelope_within_full(0.5, 0.8), (0.5, 0.8));
        assert_eq!(envelope_within_full(1.0, 0.8), (1.0, 0.8));
        assert_eq!(envelope_within_full(2.0, 0.25), (1.0, 0.5));
        assert_eq!(envelope_within_full(102.0, 1.0), (1.0, 1.0));
    }

    #[test]
    fn a_note_taking_over_opens_the_filter_again_as_far_as_its_attack_has_to_rise() {
        assert_eq!(opening_from(0.0, 0.0), 1.0);
        assert_eq!(opening_from(0.0, 0.75), 0.25);
        assert_eq!(opening_from(0.5, 0.75), 0.5);
        assert_eq!(opening_from(0.0, 1.5), 0.0);
    }

    #[test]
    fn a_slide_moves_evenly_one_step_at_a_time_and_lands_exactly_on_its_end() {
        let steps: Vec<f32> = std::iter::successors(Some(Slide::over(1.0, 4.0, 3)), |s| Some(s.stepped())).take(5).map(Slide::now).collect();

        assert_eq!(steps, vec![1.0, 2.0, 3.0, 4.0, 4.0]);
        assert!(!Slide::over(1.0, 4.0, 3).stepped().stepped().stepped().is_moving());
    }

    #[test]
    fn a_still_slide_and_a_slide_of_no_steps_are_where_they_end() {
        assert_eq!(Slide::still(2.5).now(), 2.5);
        assert_eq!(Slide::still(2.5).stepped(), Slide::still(2.5));
        assert_eq!(Slide::over(1.0, 4.0, 0).now(), 4.0);
        assert!(!Slide::over(1.0, 4.0, 0).is_moving());
    }

    #[test]
    fn a_voice_gliding_to_a_note_keeps_its_envelope_and_filter_and_slides_its_pitch_and_velocity_over_the_glide_time() {
        let held = Voice { key: HELD, pitch: Slide::still(40.0), velocity_gain: Slide::still(0.5), opening_left: 0.25, ..voice(Stage::Sustain, 0.5) };
        let to = NoteKey { pitch: 52, start_tick: 1_920, ..HELD };
        let mut gliding = held;

        gliding.glide_to(to, 3, 127, 99, GLIDE_STEPS, SAMPLE_RATE);

        assert_eq!((gliding.stage, gliding.env, gliding.opening_left), (Stage::Sustain, 0.5, 0.25));
        assert_eq!((gliding.key, gliding.route, gliding.end_frame), (to, Route::Track(3), 99));
        assert_eq!(gliding.pitch, Slide::over(40.0, 52.0, GLIDE_STEPS));
        assert_eq!(gliding.velocity_gain, Slide::over(0.5, 1.0, GLIDE_STEPS));
    }

    #[test]
    fn a_voice_gliding_again_part_way_through_a_glide_slides_on_from_where_it_has_got_to() {
        let half_way = |slide: Slide| (0..GLIDE_STEPS / 2).fold(slide, |slide, _| slide.stepped());
        let mut gliding = Voice {
            key: HELD,
            pitch: half_way(Slide::over(40.0, 52.0, GLIDE_STEPS)),
            velocity_gain: half_way(Slide::over(0.5, 1.0, GLIDE_STEPS)),
            ..voice(Stage::Sustain, 0.5)
        };

        gliding.glide_to(NoteKey { pitch: 45, start_tick: 1_920, ..HELD }, 3, 0, 99, GLIDE_STEPS, SAMPLE_RATE);

        assert_eq!(gliding.pitch, Slide::over(46.0, 45.0, GLIDE_STEPS));
        assert_eq!(gliding.velocity_gain, Slide::over(0.75, 0.0, GLIDE_STEPS));
    }

    #[test]
    fn a_voice_gliding_over_no_steps_is_tuned_to_the_new_note_at_once_and_keeps_its_envelope_and_filter() {
        let mut held = Voice { key: HELD, opening_left: 0.25, ..voice(Stage::Sustain, 0.5) };
        held.strike(HELD, BASS, 100, SAMPLE_RATE);
        (held.stage, held.env, held.opening_left) = (Stage::Sustain, 0.5, 0.25);
        let to = NoteKey { pitch: 52, start_tick: 1_920, ..HELD };
        let mut struck_there = held;
        struck_there.strike(to, BASS, 100, SAMPLE_RATE);
        let mut gliding = held;

        gliding.glide_to(to, 3, 100, 99, 0, SAMPLE_RATE);

        assert_eq!((gliding.phase_step, gliding.second_step, gliding.fm_depth), (struck_there.phase_step, struck_there.second_step, struck_there.fm_depth));
        assert_eq!((gliding.stage, gliding.env, gliding.opening_left), (Stage::Sustain, 0.5, 0.25));
        assert!(!gliding.pitch.is_moving() && !gliding.velocity_gain.is_moving());
    }

    #[test]
    fn a_voice_glides_only_from_a_note_it_holds_on_the_same_track_with_the_same_settings() {
        let held = Voice { key: HELD, ..voice(Stage::Sustain, 0.5) };
        let next = NoteKey { start_tick: 1_920, ..HELD };

        assert!(held.can_glide_to(next, held.settings));
        assert!(!held.can_glide_to(next, BASS));
        assert!(!held.can_glide_to(NoteKey { track: 2, ..next }, held.settings));
        assert!(!Voice { stage: Stage::Release, ..held }.can_glide_to(next, held.settings));
        assert!(!Voice::IDLE.can_glide_to(next, held.settings));
    }

    const HELD_UNTIL_LET_GO: u64 = u64::MAX;
    const MIDDLING: u8 = 100;
    const NO_GLIDE: u32 = 0;

    fn holding(keys: &[NoteKey]) -> Synth<4> {
        let mut synth = Synth::new(SAMPLE_RATE as u32, Voicing::Chords);
        for &key in keys {
            synth.note_on(key, SYNTH, 0, MIDDLING, HELD_UNTIL_LET_GO, NO_GLIDE);
        }
        synth
    }

    fn stages(synth: &Synth<4>) -> Vec<Stage> {
        synth.voices.iter().map(|v| v.stage).collect()
    }

    #[test]
    fn a_key_up_releases_only_the_voices_held_for_its_pitch_on_its_track() {
        let pressed_again = NoteKey { start_tick: 2_000, ..HELD };
        let other_pitch = NoteKey { pitch: 41, ..HELD };
        let other_track = NoteKey { track: 2, ..HELD };
        let mut synth = holding(&[HELD, pressed_again, other_pitch, other_track]);

        synth.release_key(HELD.track, HELD.pitch);

        assert_eq!(stages(&synth), vec![Stage::Release, Stage::Release, Stage::Attack, Stage::Attack]);
        assert!(!synth.is_silent());
    }

    #[test]
    fn rerouting_moves_every_sounding_voice_and_a_synth_with_no_voice_sounding_is_silent() {
        let mut synth = holding(&[HELD, NoteKey { track: 2, ..HELD }]);
        synth.release_key(HELD.track, HELD.pitch);

        synth.reroute(|route, track| if track == HELD.track { Route::AS_HEARD } else { route.moved_to(3) });

        let routes: Vec<Route> = synth.voices.iter().take(2).map(|v| v.route).collect();
        assert_eq!(routes, vec![Route::AS_HEARD, Route::Track(3)]);
        assert_eq!(synth.voices[2].route, Route::Track(0), "an idle voice is left alone");
        assert!(Synth::<4>::new(SAMPLE_RATE as u32, Voicing::Chords).is_silent());
    }

    #[test]
    fn a_track_keeps_to_the_voice_sounding_its_note_else_takes_an_idle_one_else_the_one_missed_least() {
        let sounding = |track: u32, stage: Stage, env: f32| Voice { key: NoteKey { track, ..HELD }, ..voice(stage, env) };
        let mut voices = [sounding(5, Stage::Sustain, 0.5), Voice::IDLE, sounding(7, Stage::Release, 0.2), Voice::IDLE];
        assert_eq!(voice_of_track(&voices, 7), 2);
        assert_eq!(voice_of_track(&voices, 9), 1);
        voices[1] = sounding(8, Stage::Sustain, 0.5);
        voices[3] = sounding(6, Stage::Sustain, 0.5);
        assert_eq!(voice_of_track(&voices, 9), 2);
    }
}
