use std::io;
use std::sync::atomic::Ordering::{Acquire, Relaxed, Release};

use super::region::{MOST_FRAMES, MOST_NOTES, Region, Shared};
use crate::plugin::{Frame, NoteAt, NoteEvent};
use crate::wire::note_from_words;

const NO_NOTE: NoteAt = NoteAt { frame: 0, event: NoteEvent::Off { pitch: 0 } };

pub(crate) struct Question<'a> {
    pub reset_first: bool,
    pub notes: &'a [NoteAt],
}

pub(crate) struct Answerer {
    region: Region,
    answered: u32,
    notes: Box<[NoteAt; MOST_NOTES]>,
    out: Box<[Frame; MOST_FRAMES]>,
}

fn notes_asked(shared: &Shared, notes: &mut [NoteAt; MOST_NOTES]) -> usize {
    let mut count = 0;
    for index in 0..(shared.notes.load(Relaxed) as usize).min(MOST_NOTES) {
        if let Some(note) = note_from_words(shared.note_frames[index].load(Relaxed), shared.note_words[index].load(Relaxed)) {
            notes[count] = note;
            count += 1;
        }
    }
    count
}

impl Answerer {
    pub fn new(region: Region) -> Answerer {
        let answered = region.shared().answered.load(Acquire);
        Answerer { region, answered, notes: Box::new([NO_NOTE; MOST_NOTES]), out: Box::new([Frame::SILENCE; MOST_FRAMES]) }
    }

    pub fn answer_the_next(&mut self, render: impl FnOnce(Question<'_>, &mut [Frame])) -> io::Result<()> {
        self.region.sleep_until_woken()?;
        let shared = self.region.shared();
        let asked = shared.asked.load(Acquire);
        if asked == self.answered {
            return Ok(());
        }
        let frames = (shared.frames.load(Relaxed) as usize).min(MOST_FRAMES);
        let reset_first = shared.reset_first.load(Relaxed) != 0;
        let count = notes_asked(shared, &mut self.notes);
        let out = &mut self.out[..frames];
        render(Question { reset_first, notes: &self.notes[..count] }, out);
        for (index, frame) in out.iter().enumerate() {
            shared.left[index].store(frame.left.to_bits(), Relaxed);
            shared.right[index].store(frame.right.to_bits(), Relaxed);
        }
        self.answered = asked;
        shared.answered.store(asked, Release);
        Ok(())
    }
}
