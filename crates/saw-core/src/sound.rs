use std::collections::HashSet;

use crate::scale::NOTES_IN_AN_OCTAVE;
use crate::{ClipId, Project, SYNTH_TRACK_NAME, TrackId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Sound {
    #[default]
    Synth,
    Bass,
    ElectricPiano,
    WarmPad,
    Pluck,
    Lead,
    SubBass,
    Organ,
    Bell,
    Strings,
    Brass,
    Flute,
    AltoSax,
    TenorSax,
    BaritoneSax,
    DrumKit,
}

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

struct Row {
    id: &'static str,
    track_name: &'static str,
    is_kit: bool,
    home_range: (u8, u8),
    told_as: Option<&'static str>,
    one_note_at_a_time: bool,
}

impl Row {
    const fn pitched(id: &'static str, track_name: &'static str, home_range: (u8, u8), told_as: Option<&'static str>) -> Row {
        Row { id, track_name, is_kit: false, home_range, told_as, one_note_at_a_time: false }
    }

    const fn kit(id: &'static str, track_name: &'static str, home_range: (u8, u8), told_as: Option<&'static str>) -> Row {
        Row { id, track_name, is_kit: true, home_range, told_as, one_note_at_a_time: false }
    }

    const fn one_note_at_a_time(self) -> Row {
        Row { one_note_at_a_time: true, ..self }
    }
}

const NOTES_IN_TWO_OCTAVES: u8 = 2 * NOTES_IN_AN_OCTAVE;

const fn two_octaves_up_from(lowest: u8) -> (u8, u8) {
    (lowest, lowest + NOTES_IN_TWO_OCTAVES - 1)
}

const BASS_GUITAR_LOWEST_E1: u8 = 28;
const BARITONE_SAX_LOW_C2: u8 = 36;
const TENOR_SAX_LOW_A_SHARP_2: u8 = 46;
const C3: u8 = 48;
const ALTO_SAX_LOW_F3: u8 = 53;
const MIDDLE_C: u8 = 60;

const C3_TO_B4: (u8, u8) = two_octaves_up_from(C3);
const BASS_ROWS: (u8, u8) = two_octaves_up_from(BASS_GUITAR_LOWEST_E1);
const FLUTE_ROWS: (u8, u8) = two_octaves_up_from(MIDDLE_C);
const ALTO_SAX_ROWS: (u8, u8) = two_octaves_up_from(ALTO_SAX_LOW_F3);
const TENOR_SAX_ROWS: (u8, u8) = two_octaves_up_from(TENOR_SAX_LOW_A_SHARP_2);
const BARITONE_SAX_ROWS: (u8, u8) = two_octaves_up_from(BARITONE_SAX_LOW_C2);
const PAD_ROWS: (u8, u8) = lowest_and_highest_pad_pitch();

impl Sound {
    const fn row(self) -> Row {
        match self {
            Sound::Synth => Row::pitched("synth", SYNTH_TRACK_NAME, C3_TO_B4, None),
            Sound::Bass => Row::pitched("bass", "Bass", BASS_ROWS, Some("a bass")).one_note_at_a_time(),
            Sound::ElectricPiano => Row::pitched("epiano", "Electric piano", C3_TO_B4, Some("an electric piano")),
            Sound::WarmPad => Row::pitched("warm-pad", "Warm pad", C3_TO_B4, Some("a warm pad: a soft held synth sound")),
            Sound::Pluck => Row::pitched("pluck", "Pluck", C3_TO_B4, Some("a plucked synth sound")),
            Sound::Lead => Row::pitched("lead", "Lead", C3_TO_B4, Some("a lead synth sound")),
            Sound::SubBass => Row::pitched("sub-bass", "Sub bass", BASS_ROWS, Some("a sub bass (a deep boom that dies away)")).one_note_at_a_time(),
            Sound::Organ => Row::pitched("organ", "Organ", C3_TO_B4, Some("an organ")),
            Sound::Bell => Row::pitched("bell", "Bell", C3_TO_B4, Some("a bell: struck, and it rings out")),
            Sound::Strings => Row::pitched("strings", "Strings", C3_TO_B4, Some("a string section")),
            Sound::Brass => Row::pitched("brass", "Brass", C3_TO_B4, Some("a synth brass section")),
            Sound::Flute => Row::pitched("flute", "Flute", FLUTE_ROWS, Some("a flute")),
            Sound::AltoSax => Row::pitched("alto-sax", "Alto sax", ALTO_SAX_ROWS, Some("an alto sax")),
            Sound::TenorSax => Row::pitched("tenor-sax", "Tenor sax", TENOR_SAX_ROWS, Some("a tenor sax")),
            Sound::BaritoneSax => Row::pitched("baritone-sax", "Baritone sax", BARITONE_SAX_ROWS, Some("a baritone sax")),
            Sound::DrumKit => Row::kit("drums", "Drums", PAD_ROWS, Some("a drum kit")),
        }
    }

    pub fn id(self) -> &'static str {
        self.row().id
    }

    pub fn with_id(id: &str) -> Option<Sound> {
        SOUNDS.into_iter().find(|sound| sound.id() == id)
    }

    pub fn track_name(self) -> &'static str {
        self.row().track_name
    }

    pub fn is_kit(self) -> bool {
        self.row().is_kit
    }

    pub fn home_range(self) -> (u8, u8) {
        self.row().home_range
    }

    pub fn plays_one_note_at_a_time(self) -> bool {
        self.row().one_note_at_a_time
    }

    pub(crate) fn told_as(self) -> Option<&'static str> {
        self.row().told_as
    }

    pub fn plays(self, pitch: u8) -> bool {
        !self.is_kit() || Pad::at_pitch(pitch).is_some()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrackKind {
    Instrument(Sound),
    Audio,
}

pub const AUDIO_WORD: &str = "audio";
const AUDIO_TRACK_NAME: &str = "Audio";

impl TrackKind {
    pub fn sound(self) -> Option<Sound> {
        match self {
            TrackKind::Instrument(sound) => Some(sound),
            TrackKind::Audio => None,
        }
    }

    pub fn word(self) -> &'static str {
        self.sound().map_or(AUDIO_WORD, Sound::id)
    }

    pub fn called(word: &str) -> Option<TrackKind> {
        if word == AUDIO_WORD { Some(TrackKind::Audio) } else { Sound::with_id(word).map(TrackKind::Instrument) }
    }

    pub fn track_name(self) -> &'static str {
        self.sound().map_or(AUDIO_TRACK_NAME, Sound::track_name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pad {
    Kick,
    Rim,
    Snare,
    Clap,
    LowTom,
    MidTom,
    HighTom,
    ClosedHat,
    OpenHat,
    Crash,
    Ride,
    China,
    Splash,
    Tambourine,
    Cowbell,
    HighBongo,
    LowBongo,
    HighConga,
    LowConga,
    HighTimbale,
    LowTimbale,
    Shaker,
    Clave,
}

pub const PADS_BEFORE_THE_RIM_AND_CYMBALS: [Pad; 8] = [Pad::Kick, Pad::Snare, Pad::Clap, Pad::LowTom, Pad::MidTom, Pad::HighTom, Pad::ClosedHat, Pad::OpenHat];

pub const PADS: [Pad; 23] = [
    Pad::Kick,
    Pad::Rim,
    Pad::Snare,
    Pad::Clap,
    Pad::LowTom,
    Pad::MidTom,
    Pad::HighTom,
    Pad::ClosedHat,
    Pad::OpenHat,
    Pad::Crash,
    Pad::Ride,
    Pad::China,
    Pad::Splash,
    Pad::Tambourine,
    Pad::Cowbell,
    Pad::HighBongo,
    Pad::LowBongo,
    Pad::HighConga,
    Pad::LowConga,
    Pad::HighTimbale,
    Pad::LowTimbale,
    Pad::Shaker,
    Pad::Clave,
];

impl Pad {
    pub fn name(self) -> &'static str {
        match self {
            Pad::Kick => "kick",
            Pad::Rim => "rim",
            Pad::Snare => "snare",
            Pad::Clap => "clap",
            Pad::LowTom => "low tom",
            Pad::MidTom => "mid tom",
            Pad::HighTom => "high tom",
            Pad::ClosedHat => "closed hat",
            Pad::OpenHat => "open hat",
            Pad::Crash => "crash",
            Pad::Ride => "ride",
            Pad::China => "china",
            Pad::Splash => "splash",
            Pad::Tambourine => "tambourine",
            Pad::Cowbell => "cowbell",
            Pad::HighBongo => "high bongo",
            Pad::LowBongo => "low bongo",
            Pad::HighConga => "high conga",
            Pad::LowConga => "low conga",
            Pad::HighTimbale => "high timbale",
            Pad::LowTimbale => "low timbale",
            Pad::Shaker => "shaker",
            Pad::Clave => "clave",
        }
    }

    pub const fn pitch(self) -> u8 {
        match self {
            Pad::Kick => 36,
            Pad::Rim => 37,
            Pad::Snare => 38,
            Pad::Clap => 39,
            Pad::LowTom => 45,
            Pad::MidTom => 47,
            Pad::HighTom => 50,
            Pad::ClosedHat => 42,
            Pad::OpenHat => 46,
            Pad::Crash => 49,
            Pad::Ride => 51,
            Pad::China => 52,
            Pad::Splash => 55,
            Pad::Tambourine => 54,
            Pad::Cowbell => 56,
            Pad::HighBongo => 60,
            Pad::LowBongo => 61,
            Pad::HighConga => 63,
            Pad::LowConga => 64,
            Pad::HighTimbale => 65,
            Pad::LowTimbale => 66,
            Pad::Shaker => 70,
            Pad::Clave => 75,
        }
    }

    pub fn at_pitch(pitch: u8) -> Option<Pad> {
        PADS.into_iter().find(|pad| pad.pitch() == pitch)
    }

    pub const fn band(self) -> DrumBand {
        match self {
            Pad::Kick | Pad::LowTom => DrumBand::Low,
            Pad::Rim
            | Pad::Snare
            | Pad::Clap
            | Pad::MidTom
            | Pad::HighTom
            | Pad::Cowbell
            | Pad::HighBongo
            | Pad::LowBongo
            | Pad::HighConga
            | Pad::LowConga
            | Pad::HighTimbale
            | Pad::LowTimbale
            | Pad::Clave => DrumBand::Mid,
            Pad::ClosedHat | Pad::OpenHat | Pad::Crash | Pad::Ride | Pad::China | Pad::Splash | Pad::Tambourine | Pad::Shaker => DrumBand::High,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DrumBand {
    Low,
    Mid,
    High,
}

const fn lowest_and_highest_pad_pitch() -> (u8, u8) {
    let mut lowest = u8::MAX;
    let mut highest = u8::MIN;
    let mut place = 0;
    while place < PADS.len() {
        let pitch = PADS[place].pitch();
        if pitch < lowest {
            lowest = pitch;
        }
        if pitch > highest {
            highest = pitch;
        }
        place += 1;
    }
    (lowest, highest)
}

pub(crate) fn kit_pitches() -> [u8; PADS.len()] {
    PADS.map(Pad::pitch)
}

pub(crate) fn pad_stepped(kit: &[u8], pitch: u8, pads: i32) -> Option<u8> {
    let from = kit.iter().position(|pad| *pad == pitch)?;
    let to = from.checked_add_signed(isize::try_from(pads).ok()?)?;
    kit.get(to).copied()
}

impl Project {
    pub fn kit_tracks(&self) -> HashSet<TrackId> {
        self.tracks().iter().filter(|track| track.sound().is_some_and(Sound::is_kit)).map(|track| track.id).collect()
    }

    pub(crate) fn sound_of_clip(&self, clip: ClipId) -> Sound {
        self.clips_placed([clip]).sound_of(clip)
    }

}

impl Sound {
    pub(crate) fn strictest_of(mut sounds: impl Iterator<Item = Sound>) -> Sound {
        let first = sounds.next().unwrap_or_default();
        if first.is_kit() { first } else { sounds.find(|sound| sound.is_kit()).unwrap_or(first) }
    }
}

#[cfg(test)]
mod tests {
    use super::{SOUNDS, Sound, pad_stepped};
    use crate::{Clip, Project, TimeSignature};

    #[test]
    fn a_pad_step_goes_along_the_kits_list_of_pads_and_not_by_pitch() {
        const CLOSED_HAT: u8 = 42;
        const KICK: u8 = 36;
        const CRASH: u8 = 49;
        const SNARE: u8 = 38;
        let scattered_kit = [CLOSED_HAT, KICK, CRASH, SNARE];

        assert_eq!(pad_stepped(&scattered_kit, CLOSED_HAT, 1), Some(KICK), "the next pad is 6 below");
        assert_eq!(pad_stepped(&scattered_kit, KICK, 1), Some(CRASH), "the next pad is 13 above");
        assert_eq!(pad_stepped(&scattered_kit, CRASH, -2), Some(CLOSED_HAT));
        assert_eq!(pad_stepped(&scattered_kit, SNARE, 1), None, "past the top pad");
        assert_eq!(pad_stepped(&scattered_kit, CLOSED_HAT, -1), None, "past the bottom pad");
        assert_eq!(pad_stepped(&scattered_kit, KICK, i32::MAX), None);
        assert_eq!(pad_stepped(&scattered_kit, KICK, i32::MIN), None);
        assert_eq!(pad_stepped(&scattered_kit, CLOSED_HAT + 1, 1), None, "a pitch on no pad");
    }

    #[test]
    fn claude_is_told_each_sound_in_its_own_words_and_nothing_for_the_synth() {
        let told: Vec<(Sound, Option<&str>)> = SOUNDS.iter().map(|sound| (*sound, sound.told_as())).collect();
        assert_eq!(
            told,
            [
                (Sound::Synth, None),
                (Sound::Bass, Some("a bass")),
                (Sound::SubBass, Some("a sub bass (a deep boom that dies away)")),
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
    fn every_clips_sound_found_at_once_is_the_sound_found_for_it_alone() {
        let lists: [&[Sound]; 6] = [
            &[],
            &[Sound::Bass],
            &[Sound::Organ, Sound::Bass],
            &[Sound::Bass, Sound::DrumKit],
            &[Sound::DrumKit, Sound::Bass],
            &[Sound::Bass, Sound::Organ, Sound::DrumKit],
        ];
        let mut p = Project::new(120.0, TimeSignature::new(4, 4));
        let mut clips = Vec::new();
        for sounds in lists {
            let clip = p.add_clip(Clip::midi(p.length_ticks(), Vec::new()));
            for sound in sounds {
                let track = p.add_track_playing("Track", *sound);
                p.place_clip(track, clip, 0);
            }
            clips.push(clip);
        }
        let shared = p.add_clip(Clip::midi(p.length_ticks(), Vec::new()));
        let tracks: Vec<_> = p.tracks().iter().map(|t| t.id).collect();
        for track in tracks {
            p.place_clip(track, shared, 0);
        }
        clips.push(shared);

        let at_once = p.clips_placed(clips.iter().copied());

        for clip in clips {
            assert_eq!(at_once.sound_of(clip), p.sound_of_clip(clip), "clip {}", clip.0);
        }
    }

    #[test]
    fn a_clip_on_several_tracks_one_of_them_a_kit_is_held_to_the_kits_rule_wherever_the_kit_is() {
        assert_eq!(a_clip_on_tracks_playing(&[Sound::Bass, Sound::DrumKit]), Sound::DrumKit);
        assert_eq!(a_clip_on_tracks_playing(&[Sound::DrumKit, Sound::Bass]), Sound::DrumKit);
        assert_eq!(a_clip_on_tracks_playing(&[Sound::Bass, Sound::Organ, Sound::DrumKit]), Sound::DrumKit);
    }
}
