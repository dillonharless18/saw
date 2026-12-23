use rtrb::{Consumer, Producer, RingBuffer};
use saw_core::TrackId;

use crate::drums::DrumKit;
use crate::gains::Gains;
use crate::midi::{Control, KeyEvent};
use crate::route::Route;
use crate::stereo::Stereo;
use crate::synth::{CHORD_VOICES, NoteKey, ONE_NOTE_VOICES, Synth, Voicing};
use crate::Played;

const LIVE_KEY_QUEUE_CAPACITY: usize = 1_024;
const HELD_UNTIL_ITS_KEY_UP: u64 = u64::MAX;
const NO_PLAYHEAD: u64 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LiveKey {
    Key { track: u32, event: KeyEvent },
    Control { track: u32, control: Control },
    AllUp,
}

pub struct LiveKeys(Producer<LiveKey>);

impl LiveKeys {
    pub fn key(&mut self, track: TrackId, event: KeyEvent) {
        self.send(LiveKey::Key { track: track.0, event });
    }

    pub fn control(&mut self, track: TrackId, control: Control) {
        self.send(LiveKey::Control { track: track.0, control });
    }

    pub fn all_keys_up(&mut self) {
        self.send(LiveKey::AllUp);
    }

    fn send(&mut self, key: LiveKey) {
        let _dropped_if_the_audio_thread_has_stalled = self.0.push(key);
    }
}

pub(crate) fn live_key_queue() -> (LiveKeys, Consumer<LiveKey>) {
    let (keys, played) = RingBuffer::new(LIVE_KEY_QUEUE_CAPACITY);
    (LiveKeys(keys), played)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Press {
    pub track: u32,
    pub pitch: u8,
    pub velocity: u8,
    pub level_slot: usize,
    pub played: Played,
    pub glide_frames: u32,
}

fn key_of_press(track: u32, pitch: u8, press_number: u64) -> NoteKey {
    NoteKey { track, pitch, start_tick: press_number }
}

pub(crate) struct LiveVoices {
    chords: Synth<CHORD_VOICES>,
    one_note: Synth<ONE_NOTE_VOICES>,
    drums: DrumKit,
    presses: u64,
}

impl LiveVoices {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            chords: Synth::new(sample_rate, Voicing::Chords),
            one_note: Synth::new(sample_rate, Voicing::OneNotePerTrack),
            drums: DrumKit::new(sample_rate),
            presses: 0,
        }
    }

    pub fn down(&mut self, press: Press, heard_at: impl Fn(Route) -> Gains) {
        let key = key_of_press(press.track, press.pitch, self.next_press_number());
        let (slot, velocity) = (press.level_slot, press.velocity);
        match press.played {
            Played::Hit(pad) => self.drums.strike(pad, key, slot, velocity, heard_at),
            Played::Held(settings) => self.chords.note_on(key, settings, slot, velocity, HELD_UNTIL_ITS_KEY_UP, press.glide_frames),
            Played::OneAtATime(settings) => {
                self.one_note.glide_on(key, settings, slot, velocity, HELD_UNTIL_ITS_KEY_UP, press.glide_frames)
            }
        }
    }

    fn next_press_number(&mut self) -> u64 {
        let number = self.presses;
        self.presses += 1;
        number
    }

    pub fn up(&mut self, track: u32, pitch: u8) {
        self.chords.release_key(track, pitch);
        self.one_note.release_key(track, pitch);
    }

    pub fn all_up(&mut self) {
        self.chords.release_all();
        self.one_note.release_all();
    }

    pub fn reroute(&mut self, rerouted: impl Fn(Route, u32) -> Route + Copy) {
        self.chords.reroute(rerouted);
        self.one_note.reroute(rerouted);
        self.drums.reroute(rerouted);
    }

    pub fn is_silent(&self) -> bool {
        self.chords.is_silent() && self.one_note.is_silent() && self.drums.is_silent()
    }

    pub fn next_samples(&mut self) -> impl Iterator<Item = (Route, Stereo)> + '_ {
        let chords = self.chords.next_samples(NO_PLAYHEAD);
        let one_note = self.one_note.next_samples(NO_PLAYHEAD);
        chords.chain(one_note).chain(self.drums.next_samples())
    }

    #[cfg(test)]
    pub fn pitches_on(&self, track: u32) -> Vec<f32> {
        self.chords.pitches_on(track).chain(self.one_note.pitches_on(track)).collect()
    }
}
