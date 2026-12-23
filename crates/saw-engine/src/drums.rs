use crate::used_up_to::UsedUpTo;
use std::f32::consts::TAU;

use saw_core::Pad;

use crate::gains::Gains;
use crate::route::{LeftBy, Route};
use crate::stereo::Stereo;
use crate::synth::{NoteKey, TOP_VELOCITY, lowpass_coeff_at};

const HITS: usize = 16;
const OVER_BELOW: f32 = 1e-4;
const ATTACK_S: f32 = 0.001;
const CUT_S: f32 = 0.004;
const SAME_NOISE_EVERY_STRIKE: u32 = 0x9E37_79B9;
const HIGHEST_FILTER_SHARE_OF_RATE: f32 = 0.45;

fn loudness(pad: Pad) -> f32 {
    match pad {
        Pad::Kick => 0.28,
        Pad::Rim | Pad::Snare | Pad::Clap => 0.20,
        Pad::LowTom | Pad::MidTom | Pad::HighTom => 0.22,
        Pad::ClosedHat => 0.10,
        Pad::OpenHat => 0.06,
        Pad::Crash | Pad::China | Pad::Splash => 0.10,
        Pad::Ride => 0.08,
        Pad::Tambourine => 0.10,
        Pad::Cowbell => 0.12,
        Pad::Clave => 0.16,
        Pad::HighBongo | Pad::LowBongo | Pad::HighConga | Pad::LowConga | Pad::HighTimbale | Pad::LowTimbale => 0.20,
        Pad::Shaker => 0.09,
    }
}

#[derive(Clone, Copy)]
struct StateVariableFilter {
    a1: f32,
    a2: f32,
    a3: f32,
    band_width: f32,
}

struct FilterParts {
    band: f32,
    high: f32,
}

impl StateVariableFilter {
    fn new(hz: f32, resonance: f32, sample_rate: f32) -> Self {
        let g = (std::f32::consts::PI * hz / sample_rate).tan();
        let band_width = 1.0 / resonance;
        let a1 = 1.0 / (1.0 + g * (g + band_width));
        let a2 = g * a1;
        Self { a1, a2, a3: g * a2, band_width }
    }

    fn run(&self, memory: &mut [f32; 2], input: f32) -> FilterParts {
        let v3 = input - memory[1];
        let v1 = self.a1 * memory[0] + self.a2 * v3;
        let v2 = memory[1] + self.a2 * memory[0] + self.a3 * v3;
        memory[0] = 2.0 * v1 - memory[0];
        memory[1] = 2.0 * v2 - memory[1];
        FilterParts {
            band: v1,
            high: input - self.band_width * v1 - v2,
        }
    }
}

const KICK_HZ: f32 = 48.0;
const KICK_DROP_HZ: f32 = 120.0;
const KICK_DROP_S: f32 = 0.03;
const KICK_DECAY_S: f32 = 0.14;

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

const SNARE_TONES_HZ: [f32; 2] = [185.0, 330.0];
const SNARE_TONE_DECAY_S: f32 = 0.05;
const SNARE_NOISE_DECAY_S: f32 = 0.09;
const SNARE_NOISE_ABOVE_HZ: f32 = 1_800.0;

const CLAP_HZ: f32 = 1_100.0;
const CLAP_RESONANCE: f32 = 2.5;
const CLAP_BURST_S: f32 = 0.011;
const CLAP_BURSTS: f32 = 3.0;
const CLAP_BURST_DECAY_S: f32 = 0.004;
const CLAP_TAIL_DECAY_S: f32 = 0.06;
const CLAP_MAKE_UP: f32 = 1.2;

const HAT_HZ: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];
const HAT_TIMES_THE_808S: f32 = 2.0;
const HAT_ABOVE_HZ: f32 = 7_000.0;
const FLAT_HIGH_PASS_RESONANCE: f32 = 0.7;
const HAT_MAKE_UP: f32 = 6.0;
const CLOSED_HAT_DECAY_S: f32 = 0.022;
const OPEN_HAT_DECAY_S: f32 = 0.16;

const RIM_TONES_HZ: [f32; 2] = [480.0, 1_720.0];
const RIM_TONE_LEVELS: [f32; 2] = [0.6, 0.8];
const RIM_BAND_HZ: f32 = 1_500.0;
const RIM_RESONANCE: f32 = 1.5;
const RIM_DECAY_S: f32 = 0.02;
const RIM_CLICK_ABOVE_HZ: f32 = 3_000.0;
const RIM_CLICK_DECAY_S: f32 = 0.003;
const RIM_CLICK_LEVEL: f32 = 0.5;
const RIM_MAKE_UP: f32 = 2.0;

const CYMBAL_PAIRS: usize = 4;
const CYMBAL_OSCILLATORS: usize = 2 * CYMBAL_PAIRS;
const OSCILLATORS: usize = if CYMBAL_OSCILLATORS > HAT_HZ.len() { CYMBAL_OSCILLATORS } else { HAT_HZ.len() };

struct CymbalShape {
    carriers_hz: [f32; CYMBAL_PAIRS],
    modulators_hz: [f32; CYMBAL_PAIRS],
    index: f32,
    ping_hz: f32,
    ping_resonance: f32,
    ping_decay_s: f32,
    ping_level: f32,
    tail_above_hz: f32,
    tail_decay_s: f32,
    tail_level: f32,
    swell: Option<Swell>,
    make_up: f32,
}

struct Swell {
    seconds: f32,
    depth: f32,
}

impl CymbalShape {
    fn swelled(&self, t: f32) -> f32 {
        self.swell.as_ref().map_or(1.0, |swell| 1.0 - swell.depth * fall(t, swell.seconds))
    }
}

