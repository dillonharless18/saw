use std::hint;
use std::sync::Arc;
use std::sync::atomic::AtomicU32;
use std::sync::atomic::Ordering::{Acquire, Relaxed, Release};
use std::time::{Duration, Instant};

use super::region::{MOST_FRAMES, MOST_NOTES, Region, Shared};
use crate::host_time::Transport;
use crate::plugin::{Frame, NoteAt, NoteEvent};
use crate::wire::note_words;

const NO_AUDIO_IN: usize = 0;
const NO_NOTE: NoteAt = NoteAt { frame: 0, event: NoteEvent::Off { pitch: 0 } };

pub struct Asker {
    region: Arc<Region>,
    kept: Box<[NoteAt; MOST_NOTES]>,
    kept_count: usize,
    reset_first: bool,
    now: Transport,
    asked: u32,
}

pub struct Answer<'a> {
    shared: &'a Shared,
    frames: usize,
}

fn at(side: &[AtomicU32], index: usize) -> f32 {
    f32::from_bits(side[index].load(Relaxed))
}

impl Answer<'_> {
    pub fn frames(&self) -> impl Iterator<Item = Frame> + '_ {
        (0..self.frames).map(move |index| Frame { left: at(&self.shared.left, index), right: at(&self.shared.right, index) })
    }
}

impl Asker {
    pub(super) fn new(region: Arc<Region>) -> Asker {
        let asked = region.shared().asked.load(Acquire);
        Asker { region, kept: Box::new([NO_NOTE; MOST_NOTES]), kept_count: 0, reset_first: false, now: Transport::STOPPED, asked }
    }

    pub fn hear(&mut self, note: NoteAt) {
        if let Some(kept) = self.kept.get_mut(self.kept_count) {
            *kept = note;
            self.kept_count += 1;
        }
    }

    pub fn reset(&mut self) {
        self.kept_count = 0;
        self.reset_first = true;
    }

    pub fn told(&mut self, now: Transport) {
        self.now = now;
    }

    pub fn is_answering(&self) -> bool {
        self.region.shared().answered.load(Acquire) != self.asked
    }

    pub fn ask(&mut self, frames: usize, deadline: Duration) -> Option<Answer<'_>> {
        let frames = self.ask_ahead(frames)?;
        self.answered_by(frames, deadline)
    }

    pub fn ask_ahead(&mut self, frames: usize) -> Option<usize> {
        if self.is_answering() {
            return None;
        }
        let frames = frames.min(MOST_FRAMES);
        self.put_the_question(frames, NO_AUDIO_IN);
        Some(frames)
    }

    pub fn answer_asked_ahead(&self, frames: usize, deadline: Duration) -> Option<Answer<'_>> {
        self.answered_by(frames, deadline)
    }

    pub fn ask_through(&mut self, audio_in: impl IntoIterator<Item = Frame>, deadline: Duration) -> Option<Answer<'_>> {
        let frames = self.ask_through_ahead(audio_in)?;
        self.answered_by(frames, deadline)
    }

    pub fn ask_through_ahead(&mut self, audio_in: impl IntoIterator<Item = Frame>) -> Option<usize> {
        if self.is_answering() {
            return None;
        }
        let frames = self.put_the_audio_in(audio_in);
        self.put_the_question(frames, frames);
        Some(frames)
    }

    fn put_the_audio_in(&self, audio_in: impl IntoIterator<Item = Frame>) -> usize {
        let shared = self.region.shared();
        let mut frames = 0;
        for (index, frame) in audio_in.into_iter().take(MOST_FRAMES).enumerate() {
            shared.left[index].store(frame.left.to_bits(), Relaxed);
            shared.right[index].store(frame.right.to_bits(), Relaxed);
            frames = index + 1;
        }
        frames
    }

    fn answered_by(&self, frames: usize, deadline: Duration) -> Option<Answer<'_>> {
        let started = Instant::now();
        let shared = self.region.shared();
        while shared.answered.load(Acquire) != self.asked {
            if started.elapsed() >= deadline {
                return None;
            }
            hint::spin_loop();
        }
        Some(Answer { shared, frames })
    }

    fn put_the_question(&mut self, frames: usize, audio_in: usize) {
        let shared = self.region.shared();
        for (index, note) in self.kept[..self.kept_count].iter().enumerate() {
            let (frame, word) = note_words(*note);
            shared.note_frames[index].store(frame, Relaxed);
            shared.note_words[index].store(word, Relaxed);
        }
        shared.notes.store(self.kept_count as u32, Relaxed);
        shared.frames.store(frames as u32, Relaxed);
        shared.audio_in.store(audio_in as u32, Relaxed);
        shared.reset_first.store(u32::from(self.reset_first), Relaxed);
        shared.transport.store(self.now);
        self.now = self.now.after(frames);
        self.kept_count = 0;
        self.reset_first = false;
        self.asked = self.asked.wrapping_add(1);
        shared.asked.store(self.asked, Release);
        self.region.wake();
    }
}
