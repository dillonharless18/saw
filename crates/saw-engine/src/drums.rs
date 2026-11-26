//! The drum kit: eight pads, each synthesised in the manner of an 808.
//! A hit is a one-shot: it is struck, and rings until it has died away.
//! A fixed pool of hits, so striking one never allocates on the audio thread.

use std::f32::consts::TAU;

use saw_core::Pad;

use crate::synth::NoteKey;

/// The most hits that can ring at once, over every drum track.
const HITS: usize = 16;
/// Quieter than this, a hit is over.
const SILENT: f32 = 1e-4;
/// How long a hit takes to reach full strength: just enough not to click.
const ATTACK_S: f32 = 0.001;
/// How long a hat that is cut off, or a hit whose place is taken, takes to go.
const CUT_S: f32 = 0.004;

/// How loud each pad is against the others, at full velocity. Kept well
/// down: nothing limits the engine's output yet, and a full downbeat of the
/// kit has to leave room for everything else that is playing.
fn loudness(pad: Pad) -> f32 {
    match pad {
        Pad::Kick => 0.28,
        Pad::Snare => 0.20,
        Pad::Clap => 0.20,
        Pad::LowTom | Pad::MidTom | Pad::HighTom => 0.22,
        Pad::ClosedHat => 0.10,
        Pad::OpenHat => 0.06,
    }
}

/// A two-pole filter (a state-variable one, in the form that stays stable
/// at any pitch): from one input it gives what lies below its pitch, a band
/// around it, and what lies above. Its numbers are worked out once, off the
/// audio thread's hot path.
#[derive(Clone, Copy)]
struct TwoPole {
    a1: f32,
    a2: f32,
    a3: f32,
    /// How wide its band is: 1 / resonance.
    k: f32,
}

/// What a two-pole filter gives for one input.
struct Parts {
    band: f32,
    high: f32,
}

impl TwoPole {
    fn new(hz: f32, resonance: f32, sample_rate: f32) -> Self {
        let g = (std::f32::consts::PI * hz / sample_rate).tan();
        let k = 1.0 / resonance;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        Self { a1, a2, a3: g * a2, k }
    }

    /// Put `input` through, with `memory` what this use of the filter remembers.
    fn run(&self, memory: &mut [f32; 2], input: f32) -> Parts {
        let v3 = input - memory[1];
        let v1 = self.a1 * memory[0] + self.a2 * v3;
        let v2 = memory[1] + self.a2 * memory[0] + self.a3 * v3;
        memory[0] = 2.0 * v1 - memory[0];
        memory[1] = 2.0 * v2 - memory[1];
        Parts {
            band: v1,
            high: input - self.k * v1 - v2,
        }
    }
}

// The kick: a sine that falls from a thump to a low note.
const KICK_HZ: f32 = 48.0;
const KICK_DROP_HZ: f32 = 120.0;
const KICK_DROP_S: f32 = 0.03;
const KICK_DECAY_S: f32 = 0.14;

// The toms: the kick's idea, higher and with less of a fall.
const TOM_DROP: f32 = 0.5;
const TOM_DROP_S: f32 = 0.04;
const TOM_DECAY_S: f32 = 0.11;
fn tom_hz(pad: Pad) -> f32 {
    match pad {
        Pad::LowTom => 95.0,
        Pad::MidTom => 135.0,
        _ => 185.0,
    }
}

// The snare: two short tones (the drum's skin) under noise (its wires).
const SNARE_TONES_HZ: [f32; 2] = [185.0, 330.0];
const SNARE_TONE_DECAY_S: f32 = 0.05;
const SNARE_NOISE_DECAY_S: f32 = 0.09;
const SNARE_NOISE_ABOVE_HZ: f32 = 1_800.0;

// The clap: a band of noise in three quick bursts, then a tail.
const CLAP_HZ: f32 = 1_100.0;
/// How narrow the clap's band is.
const CLAP_RESONANCE: f32 = 2.5;
const CLAP_BURST_S: f32 = 0.011;
const CLAP_BURSTS: f32 = 3.0;
const CLAP_BURST_DECAY_S: f32 = 0.004;
const CLAP_TAIL_DECAY_S: f32 = 0.06;
/// A narrow band is a small part of the noise: this brings the clap back up beside the other pads.
const CLAP_MAKE_UP: f32 = 1.2;