const CRASH: CymbalShape = CymbalShape {
    carriers_hz: [3_170.0, 4_390.0, 5_810.0, 6_950.0],
    modulators_hz: [1_410.0, 2_030.0, 1_770.0, 2_490.0],
    index: 3.2,
    ping_hz: 3_000.0,
    ping_resonance: 1.0,
    ping_decay_s: 0.05,
    ping_level: 0.5,
    tail_above_hz: 4_500.0,
    tail_decay_s: 0.55,
    tail_level: 1.0,
    swell: Some(Swell { seconds: 0.08, depth: 0.6 }),
    make_up: 3.0,
};

const RIDE: CymbalShape = CymbalShape {
    carriers_hz: [2_260.0, 3_050.0, 3_930.0, 5_110.0],
    modulators_hz: [690.0, 1_130.0, 870.0, 1_410.0],
    index: 1.6,
    ping_hz: 2_600.0,
    ping_resonance: 2.5,
    ping_decay_s: 0.11,
    ping_level: 1.2,
    tail_above_hz: 5_500.0,
    tail_decay_s: 0.60,
    tail_level: 0.45,
    swell: None,
    make_up: 2.0,
};

const CHINA: CymbalShape = CymbalShape {
    carriers_hz: [1_530.0, 2_210.0, 2_970.0, 3_890.0],
    modulators_hz: [1_190.0, 1_610.0, 2_070.0, 2_530.0],
    index: 4.0,
    ping_hz: 1_900.0,
    ping_resonance: 0.8,
    ping_decay_s: 0.15,
    ping_level: 1.0,
    tail_above_hz: 3_200.0,
    tail_decay_s: 0.26,
    tail_level: 0.8,
    swell: None,
    make_up: 3.0,
};

const SPLASH: CymbalShape = CymbalShape {
    carriers_hz: [4_480.0, 5_930.0, 7_270.0, 8_610.0],
    modulators_hz: [1_620.0, 2_110.0, 1_870.0, 1_350.0],
    index: 2.8,
    ping_hz: 5_000.0,
    ping_resonance: 1.0,
    ping_decay_s: 0.03,
    ping_level: 0.6,
    tail_above_hz: 6_500.0,
    tail_decay_s: 0.17,
    tail_level: 1.0,
    swell: Some(Swell { seconds: 0.03, depth: 0.4 }),
    make_up: 3.0,
};

const CYMBALS: [(Pad, CymbalShape); 4] = [(Pad::Crash, CRASH), (Pad::Ride, RIDE), (Pad::China, CHINA), (Pad::Splash, SPLASH)];

fn place_among<Shape>(shapes: &[(Pad, Shape)], pad: Pad) -> Option<usize> {
    shapes.iter().position(|(shaped, _)| *shaped == pad)
}

const COWBELL_TONES_HZ: [f32; 2] = [587.0, 845.0];
const COWBELL_TONE_LEVELS: [f32; 2] = [0.8, 1.0];
const COWBELL_BAND_HZ: f32 = 2_640.0;
const COWBELL_RESONANCE: f32 = 1.5;
const COWBELL_IMPACT_DECAY_S: f32 = 0.008;
const COWBELL_IMPACT_OVER_TAIL: f32 = 3.0;
const COWBELL_TAIL_DECAY_S: f32 = 0.08;
const COWBELL_NOISE_BELOW_HZ: f32 = 3_000.0;
const COWBELL_NOISE_LEVEL: f32 = 0.15;

const CLAVE_HZ: f32 = 2_500.0;
const CLAVE_DECAY_S: f32 = 0.025;
const CLAVE_MAKE_UP: f32 = 1.8;

const IDEAL_MEMBRANE_PARTIALS: [f32; 2] = [1.59, 2.14];

struct OneHeadedDrum {
    hz: f32,
    starts_sharp_by: f32,
    settles_in_s: f32,
    decay_s: f32,
    partials: [Partial; IDEAL_MEMBRANE_PARTIALS.len()],
    strike: Strike,
    make_up: f32,
}

struct Partial {
    level: f32,
    decay_s: f32,
}

struct Strike {
    hz: f32,
    resonance: f32,
    decay_s: f32,
    level: f32,
}

const HAND_ON_SKIN_RESONANCE: f32 = 1.2;
const STICK_ON_SKIN_RESONANCE: f32 = 1.0;

const HIGH_BONGO: OneHeadedDrum = OneHeadedDrum {
    hz: 520.0,
    starts_sharp_by: 0.06,
    settles_in_s: 0.02,
    decay_s: 0.032,
    partials: [Partial { level: 0.3, decay_s: 0.016 }, Partial { level: 0.12, decay_s: 0.010 }],
    strike: Strike { hz: 2_400.0, resonance: HAND_ON_SKIN_RESONANCE, decay_s: 0.004, level: 2.0 },
    make_up: 0.7,
};

const LOW_BONGO: OneHeadedDrum = OneHeadedDrum {
    hz: 390.0,
    starts_sharp_by: 0.06,
    settles_in_s: 0.02,
    decay_s: 0.04,
    partials: [Partial { level: 0.3, decay_s: 0.02 }, Partial { level: 0.12, decay_s: 0.012 }],
    strike: Strike { hz: 1_800.0, resonance: HAND_ON_SKIN_RESONANCE, decay_s: 0.004, level: 2.0 },
    make_up: 0.7,
};

const HIGH_CONGA: OneHeadedDrum = OneHeadedDrum {
    hz: 280.0,
    starts_sharp_by: 0.06,
    settles_in_s: 0.025,
    decay_s: 0.055,
    partials: [Partial { level: 0.25, decay_s: 0.028 }, Partial { level: 0.10, decay_s: 0.016 }],
    strike: Strike { hz: 1_300.0, resonance: HAND_ON_SKIN_RESONANCE, decay_s: 0.005, level: 2.0 },
    make_up: 0.75,
};

