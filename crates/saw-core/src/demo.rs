//! The projects the app can start from: an empty one, and the demo loop.

use crate::{Clip, Command, DEFAULT_TEMPO, Note, Project, SYNTH_TRACK_NAME, Sound, TimeSignature, TrackId};

const EIGHTH: u64 = 480;

impl Project {
    /// Add a track called `name`, playing `sound`, holding `clip` from the start of bar 1.
    pub(crate) fn add_track_holding(&mut self, name: &str, sound: Sound, clip: Clip) -> TrackId {
        let clip = self.add_clip(clip);
        let track = self.add_track_playing(name, sound);
        self.place_clip(track, clip, 0);
        track
    }

    /// A new project with nothing in it: the default length and tempo, in
    /// `time_signature`, with one synth track that can be written into
    /// anywhere up to the project's end.
    pub fn empty(time_signature: TimeSignature) -> Project {
        let mut p = Project::new(DEFAULT_TEMPO, time_signature);
        p.add_track_holding(SYNTH_TRACK_NAME, Sound::Synth, Clip::midi(p.length_ticks(), Vec::new()));
        p
    }

    /// A 2-bar synthwave-style loop at 110 bpm: an eighth-note arpeggio over
    /// held roots, A minor then F major, looping bars 1–2.
    pub fn demo() -> Project {
        let mut p = Project::new(110.0, TimeSignature::new(4, 4));
        let bar = p.time_signature().ticks_per_bar();

        // (root, arpeggio) per bar, MIDI note numbers.
        let bars: [(u8, [u8; 4]); 2] = [
            (45, [57, 60, 64, 69]), // A2 | A3 C4 E4 A4
            (41, [53, 57, 60, 65]), // F2 | F3 A3 C4 F4
        ];
        let mut notes = Vec::new();
        for (i, (root, arp)) in bars.iter().enumerate() {
            let bar_start = i as u64 * bar;
            notes.push(Note::new(*root, bar_start, bar - EIGHTH / 2, 90));
            for step in 0..8u64 {
                let pitch = arp[[0, 1, 2, 3, 2, 1, 2, 3][step as usize]];
                let velocity = if step % 2 == 0 { 100 } else { 76 };
                notes.push(Note::new(pitch, bar_start + step * EIGHTH, EIGHTH - 60, velocity));
            }
        }

        p.add_track_holding(SYNTH_TRACK_NAME, Sound::Synth, Clip::midi(2 * bar, notes));
        // Two bars, looping whole (the loop follows the length).
        p.apply(Command::SetLength { bars: 2 }).expect("two bars is a valid length");
        p
    }
}