// The hats: six square waves at pitches that agree on nothing, with all but
// the top of them taken away, so that what is left is their clashing
// overtones: a sizzle, not a note.
const HAT_HZ: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];
/// The hat's squares are played this much higher than the 808's own.
const HAT_TUNING: f32 = 2.0;
/// Everything below this goes, steeply (the filter is used twice over).
const HAT_ABOVE_HZ: f32 = 7_000.0;
const HAT_RESONANCE: f32 = 0.7;
/// The filter leaves little of the squares: this brings the hat back up beside the other pads.
const HAT_MAKE_UP: f32 = 6.0;
const CLOSED_HAT_DECAY_S: f32 = 0.022;
const OPEN_HAT_DECAY_S: f32 = 0.16;

/// One hit ringing.
#[derive(Clone, Copy)]
struct Hit {
    ringing: bool,
    pad: Pad,
    /// The note it was struck for.
    key: NoteKey,
    /// Which of the levels handed to `next_sample` is its track's.
    level_slot: usize,
    /// The level it dies away at once its track is gone (see `PolySynth::retain`).
    last_level: Option<f32>,
    /// How hard it was struck, with its pad's loudness.
    strength: f32,
    /// Samples since it was struck.
    age: u32,
    /// Where each of its oscillators is in its cycle, 0..1.
    phases: [f32; 6],
    /// Its noise: a number shuffled each sample.
    noise: u32,
    /// What its filters remember: two filters' worth.
    filter: [[f32; 2]; 2],
    /// 1 while it rings freely; falling to 0 once it is cut off.
    held: f32,
    cut: bool,
    /// What it last added to the mix, at its track's level.
    last: f32,
    /// What was left in the mix of the hit whose place it took (at that
    /// hit's own track's level), fading out under it, and how much of that
    /// goes each sample.
    before: f32,
    before_step: f32,
}

impl Hit {
    const NONE: Hit = Hit {
        ringing: false,
        pad: Pad::Kick,
        key: NoteKey {
            track: 0,
            pitch: 0,
            start_tick: 0,
        },
        level_slot: 0,
        last_level: None,
        strength: 0.0,
        age: 0,
        phases: [0.0; 6],
        noise: 0,
        filter: [[0.0; 2]; 2],
        held: 1.0,
        cut: false,
        last: 0.0,
        before: 0.0,
        before_step: 0.0,
    };

    /// The next number of its noise, -1..1 (a xorshift: the same every time a pad is struck).
    fn next_noise(&mut self) -> f32 {
        let mut x = self.noise;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.noise = x;
        x as f32 / (u32::MAX as f32 / 2.0) - 1.0
    }

    /// A sine from oscillator `which`, playing `hz`.
    fn sine(&mut self, which: usize, hz: f32, sample_rate: f32) -> f32 {
        let value = (TAU * self.phases[which]).sin();
        self.phases[which] = (self.phases[which] + hz / sample_rate).fract();
        value
    }

    /// A square wave from oscillator `which`, playing `hz`.
    fn square(&mut self, which: usize, hz: f32, sample_rate: f32) -> f32 {
        let value = if self.phases[which] < 0.5 { 1.0 } else { -1.0 };
        self.phases[which] = (self.phases[which] + hz / sample_rate).fract();
        value
    }

    /// The pad's sound at this moment, and how much of it there is left (1 at the strike, falling).
    fn voice(&mut self, kit: &Tuning) -> Voiced {
        let t = self.age as f32 / kit.sample_rate;
        match self.pad {
            Pad::Kick => self.kick(t, kit.sample_rate),
            Pad::LowTom | Pad::MidTom | Pad::HighTom => self.tom(t, kit.sample_rate),
            Pad::Snare => self.snare(t, kit),
            Pad::Clap => self.clap(t, kit),
            Pad::ClosedHat | Pad::OpenHat => self.hat(t, kit),
        }
    }