const LOW_CONGA: OneHeadedDrum = OneHeadedDrum {
    hz: 190.0,
    starts_sharp_by: 0.06,
    settles_in_s: 0.03,
    decay_s: 0.075,
    partials: [Partial { level: 0.25, decay_s: 0.035 }, Partial { level: 0.10, decay_s: 0.02 }],
    strike: Strike { hz: 900.0, resonance: HAND_ON_SKIN_RESONANCE, decay_s: 0.006, level: 2.0 },
    make_up: 0.75,
};

const HIGH_TIMBALE: OneHeadedDrum = OneHeadedDrum {
    hz: 350.0,
    starts_sharp_by: 0.03,
    settles_in_s: 0.03,
    decay_s: 0.09,
    partials: [Partial { level: 0.6, decay_s: 0.065 }, Partial { level: 0.4, decay_s: 0.04 }],
    strike: Strike { hz: 5_000.0, resonance: STICK_ON_SKIN_RESONANCE, decay_s: 0.003, level: 2.0 },
    make_up: 0.5,
};

const LOW_TIMBALE: OneHeadedDrum = OneHeadedDrum {
    hz: 235.0,
    starts_sharp_by: 0.03,
    settles_in_s: 0.03,
    decay_s: 0.11,
    partials: [Partial { level: 0.6, decay_s: 0.08 }, Partial { level: 0.4, decay_s: 0.05 }],
    strike: Strike { hz: 4_000.0, resonance: STICK_ON_SKIN_RESONANCE, decay_s: 0.003, level: 2.0 },
    make_up: 0.5,
};

const ONE_HEADED_DRUMS: [(Pad, OneHeadedDrum); 6] = [
    (Pad::HighBongo, HIGH_BONGO),
    (Pad::LowBongo, LOW_BONGO),
    (Pad::HighConga, HIGH_CONGA),
    (Pad::LowConga, LOW_CONGA),
    (Pad::HighTimbale, HIGH_TIMBALE),
    (Pad::LowTimbale, LOW_TIMBALE),
];

const SHAKER_HZ: f32 = 3_200.0;
const SHAKER_RESONANCE: f32 = 5.7;
const SHAKER_RISES_IN_S: f32 = 0.008;
const SHAKER_DECAY_S: f32 = 0.03;

const TAMBOURINE_FRAME_HZ: f32 = 2_300.0;
const TAMBOURINE_FRAME_RESONANCE: f32 = 4.1;
const TAMBOURINE_FRAME_LEVEL: f32 = 2.0;
struct Jingle {
    hz: f32,
    resonance: f32,
    level: f32,
}

const JINGLES: [Jingle; 2] = [Jingle { hz: 5_600.0, resonance: 40.0, level: 0.8 }, Jingle { hz: 8_100.0, resonance: 58.0, level: 1.0 }];
const JINGLES_DETUNED_BY_UP_TO: f32 = 0.05;
const JINGLE_DETUNINGS: usize = 8;
const FILTERS_A_HIT_REMEMBERS: usize = 3;
const _: () = assert!(1 + JINGLES.len() <= FILTERS_A_HIT_REMEMBERS);
const JINGLE_COLLISIONS_A_SECOND: f32 = 1_378.0;
const TAMBOURINE_DECAY_S: f32 = 0.045;
const TAMBOURINE_MAKE_UP: f32 = 0.5;

fn jingle_hz(jingle: &Jingle, detuning: usize) -> f32 {
    let from_flattest_to_sharpest = 2.0 * detuning as f32 / (JINGLE_DETUNINGS - 1) as f32 - 1.0;
    jingle.hz * (1.0 + JINGLES_DETUNED_BY_UP_TO * from_flattest_to_sharpest)
}

fn jingle_at_each_detuning(jingle: &Jingle, sample_rate: f32) -> [StateVariableFilter; JINGLE_DETUNINGS] {
    std::array::from_fn(|detuning| {
        StateVariableFilter::new(below_the_highest_filter(jingle_hz(jingle, detuning), sample_rate), jingle.resonance, sample_rate)
    })
}

fn detuning_picked_by(noise: f32) -> usize {
    (((noise + 1.0) / 2.0 * JINGLE_DETUNINGS as f32) as usize).min(JINGLE_DETUNINGS - 1)
}

struct CymbalFilters {
    ping: StateVariableFilter,
    tail: StateVariableFilter,
}

impl CymbalFilters {
    fn of(shape: &CymbalShape, sample_rate: f32) -> Self {
        Self {
            ping: StateVariableFilter::new(below_the_highest_filter(shape.ping_hz, sample_rate), shape.ping_resonance, sample_rate),
            tail: StateVariableFilter::new(below_the_highest_filter(shape.tail_above_hz, sample_rate), FLAT_HIGH_PASS_RESONANCE, sample_rate),
        }
    }
}

fn below_the_highest_filter(hz: f32, sample_rate: f32) -> f32 {
    hz.min(HIGHEST_FILTER_SHARE_OF_RATE * sample_rate)
}

