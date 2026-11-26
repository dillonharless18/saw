//! What a track plays its notes with: one of the sounds for pitches (the
//! synth, the bass, the electric piano, the saxes and the rest), or the drum kit, whose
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
    /// The sub bass: a deep, plain boom that dies away.
    SubBass,
    /// The organ: on at once, off at once, and steady between.
    Organ,
    /// The bell: struck, glassy, and it rings out.
    Bell,
    /// The strings: the warm pad's kind of sound, brighter and quicker to come in.
    Strings,
    /// The brass: it swells open as each note starts.
    Brass,
    /// The flute: soft and breathy, with a waver.
    Flute,
    /// The alto sax: reedy and breathy, with a waver. The saxes are one
    /// instrument in three sizes, each darker and sitting lower than the one before.
    AltoSax,
    /// The tenor sax: the middle one.
    TenorSax,
    /// The baritone sax: the biggest, darkest and lowest.
    BaritoneSax,
    /// The drum kit: a note is a hit on the pad its pitch stands for, and
    /// its length changes nothing.
    DrumKit,
}

/// Every sound a track can have, in the order they are offered: the one
/// list that the app's menus, the engine and Claude all go by.
pub const SOUNDS: [Sound; 16] = [
    Sound::Synth,
    Sound::Bass,
    Sound::SubBass,
    Sound::ElectricPiano,
    Sound::Organ,
    Sound::Bell,
    Sound::WarmPad,
    Sound::Strings,
    Sound::Pluck,
    Sound::Lead,
    Sound::Brass,
    Sound::Flute,
    Sound::AltoSax,
    Sound::TenorSax,
    Sound::BaritoneSax,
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

impl Row {
    const fn pitched(id: &'static str, name: &'static str, home: (u8, u8), told_as: Option<&'static str>) -> Row {
        Row { id, name, kit: false, home, told_as }
    }

    const fn kit(id: &'static str, name: &'static str, home: (u8, u8), told_as: Option<&'static str>) -> Row {
        Row { id, name, kit: true, home, told_as }
    }
}

const NOTES_IN_TWO_OCTAVES: u8 = 24;

const fn two_octaves_up_from(lowest: u8) -> (u8, u8) {
    (lowest, lowest + NOTES_IN_TWO_OCTAVES - 1)
}

const E1: u8 = 28;
const C2: u8 = 36;
const A_SHARP_2: u8 = 46;
const C3: u8 = 48;
const F3: u8 = 53;
const MIDDLE_C: u8 = 60;

/// The rows an empty track shows unless its sound sits somewhere else: C3 to B4.
const MIDDLE_ROWS: (u8, u8) = two_octaves_up_from(C3);
/// The bass's rows: two octaves up from the bass guitar's lowest note, E1.
const BASS_ROWS: (u8, u8) = two_octaves_up_from(E1);
/// The flute's rows: two octaves up from middle C, where it is played.
const FLUTE_ROWS: (u8, u8) = two_octaves_up_from(MIDDLE_C);
/// The saxes' rows, two octaves each from near the bottom of what each
/// plays: the alto's from F3, the tenor's from A#2, the baritone's from C2.
const ALTO_SAX_ROWS: (u8, u8) = two_octaves_up_from(F3);
/// The tenor sax's rows.
const TENOR_SAX_ROWS: (u8, u8) = two_octaves_up_from(A_SHARP_2);
/// The baritone sax's rows.
const BARITONE_SAX_ROWS: (u8, u8) = two_octaves_up_from(C2);
/// The kit's rows: its pads.
const PAD_ROWS: (u8, u8) = (LOWEST_PAD_PITCH, LOWEST_PAD_PITCH + PADS.len() as u8 - 1);

impl Sound {
    /// The table of sounds: each one's row. A new sound is a row here (and
    /// a voice in the engine).
    const fn row(self) -> Row {
        match self {
            Sound::Synth => Row::pitched("synth", SYNTH_TRACK_NAME, MIDDLE_ROWS, None),
            Sound::Bass => Row::pitched("bass", "Bass", BASS_ROWS, Some("a bass")),
            Sound::ElectricPiano => Row::pitched("epiano", "Electric piano", MIDDLE_ROWS, Some("an electric piano")),
            Sound::WarmPad => Row::pitched("warm-pad", "Warm pad", MIDDLE_ROWS, Some("a warm pad: a soft held synth sound")),
            Sound::Pluck => Row::pitched("pluck", "Pluck", MIDDLE_ROWS, Some("a plucked synth sound")),
            Sound::Lead => Row::pitched("lead", "Lead", MIDDLE_ROWS, Some("a lead synth sound")),
            Sound::SubBass => Row::pitched("sub-bass", "Sub bass", BASS_ROWS, Some("a sub bass: a deep boom that dies away")),
            Sound::Organ => Row::pitched("organ", "Organ", MIDDLE_ROWS, Some("an organ")),
            Sound::Bell => Row::pitched("bell", "Bell", MIDDLE_ROWS, Some("a bell: struck, and it rings out")),
            Sound::Strings => Row::pitched("strings", "Strings", MIDDLE_ROWS, Some("a string section")),
            Sound::Brass => Row::pitched("brass", "Brass", MIDDLE_ROWS, Some("a synth brass section")),
            Sound::Flute => Row::pitched("flute", "Flute", FLUTE_ROWS, Some("a flute")),
            Sound::AltoSax => Row::pitched("alto-sax", "Alto sax", ALTO_SAX_ROWS, Some("an alto sax")),
            Sound::TenorSax => Row::pitched("tenor-sax", "Tenor sax", TENOR_SAX_ROWS, Some("a tenor sax")),
            Sound::BaritoneSax => Row::pitched("baritone-sax", "Baritone sax", BARITONE_SAX_ROWS, Some("a baritone sax")),
            Sound::DrumKit => Row::kit("drums", "Drums", PAD_ROWS, Some("a drum kit")),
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
        let sounds = self
            .tracks()
            .iter()
            .filter(|track| track.placements.iter().any(|placed| placed.clip == clip))
            .map(|track| track.sound);
        Sound::strictest_of(sounds)
    }
}

impl Sound {
    fn strictest_of(mut sounds: impl Iterator<Item = Sound>) -> Sound {
        let first = sounds.next().unwrap_or_default();
        if first.is_kit() { first } else { sounds.find(|sound| sound.is_kit()).unwrap_or(first) }
    }
}

#[cfg(test)]
mod tests {
    use super::{SOUNDS, Sound};
    use crate::{Clip, Project, TimeSignature};

    #[test]
    fn claude_is_told_each_sound_in_its_own_words_and_nothing_for_the_synth() {
        let told: Vec<(Sound, Option<&str>)> = SOUNDS.iter().map(|sound| (*sound, sound.told_as())).collect();
        assert_eq!(
            told,
            [
                (Sound::Synth, None),
                (Sound::Bass, Some("a bass")),
                (Sound::SubBass, Some("a sub bass: a deep boom that dies away")),
                (Sound::ElectricPiano, Some("an electric piano")),
                (Sound::Organ, Some("an organ")),
                (Sound::Bell, Some("a bell: struck, and it rings out")),
                (Sound::WarmPad, Some("a warm pad: a soft held synth sound")),
                (Sound::Strings, Some("a string section")),
                (Sound::Pluck, Some("a plucked synth sound")),
                (Sound::Lead, Some("a lead synth sound")),
                (Sound::Brass, Some("a synth brass section")),
                (Sound::Flute, Some("a flute")),
                (Sound::AltoSax, Some("an alto sax")),
                (Sound::TenorSax, Some("a tenor sax")),
                (Sound::BaritoneSax, Some("a baritone sax")),
                (Sound::DrumKit, Some("a drum kit")),
            ]
        );
    }

    fn a_clip_on_tracks_playing(sounds: &[Sound]) -> Sound {
        let mut p = Project::new(120.0, TimeSignature::new(4, 4));
        let clip = p.add_clip(Clip::midi(p.length_ticks(), Vec::new()));
        for sound in sounds {
            let track = p.add_track_playing("Track", *sound);
            p.place_clip(track, clip, 0);
        }
        p.sound_of_clip(clip)
    }

    #[test]
    fn a_clip_on_no_track_is_played_with_the_synth() {
        assert_eq!(a_clip_on_tracks_playing(&[]), Sound::Synth);
    }

    #[test]
    fn a_clip_is_played_with_the_sound_of_the_track_it_is_on() {
        assert_eq!(a_clip_on_tracks_playing(&[Sound::Bass]), Sound::Bass);
    }

    #[test]
    fn a_clip_on_several_tracks_of_pitches_is_played_with_the_first_ones_sound() {
        assert_eq!(a_clip_on_tracks_playing(&[Sound::Organ, Sound::Bass]), Sound::Organ);
    }

    #[test]
    fn a_clip_on_several_tracks_one_of_them_a_kit_is_held_to_the_kits_rule_wherever_the_kit_is() {
        assert_eq!(a_clip_on_tracks_playing(&[Sound::Bass, Sound::DrumKit]), Sound::DrumKit);
        assert_eq!(a_clip_on_tracks_playing(&[Sound::DrumKit, Sound::Bass]), Sound::DrumKit);
        assert_eq!(a_clip_on_tracks_playing(&[Sound::Bass, Sound::Organ, Sound::DrumKit]), Sound::DrumKit);
    }
}