    fn kick(&mut self, t: f32, sample_rate: f32) -> Voiced {
        let hz = KICK_HZ + KICK_DROP_HZ * fall(t, KICK_DROP_S);
        Voiced { sound: self.sine(0, hz, sample_rate), left: fall(t, KICK_DECAY_S) }
    }

    fn tom(&mut self, t: f32, sample_rate: f32) -> Voiced {
        let hz = tom_hz(self.pad) * (1.0 + TOM_DROP * fall(t, TOM_DROP_S));
        Voiced { sound: self.sine(0, hz, sample_rate), left: fall(t, TOM_DECAY_S) }
    }

    fn snare(&mut self, t: f32, kit: &Tuning) -> Voiced {
        let sample_rate = kit.sample_rate;
        let tones = 0.6 * self.sine(0, SNARE_TONES_HZ[0], sample_rate) + 0.4 * self.sine(1, SNARE_TONES_HZ[1], sample_rate);
        let wires = self.wires(kit);
        // The skin's tones die sooner than the wires; the hit lasts as long as the wires do.
        let wires_left = fall(t, SNARE_NOISE_DECAY_S);
        let tones_against_wires = (-t * (1.0 / SNARE_TONE_DECAY_S - 1.0 / SNARE_NOISE_DECAY_S)).exp();
        Voiced { sound: 0.5 * tones * tones_against_wires + 0.7 * wires, left: wires_left }
    }

    fn wires(&mut self, kit: &Tuning) -> f32 {
        let raw = self.next_noise();
        self.filter[0][0] += kit.snare_low * (raw - self.filter[0][0]);
        raw - self.filter[0][0]
    }

    fn clap(&mut self, t: f32, kit: &Tuning) -> Voiced {
        let raw = self.next_noise();
        let band = kit.clap_band.run(&mut self.filter[0], raw).band;
        Voiced { sound: CLAP_MAKE_UP * band, left: clap_left(t) }
    }

    fn hat(&mut self, t: f32, kit: &Tuning) -> Voiced {
        let mut metal = 0.0;
        for (which, hz) in HAT_HZ.iter().enumerate() {
            metal += self.square(which, hz * HAT_TUNING, kit.sample_rate);
        }
        let once = kit.hat_high.run(&mut self.filter[0], metal / HAT_HZ.len() as f32).high;
        let twice = kit.hat_high.run(&mut self.filter[1], once).high;
        let decay = if self.pad == Pad::ClosedHat { CLOSED_HAT_DECAY_S } else { OPEN_HAT_DECAY_S };
        Voiced { sound: HAT_MAKE_UP * twice, left: fall(t, decay) }
    }

    fn left_in_the_mix(&self) -> f32 {
        if self.ringing { self.last + self.before } else { 0.0 }
    }

    fn is_open_hat_ringing_on(&self, track: u32) -> bool {
        self.ringing && self.pad == Pad::OpenHat && self.key.track == track
    }

    fn next_sample(&mut self, kit: &Tuning, levels: &[f32]) -> f32 {
        let Voiced { sound, left } = self.voice(kit);
        let attack = (self.age as f32 * kit.attack_step).min(1.0);
        if self.cut {
            self.held = (self.held - kit.cut_step).max(0.0);
        }
        self.before = faded(self.before, self.before_step);
        let level = self.last_level.unwrap_or(levels[self.level_slot]);
        self.last = sound * left * attack * self.held * self.strength * level;
        self.age += 1;
        let added = self.last + self.before;
        if is_over(left, self.held, self.before) {
            *self = Hit::NONE;
        }
        added
    }
}

struct Voiced {
    sound: f32,
    left: f32,
}

fn fall(t: f32, seconds: f32) -> f32 {
    (-t / seconds).exp()
}

fn clap_left(t: f32) -> f32 {
    let bursts_end = CLAP_BURST_S * CLAP_BURSTS;
    if t < bursts_end {
        (-(t % CLAP_BURST_S) / CLAP_BURST_DECAY_S).exp()
    } else {
        (-(t - bursts_end) / CLAP_TAIL_DECAY_S).exp()
    }
}

fn faded(before: f32, step: f32) -> f32 {
    if before.abs() <= step { 0.0 } else { before - before.signum() * step }
}

fn is_over(left: f32, held: f32, before: f32) -> bool {
    (left < SILENT || held == 0.0) && before == 0.0
}