#[derive(Clone, Copy)]
struct Hit {
    ringing: bool,
    pad: Pad,
    key: NoteKey,
    route: Route,
    strength: f32,
    age_in_samples: u32,
    phases: [f32; OSCILLATORS],
    noise: u32,
    filter_memory: [[f32; 2]; FILTERS_A_HIT_REMEMBERS],
    jingles_detuned: [usize; JINGLES.len()],
    left_uncut: f32,
    cut: bool,
    last_sound: f32,
    replaced_sound: Stereo,
    replaced_sound_falls_by: Stereo,
    replaced_by: LeftBy,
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
        route: Route::Track(0),
        strength: 0.0,
        age_in_samples: 0,
        phases: [0.0; OSCILLATORS],
        noise: 0,
        filter_memory: [[0.0; 2]; FILTERS_A_HIT_REMEMBERS],
        jingles_detuned: [0; JINGLES.len()],
        left_uncut: 1.0,
        cut: false,
        last_sound: 0.0,
        replaced_sound: Stereo::SILENCE,
        replaced_sound_falls_by: Stereo::SILENCE,
        replaced_by: LeftBy::NOTHING,
    };

    fn next_noise(&mut self) -> f32 {
        let mut x = self.noise;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.noise = x;
        x as f32 / (u32::MAX as f32 / 2.0) - 1.0
    }

    fn sine(&mut self, which: usize, hz: f32, sample_rate: f32) -> f32 {
        let value = (TAU * self.phases[which]).sin();
        self.phases[which] = (self.phases[which] + hz / sample_rate).fract();
        value
    }

    fn square(&mut self, which: usize, hz: f32, sample_rate: f32) -> f32 {
        let value = if self.phases[which] < 0.5 { 1.0 } else { -1.0 };
        self.phases[which] = (self.phases[which] + hz / sample_rate).fract();
        value
    }

    fn triangle(&mut self, which: usize, hz: f32, sample_rate: f32) -> f32 {
        let value = 1.0 - 4.0 * (self.phases[which] - 0.5).abs();
        self.phases[which] = (self.phases[which] + hz / sample_rate).fract();
        value
    }

    fn phase_modulated(&mut self, pair: usize, shape: &CymbalShape, sample_rate: f32) -> f32 {
        let modulator = self.sine(CYMBAL_PAIRS + pair, shape.modulators_hz[pair], sample_rate);
        let value = (TAU * self.phases[pair] + shape.index * modulator).sin();
        self.phases[pair] = (self.phases[pair] + shape.carriers_hz[pair] / sample_rate).fract();
        value
    }

    fn voice(&mut self, kit: &Tuning) -> Voiced {
        let t = self.age_in_samples as f32 / kit.sample_rate;
        match self.pad {
            Pad::Kick => self.kick(t, kit.sample_rate),
            Pad::Rim => self.rim(t, kit),
            Pad::LowTom | Pad::MidTom | Pad::HighTom => self.tom(t, kit.sample_rate),
            Pad::Snare => self.snare(t, kit),
            Pad::Clap => self.clap(t, kit),
            Pad::ClosedHat | Pad::OpenHat => self.hat(t, kit),
            Pad::Crash | Pad::Ride | Pad::China | Pad::Splash => self.cymbal(t, kit),
            Pad::Tambourine => self.tambourine(t, kit),
            Pad::Cowbell => self.cowbell(t, kit),
            Pad::HighBongo | Pad::LowBongo | Pad::HighConga | Pad::LowConga | Pad::HighTimbale | Pad::LowTimbale => self.one_headed_drum(t, kit),
            Pad::Shaker => self.shaker(t, kit),
            Pad::Clave => self.clave(t, kit),
        }
    }

    fn cowbell(&mut self, t: f32, kit: &Tuning) -> Voiced {
        let sample_rate = kit.sample_rate;
        let tones = COWBELL_TONE_LEVELS[0] * self.triangle(0, COWBELL_TONES_HZ[0], sample_rate) + COWBELL_TONE_LEVELS[1] * self.triangle(1, COWBELL_TONES_HZ[1], sample_rate);
        let raw = self.next_noise();
        self.filter_memory[1][0] += kit.cowbell_noise_low * (raw - self.filter_memory[1][0]);
        let impact = faster_inside(t, COWBELL_IMPACT_DECAY_S, COWBELL_TAIL_DECAY_S);
        let struck = tones + COWBELL_NOISE_LEVEL * impact * self.filter_memory[1][0];
        let band = kit.cowbell_band.run(&mut self.filter_memory[0], struck).band;
        Voiced { sound: band * (1.0 + COWBELL_IMPACT_OVER_TAIL * impact), left: fall(t, COWBELL_TAIL_DECAY_S) }
    }

    fn clave(&mut self, t: f32, kit: &Tuning) -> Voiced {
        let tone = self.triangle(0, CLAVE_HZ, kit.sample_rate);
        let band = kit.clave_band.run(&mut self.filter_memory[0], tone).band;
        Voiced { sound: CLAVE_MAKE_UP * band, left: fall(t, CLAVE_DECAY_S) }
    }

    fn one_headed_drum(&mut self, t: f32, kit: &Tuning) -> Voiced {
        let Some(place) = place_among(&ONE_HEADED_DRUMS, self.pad) else { return Voiced::NOTHING };
        let (drum, strike_band) = (&ONE_HEADED_DRUMS[place].1, &kit.strike_bands[place]);
        let hz = drum.hz * (1.0 + drum.starts_sharp_by * fall(t, drum.settles_in_s));
        let mut skin = self.sine(0, hz, kit.sample_rate);
        for (which, partial) in drum.partials.iter().enumerate() {
            let against_the_skin = faster_inside(t, partial.decay_s, drum.decay_s);
            skin += partial.level * against_the_skin * self.sine(1 + which, hz * IDEAL_MEMBRANE_PARTIALS[which], kit.sample_rate);
        }
        let raw = self.next_noise();
        let strike = strike_band.run(&mut self.filter_memory[0], raw).band;
        let strike_against_skin = faster_inside(t, drum.strike.decay_s, drum.decay_s);
        Voiced { sound: drum.make_up * (skin + drum.strike.level * strike_against_skin * strike), left: fall(t, drum.decay_s) }
    }

    fn shaker(&mut self, t: f32, kit: &Tuning) -> Voiced {
        let raw = self.next_noise();
        let gourd = kit.shaker_band.run(&mut self.filter_memory[0], raw).band;
        let beans_arriving = 1.0 - fall(t, SHAKER_RISES_IN_S);
        Voiced { sound: beans_arriving * gourd, left: fall(t, SHAKER_DECAY_S) }
    }

    fn tambourine(&mut self, t: f32, kit: &Tuning) -> Voiced {
        let collided = (self.next_noise() + 1.0) / 2.0 < kit.jingle_collision_chance;
        if collided {
            self.jingles_detuned = std::array::from_fn(|_| detuning_picked_by(self.next_noise()));
        }
        let knock = if collided { 1.0 } else { 0.0 };
        let mut sound = TAMBOURINE_FRAME_LEVEL * kit.tambourine_frame.run(&mut self.filter_memory[0], knock).band;
        for (which, jingle) in JINGLES.iter().enumerate() {
            let detuned = &kit.jingles[which][self.jingles_detuned[which]];
            sound += jingle.level * detuned.run(&mut self.filter_memory[1 + which], knock).band;
        }
        Voiced { sound: TAMBOURINE_MAKE_UP * sound, left: fall(t, TAMBOURINE_DECAY_S) }
    }

    fn rim(&mut self, t: f32, kit: &Tuning) -> Voiced {
        let sample_rate = kit.sample_rate;
        let tones = RIM_TONE_LEVELS[0] * self.triangle(0, RIM_TONES_HZ[0], sample_rate) + RIM_TONE_LEVELS[1] * self.triangle(1, RIM_TONES_HZ[1], sample_rate);
        let body = kit.rim_band.run(&mut self.filter_memory[0], tones).band;
        let raw = self.next_noise();
        let click = kit.rim_click.run(&mut self.filter_memory[1], raw).high;
        let click_against_body = faster_inside(t, RIM_CLICK_DECAY_S, RIM_DECAY_S);
        Voiced { sound: RIM_MAKE_UP * (body + RIM_CLICK_LEVEL * click * click_against_body), left: fall(t, RIM_DECAY_S) }
    }

    fn cymbal(&mut self, t: f32, kit: &Tuning) -> Voiced {
        let Some(place) = place_among(&CYMBALS, self.pad) else { return Voiced::NOTHING };
        let (shape, filters) = (&CYMBALS[place].1, &kit.cymbals[place]);
        let mut metal = 0.0;
        for pair in 0..CYMBAL_PAIRS {
            metal += self.phase_modulated(pair, shape, kit.sample_rate);
        }
        metal /= CYMBAL_PAIRS as f32;
        let ping = filters.ping.run(&mut self.filter_memory[0], metal).band;
        let once = filters.tail.run(&mut self.filter_memory[1], metal).high;
        let tail = filters.tail.run(&mut self.filter_memory[2], once).high;
        let swell = shape.swelled(t);
        let ping_against_tail = faster_inside(t, shape.ping_decay_s, shape.tail_decay_s);
        Voiced {
            sound: shape.make_up * (shape.tail_level * swell * tail + shape.ping_level * ping_against_tail * ping),
            left: fall(t, shape.tail_decay_s),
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
        let wires_left = fall(t, SNARE_NOISE_DECAY_S);
        let tones_against_wires = faster_inside(t, SNARE_TONE_DECAY_S, SNARE_NOISE_DECAY_S);
        Voiced { sound: 0.5 * tones * tones_against_wires + 0.7 * wires, left: wires_left }
    }

    fn wires(&mut self, kit: &Tuning) -> f32 {
        let raw = self.next_noise();
        self.filter_memory[0][0] += kit.snare_low * (raw - self.filter_memory[0][0]);
        raw - self.filter_memory[0][0]
    }

    fn clap(&mut self, t: f32, kit: &Tuning) -> Voiced {
        let raw = self.next_noise();
        let band = kit.clap_band.run(&mut self.filter_memory[0], raw).band;
        Voiced { sound: CLAP_MAKE_UP * band, left: clap_left(t) }
    }

    fn hat(&mut self, t: f32, kit: &Tuning) -> Voiced {
        let mut metal = 0.0;
        for (which, hz) in HAT_HZ.iter().enumerate() {
            metal += self.square(which, hz * HAT_TIMES_THE_808S, kit.sample_rate);
        }
        let once = kit.hat_high.run(&mut self.filter_memory[0], metal / HAT_HZ.len() as f32).high;
        let twice = kit.hat_high.run(&mut self.filter_memory[1], once).high;
        let decay = if self.pad == Pad::ClosedHat { CLOSED_HAT_DECAY_S } else { OPEN_HAT_DECAY_S };
        Voiced { sound: HAT_MAKE_UP * twice, left: fall(t, decay) }
    }

    fn sound_in_the_mix(&self, heard_at: impl Fn(Route) -> Gains) -> Stereo {
        if self.ringing { Stereo::centred(self.last_sound) * heard_at(self.route) + self.replaced_sound } else { Stereo::SILENCE }
    }

    fn left_by(&self) -> LeftBy {
        if self.ringing { LeftBy::sound_on(self.route, self.key.track) } else { LeftBy::NOTHING }
    }

    fn struck_before_now(&self) -> bool {
        self.age_in_samples > 0
    }

    fn is_open_hat_ringing_on(&self, track: u32) -> bool {
        self.ringing && self.pad == Pad::OpenHat && self.key.track == track
    }

    fn next_sample(&mut self, kit: &Tuning) -> [(Route, Stereo); 2] {
        let Voiced { sound, left } = self.voice(kit);
        let attack = (self.age_in_samples as f32 * kit.attack_step).min(1.0);
        if self.cut {
            self.left_uncut = (self.left_uncut - kit.cut_step).max(0.0);
        }
        self.replaced_sound = faded(self.replaced_sound, self.replaced_sound_falls_by);
        self.last_sound = sound * left * attack * self.left_uncut * self.strength;
        self.age_in_samples += 1;
        let heard = [(self.route, Stereo::centred(self.last_sound)), (self.replaced_by.route, self.replaced_sound)];
        if is_over(left, self.left_uncut, self.replaced_sound) {
            *self = Hit::NONE;
        }
        heard
    }
}

