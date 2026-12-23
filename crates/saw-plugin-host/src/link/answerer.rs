use std::io;
use std::sync::atomic::Ordering::{Acquire, Relaxed, Release};

use super::region::{MOST_FRAMES, MOST_NOTES, Region, Shared};
use crate::host_time::Transport;
use crate::plugin::{Frame, MOST_TURNS, NoteAt, NoteEvent, TurnAt, in_frame_order};
use crate::wire::note_from_words;

const NO_NOTE: NoteAt = NoteAt { frame: 0, event: NoteEvent::Off { pitch: 0 } };
const NO_TURN: TurnAt = TurnAt { frame: 0, control: 0, value: 0.0 };

pub(crate) struct Question<'a> {
    pub reset_first: bool,
    pub now: Transport,
    pub turns: &'a [TurnAt],
    pub notes: &'a [NoteAt],
}

pub(crate) struct Answerer {
    region: Region,
    answered: u32,
    notes: Box<[NoteAt; MOST_NOTES]>,
    turns: Box<[TurnAt; MOST_TURNS]>,
    audio: Box<[Frame; MOST_FRAMES]>,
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

fn turns_asked(shared: &Shared, turns: &mut [TurnAt; MOST_TURNS]) -> usize {
    let count = (shared.turns.load(Relaxed) as usize).min(MOST_TURNS);
    for (index, turn) in turns[..count].iter_mut().enumerate() {
        *turn = TurnAt {
            frame: shared.turn_frames[index].load(Relaxed),
            control: shared.turn_controls[index].load(Relaxed),
            value: f32::from_bits(shared.turn_values[index].load(Relaxed)),
        };
    }
    in_frame_order(&mut turns[..count]);
    count
}

fn take_the_audio_in(shared: &Shared, audio: &mut [Frame]) {
    let given = (shared.audio_in.load(Relaxed) as usize).min(audio.len());
    let (heard, past_it) = audio.split_at_mut(given);
    for (index, frame) in heard.iter_mut().enumerate() {
        *frame = Frame { left: f32::from_bits(shared.left[index].load(Relaxed)), right: f32::from_bits(shared.right[index].load(Relaxed)) };
    }
    past_it.fill(Frame::SILENCE);
}

impl Answerer {
    pub fn new(region: Region) -> Answerer {
        let answered = region.shared().answered.load(Acquire);
        Answerer { region, answered, notes: Box::new([NO_NOTE; MOST_NOTES]), turns: Box::new([NO_TURN; MOST_TURNS]), audio: Box::new([Frame::SILENCE; MOST_FRAMES]) }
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
        let turned = turns_asked(shared, &mut self.turns);
        let audio = &mut self.audio[..frames];
        take_the_audio_in(shared, audio);
        render(Question { reset_first, now: shared.transport.load(), turns: &self.turns[..turned], notes: &self.notes[..count] }, audio);
        for (index, frame) in audio.iter().enumerate() {
            shared.left[index].store(frame.left.to_bits(), Relaxed);
            shared.right[index].store(frame.right.to_bits(), Relaxed);
        }
        self.answered = asked;
        shared.answered.store(asked, Release);
        Ok(())
    }
}