fn place_for(hits: &[Hit; HITS], pad: Pad, track: u32) -> usize {
    hits.iter()
        .position(|hit| hit.ringing && hit.pad == pad && hit.key.track == track)
        .or_else(|| hits.iter().position(|hit| !hit.ringing))
        // Every hit is ringing: the one that has rung longest gives way.
        .unwrap_or_else(|| (0..HITS).max_by_key(|&i| hits[i].age).unwrap_or(0))
}

/// What the kit works out once for its sample rate.
struct Tuning {
    sample_rate: f32,
    /// How much of the way the snare's low part follows its noise each sample.
    snare_low: f32,
    clap_band: TwoPole,
    hat_high: TwoPole,
    /// How much of the way to full strength a hit comes each sample.
    attack_step: f32,
    /// How much a cut hit, or what was left of a replaced one, falls each sample.
    cut_step: f32,
}

pub struct DrumKit {
    hits: [Hit; HITS],
    tuning: Tuning,
}

impl DrumKit {
    pub fn new(sample_rate: u32) -> Self {
        let sr = sample_rate as f32;
        Self {
            hits: [Hit::NONE; HITS],
            tuning: Tuning {
                sample_rate: sr,
                snare_low: 1.0 - (-TAU * SNARE_NOISE_ABOVE_HZ / sr).exp(),
                clap_band: TwoPole::new(CLAP_HZ, CLAP_RESONANCE, sr),
                hat_high: TwoPole::new(HAT_ABOVE_HZ.min(0.45 * sr), HAT_RESONANCE, sr),
                attack_step: 1.0 / (ATTACK_S * sr),
                cut_step: 1.0 / (CUT_S * sr),
            },
        }
    }

    /// Strike `pad` for the note `key`, heard at its track's level (the one
    /// at `level_slot`). The pad starts afresh if that track's is still
    /// ringing, and a closed hat cuts off its track's open hat.
    pub fn strike(&mut self, pad: Pad, key: NoteKey, level_slot: usize, velocity: u8) {
        if pad == Pad::ClosedHat {
            self.cut_the_open_hats_of(key.track);
        }
        let place = place_for(&self.hits, pad, key.track);
        // What it replaces fades out under it, as loud in the mix as it was.
        let before = self.hits[place].left_in_the_mix();
        self.hits[place] = Hit {
            ringing: true,
            pad,
            key,
            level_slot,
            strength: loudness(pad) * velocity as f32 / 127.0,
            // Any number but 0, and the same each time: a pad sounds the same whenever it is struck.
            noise: 0x9E37_79B9,
            before,
            before_step: before.abs() * self.tuning.cut_step,
            ..Hit::NONE
        };
    }

    fn cut_the_open_hats_of(&mut self, track: u32) {
        for hit in self.hits.iter_mut() {
            // Not one struck at this same moment: that one was asked for along with this.
            if hit.is_open_hat_ringing_on(track) && hit.age > 0 {
                hit.cut = true;
            }
        }
    }

    /// A new sequence has been loaded: each ringing hit keeps to its own
    /// track's level. `slot_of(track)` is that track's slot now, or `None`
    /// if the track is gone, in which case the hit dies away at the level
    /// its track had (`levels_before`, by the slots as they were).
    pub fn retain(&mut self, slot_of: impl Fn(u32) -> Option<usize>, levels_before: &[f32]) {
        for hit in self.hits.iter_mut().filter(|hit| hit.ringing) {
            match slot_of(hit.key.track) {
                Some(level_slot) => hit.level_slot = level_slot,
                None => hit.last_level = hit.last_level.or(Some(levels_before[hit.level_slot])),
            }
        }
    }

    /// Silence everything immediately.
    pub fn reset(&mut self) {
        self.hits = [Hit::NONE; HITS];
    }

    /// One mono sample: every ringing hit, each at its track's level in `levels`.
    pub fn next_sample(&mut self, levels: &[f32]) -> f32 {
        let mut mix = 0.0;
        for hit in self.hits.iter_mut().filter(|hit| hit.ringing) {
            mix += hit.next_sample(&self.tuning, levels);
        }
        mix
    }
}