struct Voiced {
    sound: f32,
    left: f32,
}

impl Voiced {
    const NOTHING: Voiced = Voiced { sound: 0.0, left: 0.0 };
}

fn fall(t: f32, seconds: f32) -> f32 {
    (-t / seconds).exp()
}

fn faster_inside(t: f32, fast_s: f32, slow_s: f32) -> f32 {
    (-t * (1.0 / fast_s - 1.0 / slow_s)).exp()
}

fn clap_left(t: f32) -> f32 {
    let bursts_end = CLAP_BURST_S * CLAP_BURSTS;
    if t < bursts_end {
        (-(t % CLAP_BURST_S) / CLAP_BURST_DECAY_S).exp()
    } else {
        (-(t - bursts_end) / CLAP_TAIL_DECAY_S).exp()
    }
}

fn faded(sound: Stereo, step: Stereo) -> Stereo {
    Stereo { left: faded_side(sound.left, step.left), right: faded_side(sound.right, step.right) }
}

fn faded_side(sound: f32, step: f32) -> f32 {
    if sound.abs() <= step { 0.0 } else { sound - sound.signum() * step }
}

fn falling_in_one_cut(sound: Stereo, cut_step: f32) -> Stereo {
    Stereo { left: sound.left.abs() * cut_step, right: sound.right.abs() * cut_step }
}

