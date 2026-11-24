//! What a track plays its notes with: one of the sounds for pitches (the
//! synth, the bass, the electric piano and the rest), or the drum kit, whose
//! notes are hits on its pads. `SOUNDS` is the one list of them.

use crate::{ClipId, Project, SYNTH_TRACK_NAME};

/// What a track plays its notes with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Sound {
    /// The synth: a note is a pitch, held for its length.
    #[default]
    Synth,
    /// The bass: a note is a pitch, held for its length, made for the low octaves.
    Bass,
    /// The electric piano: struck harder it is brighter, and it fades as it is held.
    ElectricPiano,
    /// The warm pad: slow to come in and slow to go. (Nothing to do with
    /// the drum kit's pads: a pad, to a synth player, is a soft held sound.)
    WarmPad,
    /// The pluck: bright as it starts, then gone, however long it is held.
    Pluck,
    /// The lead: a hollow, bright sound, held.
    Lead,
    /// The drum kit: a note is a hit on the pad its pitch stands for, and
    /// its length changes nothing.
    DrumKit,
}

/// Every sound a track can have, in the order they are offered: the one
/// list that the app's menus, the engine and Claude all go by.
pub const SOUNDS: [Sound; 7] = [
    Sound::Synth,
    Sound::Bass,
    Sound::ElectricPiano,
    Sound::WarmPad,
    Sound::Pluck,
    Sound::Lead,
    Sound::DrumKit,
];

/// What there is to say of a sound: its row in the table of sounds.
struct Row {
    /// The word for it in a project file and across the app.
    id: &'static str,
    /// What it is called.
    name: &'static str,
    /// Whether its notes are hits on pads, not pitches.
    kit: bool,
    /// The lowest and highest pitch of the rows an empty track of it shows.
    home: (u8, u8),
    /// What Claude is told a track with it is ("a bass"), or nothing for
    /// the synth, which is what a track is taken to be.
    told_as: Option<&'static str>,
}

/// The rows an empty track shows unless its sound sits somewhere else: C3 to B4.
const MIDDLE_ROWS: (u8, u8) = (48, 71);
/// The bass's rows: two octaves up from the bass guitar's lowest note, E1.
const BASS_ROWS: (u8, u8) = (28, 51);
/// The kit's rows: its pads.
const PAD_ROWS: (u8, u8) = (LOWEST_PAD_PITCH, LOWEST_PAD_PITCH + PADS.len() as u8 - 1);

impl Sound {
    /// The table of sounds: each one's row. A new sound is a row here (and
    /// a voice in the engine).
    const fn row(self) -> Row {
        match self {
            Sound::Synth => Row {
                id: "synth",
                name: SYNTH_TRACK_NAME,
                kit: false,
                home: MIDDLE_ROWS,
                told_as: None,
            },
            Sound::Bass => Row {
                id: "bass",
                name: "Bass",
                kit: false,
                home: BASS_ROWS,
                told_as: Some("a bass"),
            },
            Sound::ElectricPiano => Row {
                id: "epiano",
                name: "Electric piano",
                kit: false,
                home: MIDDLE_ROWS,
                told_as: Some("an electric piano"),
            },
            Sound::WarmPad => Row {
                id: "warm-pad",
                name: "Warm pad",
                kit: false,
                home: MIDDLE_ROWS,
                told_as: Some("a warm pad: a soft held synth sound"),
            },
            Sound::Pluck => Row {
                id: "pluck",
                name: "Pluck",
                kit: false,
                home: MIDDLE_ROWS,
                told_as: Some("a plucked synth sound"),
            },
            Sound::Lead => Row {
                id: "lead",
                name: "Lead",
                kit: false,
                home: MIDDLE_ROWS,
                told_as: Some("a lead synth sound"),
            },
            Sound::DrumKit => Row {
                id: "drums",
                name: "Drums",
                kit: true,
                home: PAD_ROWS,
                told_as: Some("a drum kit"),
            },
        }
    }

    /// The word for it in a project file and across the app.
    pub fn id(self) -> &'static str {
        self.row().id
    }

    /// The sound `id` is the word for, if there is one.
    pub fn with_id(id: &str) -> Option<Sound> {
        SOUNDS.into_iter().find(|sound| sound.id() == id)
    }

    /// What the sound is called, which is also what a new track with it is
    /// called until the user says otherwise ("Drums", then "Drums 2").
    pub fn track_name(self) -> &'static str {
        self.row().name
    }

    /// Whether its notes are hits on pads, not pitches: so that a note
    /// written for it means something else on a sound that is not.
    pub fn is_kit(self) -> bool {
        self.row().kit
    }

    /// The lowest and highest pitch of the rows a track with this sound
    /// shows while it has no notes: where the sound sits. Two octaves for a
    /// pitched sound; the pads, for the kit.
    pub fn home_range(self) -> (u8, u8) {
        self.row().home
    }

    /// What Claude is told a track with this sound is ("a bass"); nothing
    /// for the synth.
    pub(crate) fn told_as(self) -> Option<&'static str> {
        self.row().told_as
    }

    /// Whether a note of `pitch` is one this sound plays: a pad's, for the
    /// kit; any, for the rest.
    pub fn plays(self, pitch: u8) -> bool {
        !self.is_kit() || Pad::at_pitch(pitch).is_some()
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
    /// one of them a kit, is held to the kit's rule, which is the stricter;
    /// otherwise it is the first of those tracks' sounds.
    pub(crate) fn sound_of_clip(&self, clip: ClipId) -> Sound {
        let mut sounds = self
            .tracks()
            .iter()
            .filter(|track| track.placements.iter().any(|placed| placed.clip == clip))
            .map(|track| track.sound);
        let first = sounds.next().unwrap_or_default();
        if first.is_kit() { first } else { sounds.find(|sound| sound.is_kit()).unwrap_or(first) }
    }
}
