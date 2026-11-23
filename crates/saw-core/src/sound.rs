//! What a track plays its notes with: the synth, or the drum kit, whose
//! notes are hits on its pads.

use crate::{ClipId, Project, SYNTH_TRACK_NAME};

/// What a track plays its notes with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Sound {
    /// The synth: a note is a pitch, held for its length.
    #[default]
    Synth,
    /// The drum kit: a note is a hit on the pad its pitch stands for, and
    /// its length changes nothing.
    DrumKit,
}

/// Every sound a track can have.
pub const SOUNDS: [Sound; 2] = [Sound::Synth, Sound::DrumKit];

impl Sound {
    /// The word for it in a project file and across the app.
    pub fn id(self) -> &'static str {
        match self {
            Sound::Synth => "synth",
            Sound::DrumKit => "drums",
        }
    }

    /// The sound `id` is the word for, if there is one.
    pub fn with_id(id: &str) -> Option<Sound> {
        SOUNDS.into_iter().find(|sound| sound.id() == id)
    }

    /// What a new track with this sound is called until the user says
    /// otherwise ("Drums", then "Drums 2").
    pub fn track_name(self) -> &'static str {
        match self {
            Sound::Synth => SYNTH_TRACK_NAME,
            Sound::DrumKit => "Drums",
        }
    }

    /// Whether a note of `pitch` is one this sound plays: any, for the
    /// synth; a pad's, for the kit.
    pub fn plays(self, pitch: u8) -> bool {
        match self {
            Sound::Synth => true,
            Sound::DrumKit => Pad::at_pitch(pitch).is_some(),
        }
    }
}

/// A pad of the drum kit: one of its sounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pad {
    Kick,
    Snare,
    Clap,
    LowTom,
    MidTom,
    HighTom,
    ClosedHat,
    OpenHat,
}

/// The kit's pads, from the lowest pitch up: the order of their rows from
/// the bottom of a drum track.
pub const PADS: [Pad; 8] = [
    Pad::Kick,
    Pad::Snare,
    Pad::Clap,
    Pad::LowTom,
    Pad::MidTom,
    Pad::HighTom,
    Pad::ClosedHat,
    Pad::OpenHat,
];

/// The pitch of the lowest pad. The pads are the pitches from here up, one
/// each: in a row, so that a drum track is eight neighbouring rows. (Not
/// the General MIDI drum map, where the same sounds are scattered.)
const LOWEST_PAD_PITCH: u8 = 36;

impl Pad {
    /// What the pad is called, to the user and to Claude.
    pub fn name(self) -> &'static str {
        match self {
            Pad::Kick => "kick",
            Pad::Snare => "snare",
            Pad::Clap => "clap",
            Pad::LowTom => "low tom",
            Pad::MidTom => "mid tom",
            Pad::HighTom => "high tom",
            Pad::ClosedHat => "closed hat",
            Pad::OpenHat => "open hat",
        }
    }

    /// The pitch a hit on this pad is written as.
    pub fn pitch(self) -> u8 {
        LOWEST_PAD_PITCH + self as u8
    }

    /// The pad a note of `pitch` is a hit on, if it is one.
    pub fn at_pitch(pitch: u8) -> Option<Pad> {
        PADS.get(usize::from(pitch.checked_sub(LOWEST_PAD_PITCH)?)).copied()
    }
}

impl Project {
    /// The sound the notes of `clip` are played with: that of the track the
    /// clip is on (the synth, for a clip on none). A clip on several tracks,
    /// one of them a kit, is held to the kit's rule, which is the stricter.
    pub(crate) fn sound_of_clip(&self, clip: ClipId) -> Sound {
        let on_a_kit = self
            .tracks()
            .iter()
            .any(|track| track.sound == Sound::DrumKit && track.placements.iter().any(|placed| placed.clip == clip));
        if on_a_kit { Sound::DrumKit } else { Sound::Synth }
    }
}