fn is_over(left: f32, left_uncut: f32, replaced_sound: Stereo) -> bool {
    (left < OVER_BELOW || left_uncut == 0.0) && replaced_sound == Stereo::SILENCE
}

fn place_for(hits: &[Hit; HITS], pad: Pad, track: u32) -> usize {
    hits.iter()
        .position(|hit| hit.ringing && hit.pad == pad && hit.key.track == track)
        .or_else(|| hits.iter().position(|hit| !hit.ringing))
        .unwrap_or_else(|| rung_longest(hits))
}

fn rung_longest(hits: &[Hit; HITS]) -> usize {
    (0..HITS).max_by_key(|&i| hits[i].age_in_samples).unwrap_or(0)
}

struct Tuning {
    sample_rate: f32,
    snare_low: f32,
    clap_band: StateVariableFilter,
    hat_high: StateVariableFilter,
    rim_band: StateVariableFilter,
    rim_click: StateVariableFilter,
    cymbals: [CymbalFilters; CYMBALS.len()],
    cowbell_band: StateVariableFilter,
    cowbell_noise_low: f32,
    clave_band: StateVariableFilter,
    strike_bands: [StateVariableFilter; ONE_HEADED_DRUMS.len()],
    shaker_band: StateVariableFilter,
    tambourine_frame: StateVariableFilter,
    jingles: [[StateVariableFilter; JINGLE_DETUNINGS]; JINGLES.len()],
    jingle_collision_chance: f32,
    attack_step: f32,
    cut_step: f32,
}

pub struct DrumKit {
    hits: [Hit; HITS],
    reached: UsedUpTo,
    tuning: Tuning,
}

impl DrumKit {
    pub fn new(sample_rate: u32) -> Self {
        let sr = sample_rate as f32;
        Self {
            hits: [Hit::NONE; HITS],
            reached: UsedUpTo::NOTHING,
            tuning: Tuning {
                sample_rate: sr,
                snare_low: lowpass_coeff_at(SNARE_NOISE_ABOVE_HZ, sr),
                clap_band: StateVariableFilter::new(CLAP_HZ, CLAP_RESONANCE, sr),
                hat_high: StateVariableFilter::new(below_the_highest_filter(HAT_ABOVE_HZ, sr), FLAT_HIGH_PASS_RESONANCE, sr),
                rim_band: StateVariableFilter::new(below_the_highest_filter(RIM_BAND_HZ, sr), RIM_RESONANCE, sr),
                rim_click: StateVariableFilter::new(below_the_highest_filter(RIM_CLICK_ABOVE_HZ, sr), FLAT_HIGH_PASS_RESONANCE, sr),
                cymbals: CYMBALS.each_ref().map(|(_, shape)| CymbalFilters::of(shape, sr)),
                cowbell_band: StateVariableFilter::new(below_the_highest_filter(COWBELL_BAND_HZ, sr), COWBELL_RESONANCE, sr),
                cowbell_noise_low: lowpass_coeff_at(COWBELL_NOISE_BELOW_HZ, sr),
                clave_band: StateVariableFilter::new(below_the_highest_filter(CLAVE_HZ, sr), FLAT_HIGH_PASS_RESONANCE, sr),
                strike_bands: ONE_HEADED_DRUMS.each_ref().map(|(_, drum)| StateVariableFilter::new(below_the_highest_filter(drum.strike.hz, sr), drum.strike.resonance, sr)),
                shaker_band: StateVariableFilter::new(below_the_highest_filter(SHAKER_HZ, sr), SHAKER_RESONANCE, sr),
                tambourine_frame: StateVariableFilter::new(below_the_highest_filter(TAMBOURINE_FRAME_HZ, sr), TAMBOURINE_FRAME_RESONANCE, sr),
                jingles: JINGLES.each_ref().map(|jingle| jingle_at_each_detuning(jingle, sr)),
                jingle_collision_chance: JINGLE_COLLISIONS_A_SECOND / sr,
                attack_step: 1.0 / (ATTACK_S * sr),
                cut_step: 1.0 / (CUT_S * sr),
            },
        }
    }

