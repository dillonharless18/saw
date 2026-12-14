use crate::{Clip, Command, DEFAULT_TEMPO, Note, Project, SYNTH_TRACK_NAME, Sound, TimeSignature, TrackId};

const EIGHTH: u64 = 480;

const DEMO_TEMPO_BPM: f64 = 110.0;

struct HeldChord {
    root: u8,
    arpeggio: [u8; 4],
}

const F2: u8 = 41;
const A2: u8 = 45;
const F3: u8 = 53;
const A3: u8 = 57;
const C4: u8 = 60;
const E4: u8 = 64;
const F4: u8 = 65;
const A4: u8 = 69;

const A_MINOR: HeldChord = HeldChord { root: A2, arpeggio: [A3, C4, E4, A4] };
const F_MAJOR: HeldChord = HeldChord { root: F2, arpeggio: [F3, A3, C4, F4] };
const ONE_CHORD_A_BAR: [HeldChord; 2] = [A_MINOR, F_MAJOR];
const DEMO_BARS: u32 = ONE_CHORD_A_BAR.len() as u32;

const EIGHTHS_UP_AND_BACK: [usize; 8] = [0, 1, 2, 3, 2, 1, 2, 3];
const ROOT_LET_GO_BEFORE_THE_BAR_ENDS: u64 = EIGHTH / 2;
const GAP_AFTER_EACH_EIGHTH: u64 = 60;
const ROOT_VELOCITY: u8 = 90;
const ON_BEAT_VELOCITY: u8 = 100;
const OFF_BEAT_VELOCITY: u8 = 76;

fn demo_notes(ticks_per_bar: u64) -> Vec<Note> {
    let mut notes = Vec::new();
    for (i, chord) in ONE_CHORD_A_BAR.iter().enumerate() {
        let bar_start = i as u64 * ticks_per_bar;
        notes.push(Note::new(chord.root, bar_start, ticks_per_bar - ROOT_LET_GO_BEFORE_THE_BAR_ENDS, ROOT_VELOCITY));
        for (step, tone) in EIGHTHS_UP_AND_BACK.into_iter().enumerate() {
            let step = step as u64;
            let velocity = if step.is_multiple_of(2) { ON_BEAT_VELOCITY } else { OFF_BEAT_VELOCITY };
            notes.push(Note::new(chord.arpeggio[tone], bar_start + step * EIGHTH, EIGHTH - GAP_AFTER_EACH_EIGHTH, velocity));
        }
    }
    notes
}

impl Project {
    pub(crate) fn add_track_holding(&mut self, name: &str, sound: Sound, clip: Clip) -> TrackId {
        let clip = self.add_clip(clip.named(name));
        let track = self.add_track_playing(name, sound);
        self.place_clip(track, clip, 0);
        track
    }

    pub fn empty(time_signature: TimeSignature) -> Project {
        let name = Project::new(DEFAULT_TEMPO, time_signature).name_for_added_track();
        Project::empty_with_track_named(&name, time_signature)
    }

    pub fn empty_with_track_named(name: &str, time_signature: TimeSignature) -> Project {
        let mut p = Project::new(DEFAULT_TEMPO, time_signature);
        p.add_track_holding(name, Sound::Synth, Clip::midi(p.length_ticks(), Vec::new()));
        p
    }

    pub fn demo() -> Project {
        let mut p = Project::new(DEMO_TEMPO_BPM, TimeSignature::new(4, 4));
        let bar = p.time_signature().ticks_per_bar();
        let notes = demo_notes(bar);
        p.add_track_holding(SYNTH_TRACK_NAME, Sound::Synth, Clip::midi(u64::from(DEMO_BARS) * bar, notes));
        p.apply(Command::SetLength { bars: DEMO_BARS }).expect("two bars is a valid length");
        p
    }
}
