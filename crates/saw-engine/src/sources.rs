use crate::drums::DrumKit;
use crate::gains::Gains;
use crate::route::Route;
use crate::samples::SamplePlayer;
use crate::stereo::Stereo;
use crate::synth::{CHORD_VOICES, NoteKey, ONE_NOTE_VOICES, Synth, Voicing};
use crate::{Played, Sequence, SequenceNote};

pub(crate) struct Sources {
    pub synth: Synth<CHORD_VOICES>,
    pub one_note: Synth<ONE_NOTE_VOICES>,
    pub drums: DrumKit,
    pub samples: SamplePlayer,
    pub next_note: usize,
    pub next_region: usize,
}

impl Sources {
    pub fn new(sample_rate: u32) -> Sources {
        Sources {
            synth: Synth::new(sample_rate, Voicing::Chords),
            one_note: Synth::new(sample_rate, Voicing::OneNotePerTrack),
            drums: DrumKit::new(sample_rate),
            samples: SamplePlayer::new(sample_rate),
            next_note: 0,
            next_region: 0,
        }
    }

    pub fn placed_at(&mut self, sequence: &Sequence, frame: u64) {
        self.next_note = sequence.first_note_at_or_after(frame);
        self.next_region = sequence.first_region_at_or_after(frame);
    }

    pub fn release_every_held_voice(&mut self) {
        self.synth.release_all();
        self.one_note.release_all();
        self.samples.release_all();
    }

    pub fn release_the_voices_of(&mut self, track: u32) {
        self.synth.release_the_track(track);
        self.one_note.release_the_track(track);
        self.samples.release_the_track(track);
    }

    pub fn is_silent(&self) -> bool {
        self.synth.is_silent() && self.one_note.is_silent() && self.drums.is_silent() && self.samples.is_silent()
    }

    pub fn reset(&mut self) {
        self.synth.reset();
        self.one_note.reset();
        self.drums.reset();
        self.samples.reset();
    }

    pub fn keep_what_is_still_there(&mut self, sequence: &Sequence, position: u64, rerouted: impl Fn(Route, u32) -> Route + Copy) {
        let place_of = |key: NoteKey| sequence.place_of(key);
        let heard_at_the_playhead = |key: NoteKey| sequence.place_heard_at(key, position);
        self.synth.retain(place_of, rerouted);
        self.one_note.retain(heard_at_the_playhead, rerouted);
        self.drums.reroute(rerouted);
        self.samples.retain(&sequence.regions, position, rerouted);
    }

    pub fn hold_the_notes_running_at(&mut self, sequence: &Sequence, frame: u64, plays: impl Fn(u32) -> bool) {
        for n in 0..self.next_note {
            let note = sequence.notes[n];
            if note.started_before_and_heard_at(frame) && plays(note.key.track) {
                self.hold(note);
            }
        }
    }

    pub fn catch_up_to(&mut self, sequence: &Sequence, at: u64, plays: impl Fn(u32) -> bool, heard_at: impl Fn(Route) -> Gains) {
        while let Some(note) = sequence.note_due(self.next_note, at) {
            if plays(note.key.track) {
                self.start(note, sequence, &heard_at);
            }
            self.next_note += 1;
        }
        while let Some(region) = sequence.region_due(self.next_region, at) {
            if plays(region.key.track) && at < region.end_frame {
                self.samples.start(region, at, &heard_at);
            }
            self.next_region += 1;
        }
    }

    pub fn start_the_regions_running_at(&mut self, sequence: &Sequence, frame: u64, plays: impl Fn(u32) -> bool, heard_at: impl Fn(Route) -> Gains) {
        let running = sequence.regions[..self.next_region].iter().filter(|r| r.started_before_and_plays_at(frame) && plays(r.key.track));
        for region in running {
            self.samples.start(region, frame, &heard_at);
        }
    }

    pub fn start_due_regions(&mut self, sequence: &Sequence, position: u64, plays: impl Fn(u32) -> bool, heard_at: impl Fn(Route) -> Gains) {
        while let Some(region) = sequence.region_due(self.next_region, position) {
            if region.start_frame == position && plays(region.key.track) {
                self.samples.start(region, position, &heard_at);
            }
            self.next_region += 1;
        }
    }

    pub fn hold(&mut self, note: SequenceNote) {
        match note.played {
            Played::Held(settings) => self.synth.note_on(note.key, settings, note.level_slot, note.velocity, note.end_frame, note.glide_frames),
            Played::OneAtATime(settings) => self.one_note.note_on(note.key, settings, note.level_slot, note.velocity, note.end_frame, note.glide_frames),
            Played::Hit(_) => {}
        }
    }

    pub fn start(&mut self, note: SequenceNote, sequence: &Sequence, heard_at: impl Fn(Route) -> Gains) {
        match note.played {
            Played::Hit(_) if sequence.is_silent_throughout(note.level_slot) => {}
            Played::Hit(pad) => self.drums.strike(pad, note.key, note.level_slot, note.velocity, heard_at),
            Played::OneAtATime(settings) if note.glides_in => {
                self.one_note.glide_on(note.key, settings, note.level_slot, note.velocity, note.end_frame, note.glide_frames)
            }
            Played::Held(_) | Played::OneAtATime(_) => self.hold(note),
        }
    }

    pub fn next_samples(&mut self, position: u64, fade: f32) -> impl Iterator<Item = (Route, Stereo)> + '_ {
        let chords = self.synth.next_samples(position);
        let one_note = self.one_note.next_samples(position);
        let hits = self.drums.next_samples();
        let sources = chords.chain(one_note).chain(hits).chain(self.samples.next_samples());
        sources.map(move |(route, sample)| (route, sample * fade))
    }
}