    pub fn strike(&mut self, pad: Pad, key: NoteKey, level_slot: usize, velocity: u8, heard_at: impl Fn(Route) -> Gains) {
        if pad == Pad::ClosedHat {
            self.cut_the_open_hats_of(key.track);
        }
        let place = place_for(&self.hits, pad, key.track);
        let replaced_sound = self.hits[place].sound_in_the_mix(heard_at);
        let replaced_by = self.hits[place].left_by();
        self.reached.mark(place);
        self.hits[place] = Hit {
            ringing: true,
            pad,
            key,
            route: Route::Track(level_slot),
            strength: loudness(pad) * velocity as f32 / TOP_VELOCITY,
            noise: SAME_NOISE_EVERY_STRIKE,
            replaced_sound,
            replaced_sound_falls_by: falling_in_one_cut(replaced_sound, self.tuning.cut_step),
            replaced_by,
            ..Hit::NONE
        };
    }

    fn cut_the_open_hats_of(&mut self, track: u32) {
        for hit in self.hits.iter_mut() {
            if hit.is_open_hat_ringing_on(track) && hit.struck_before_now() {
                hit.cut = true;
            }
        }
    }

    pub fn reroute(&mut self, rerouted: impl Fn(Route, u32) -> Route) {
        for hit in self.hits.iter_mut().filter(|hit| hit.ringing) {
            hit.route = rerouted(hit.route, hit.key.track);
            hit.replaced_by = hit.replaced_by.rerouted(&rerouted);
        }
    }

    pub fn is_silent(&self) -> bool {
        self.hits.iter().all(|hit| !hit.ringing)
    }

    pub fn reset(&mut self) {
        self.hits = [Hit::NONE; HITS];
        self.reached = UsedUpTo::NOTHING;
    }

    pub fn next_samples(&mut self) -> impl Iterator<Item = (Route, Stereo)> + '_ {
        let tuning = &self.tuning;
        self.reached.of_mut(&mut self.hits)
            .iter_mut()
            .filter(|hit| hit.ringing)
            .flat_map(move |hit| hit.next_sample(tuning))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::route::SentAs;
    use crate::route::given::heard_at;

    fn ringing(pad: Pad, track: u32, age_in_samples: u32) -> Hit {
        Hit {
            ringing: true,
            pad,
            key: NoteKey { track, ..Hit::NONE.key },
            age_in_samples,
            ..Hit::NONE
        }
    }

    #[test]
    fn a_strike_takes_its_tracks_ringing_hit_on_that_pad_then_a_free_place_then_the_one_rung_longest() {
        let mut hits = [ringing(Pad::Kick, 1, 10); HITS];
        hits[4] = ringing(Pad::Kick, 1, 99);
        hits[6] = ringing(Pad::Snare, 2, 5);
        assert_eq!(place_for(&hits, Pad::Snare, 2), 6);
        assert_eq!(place_for(&hits, Pad::Clap, 1), 4);
        hits[9] = Hit::NONE;
        assert_eq!(place_for(&hits, Pad::Clap, 1), 9);
        assert_eq!(place_for(&hits, Pad::Snare, 1), 9);
    }

    #[test]
    fn a_closed_hat_cuts_its_tracks_open_hat_unless_it_was_struck_at_this_same_moment() {
        let mut kit = DrumKit::new(48_000);
        kit.hits[0] = ringing(Pad::OpenHat, 1, 100);
        kit.hits[1] = ringing(Pad::OpenHat, 1, 0);
        kit.hits[2] = ringing(Pad::OpenHat, 2, 100);
        kit.hits[3] = ringing(Pad::Snare, 1, 100);
        kit.strike(Pad::ClosedHat, NoteKey { track: 1, ..Hit::NONE.key }, 0, 100, heard_at(&[1.0]));
        let cut: Vec<bool> = kit.hits[..4].iter().map(|hit| hit.cut).collect();
        assert_eq!(cut, [true, false, false, false]);
    }

    #[test]
    fn what_a_replaced_hit_left_falls_by_its_step_to_nothing_whichever_its_sign() {
        assert_eq!(faded_side(0.5, 0.25), 0.25);
        assert_eq!(faded_side(-0.5, 0.25), -0.25);
        assert_eq!(faded_side(0.25, 0.25), 0.0);
        assert_eq!(faded_side(-0.1, 0.25), 0.0);
    }

    #[test]
    fn each_side_of_what_a_replaced_hit_left_falls_by_its_own_step_to_reach_nothing_together() {
        let left = Stereo { left: 0.5, right: -0.25 };
        let falls_by = falling_in_one_cut(left, 0.5);
        assert_eq!(falls_by, Stereo { left: 0.25, right: 0.125 });
        assert_eq!(faded(left, falls_by), Stereo { left: 0.25, right: -0.125 });
        assert_eq!(faded(faded(left, falls_by), falls_by), Stereo::SILENCE);
    }

    #[test]
    fn a_hit_is_over_once_it_is_silent_or_fully_cut_and_what_it_replaced_has_gone() {
        assert!(is_over(OVER_BELOW / 2.0, 1.0, Stereo::SILENCE));
        assert!(is_over(1.0, 0.0, Stereo::SILENCE));
        assert!(!is_over(OVER_BELOW / 2.0, 1.0, Stereo { left: 0.0, right: 0.01 }));
        assert!(!is_over(OVER_BELOW, 1.0, Stereo::SILENCE));
    }

    #[test]
    fn a_clap_is_three_quick_bursts_then_a_tail() {
        for burst in 0..3 {
            let start = burst as f32 * CLAP_BURST_S + 1e-6;
            assert!(clap_left(start) > 0.99, "burst {burst} starts loud");
            assert!(clap_left(start + CLAP_BURST_S * 0.9) < 0.1, "burst {burst} dies quickly");
        }
        let tail = CLAP_BURST_S * CLAP_BURSTS;
        assert_eq!(clap_left(tail), 1.0);
        assert!(clap_left(tail + CLAP_BURST_S) > 0.8);
    }

    fn every_hit_ringing_and_the_first_longest(first: Hit) -> [Hit; HITS] {
        let mut hits = [ringing(Pad::Snare, 3, 1); HITS];
        hits[0] = first;
        hits
    }

    #[test]
    fn a_replaced_hit_fades_out_on_the_leftover_path_at_the_loudness_it_had_in_the_mix_sent_as_its_track_sends() {
        const TURNED_DOWN: f32 = 0.5;
        const LAST_SOUND: f32 = 0.4;
        let mut kit = DrumKit::new(48_000);
        kit.hits = every_hit_ringing_and_the_first_longest(Hit { last_sound: LAST_SOUND, route: Route::Track(1), ..ringing(Pad::Kick, 1, 100) });
        kit.strike(Pad::Kick, NoteKey { track: 2, ..Hit::NONE.key }, 0, 100, heard_at(&[1.0, TURNED_DOWN]));
        let falls_by = kit.hits[0].replaced_sound_falls_by;

        let heard: Vec<(Route, Stereo)> = kit.next_samples().collect();

        assert_eq!(heard[0].0, Route::Track(0));
        assert_eq!(heard[1], (Route::Leftover(Gains::UNITY, SentAs::Track(1)), faded(Stereo::centred(LAST_SOUND * TURNED_DOWN), falls_by)));
    }

    #[test]
    fn a_replaced_hit_is_rerouted_after_a_load_as_its_own_track_and_not_the_hit_that_replaced_it() {
        let mut kit = DrumKit::new(48_000);
        kit.hits = every_hit_ringing_and_the_first_longest(Hit { last_sound: 0.4, route: Route::Track(1), ..ringing(Pad::Kick, 1, 100) });
        kit.strike(Pad::Kick, NoteKey { track: 2, ..Hit::NONE.key }, 0, 100, heard_at(&[1.0, 1.0]));

        kit.reroute(|route, track| if track == 1 { route.moved_to(5) } else { route.moved_to(7) });

        assert_eq!(kit.hits[0].route, Route::Track(7));
        assert_eq!(kit.hits[0].replaced_by.route, Route::Leftover(Gains::UNITY, SentAs::Track(5)));
    }

    #[test]
    fn a_replaced_hit_fades_out_on_each_side_at_the_gain_it_was_heard_at_there() {
        const PANNED_LEFT: Gains = Gains { left: 1.25, right: 0.5 };
        const LAST_SOUND: f32 = 0.4;
        let mut kit = DrumKit::new(48_000);
        kit.hits[0] = Hit { last_sound: LAST_SOUND, ..ringing(Pad::Kick, 1, 100) };
        kit.strike(Pad::Kick, NoteKey { track: 1, ..Hit::NONE.key }, 0, 100, |_| PANNED_LEFT);

        assert_eq!(kit.hits[0].replaced_sound, Stereo::centred(LAST_SOUND) * PANNED_LEFT);
    }

    #[test]
    fn a_jingles_detunings_are_spread_evenly_from_5_percent_flat_to_5_percent_sharp() {
        for jingle in &JINGLES {
            let detuned: [f32; JINGLE_DETUNINGS] = std::array::from_fn(|detuning| jingle_hz(jingle, detuning) / jingle.hz);
            assert!((detuned[0] - 0.95).abs() < 1e-6 && (detuned[JINGLE_DETUNINGS - 1] - 1.05).abs() < 1e-6, "{detuned:?}");
            assert!(detuned.windows(2).all(|pair| (pair[1] - pair[0] - 0.1 / (JINGLE_DETUNINGS - 1) as f32).abs() < 1e-6), "{detuned:?}");
        }
    }

    #[test]
    fn noise_from_its_lowest_to_its_highest_picks_among_every_detuning_and_none_past_the_last() {
        assert_eq!([-1.0, -0.76, 0.0, 0.74, 0.99, 1.0].map(detuning_picked_by), [0, 0, 4, 6, 7, 7]);
    }

    #[test]
    fn a_shaped_pad_is_found_by_its_place_among_its_kind_and_no_other_pad_is() {
        assert_eq!(place_among(&CYMBALS, Pad::Ride), Some(1));
        assert_eq!(place_among(&ONE_HEADED_DRUMS, Pad::LowTimbale), Some(5));
        assert_eq!(place_among(&ONE_HEADED_DRUMS, Pad::Ride), None);
        assert_eq!(place_among(&CYMBALS, Pad::Cowbell), None);
    }

    #[test]
    fn every_partial_and_strike_of_a_one_headed_drum_dies_before_its_note_does() {
        for (pad, drum) in &ONE_HEADED_DRUMS {
            assert!(drum.partials.iter().all(|partial| partial.decay_s < drum.decay_s) && drum.strike.decay_s < drum.decay_s, "{}", pad.name());
        }
    }

    #[test]
    fn a_struck_hit_starts_from_the_same_noise_every_time_and_never_zero() {
        let mut kit = DrumKit::new(48_000);
        kit.strike(Pad::Snare, Hit::NONE.key, 0, 100, heard_at(&[1.0]));
        assert_eq!(kit.hits[0].noise, SAME_NOISE_EVERY_STRIKE);
        assert_ne!(SAME_NOISE_EVERY_STRIKE, 0);
    }
}
