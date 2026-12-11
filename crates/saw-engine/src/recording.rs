use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use rtrb::{Consumer, Producer, RingBuffer};
use saw_core::TrackId;

use crate::PlayNumber;

pub(crate) const RECORDED_QUEUE_CAPACITY: usize = 4_096;
const KEPT_FOR_THE_MARKER: usize = 1;
const PITCHES: usize = 128;
const SHORTEST_NOTE_TICKS: u64 = 1;
const STRETCHES_WAITING_TO_BE_HEARD: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordedNote {
    pub track: TrackId,
    pub pitch: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeldNote {
    pub track: TrackId,
    pub pitch: u8,
    pub velocity: u8,
    pub start_tick: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recorded {
    Note(RecordedNote),
    Held(HeldNote),
    EndOfPass(PlayNumber),
    EndOfTake(PlayNumber),
}

pub struct RecordedNotes {
    recorded: Consumer<Recorded>,
    dropped: Arc<AtomicU64>,
}

impl RecordedNotes {
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

impl Iterator for RecordedNotes {
    type Item = Recorded;

    fn next(&mut self) -> Option<Recorded> {
        self.recorded.pop().ok()
    }
}

pub(crate) struct Recorder {
    recorded: Producer<Recorded>,
    dropped: Arc<AtomicU64>,
}

impl Recorder {
    pub fn send(&mut self, recorded: Recorded) {
        let sent = self.recorded.slots() >= room_needed_for(recorded) && self.recorded.push(recorded).is_ok();
        if !sent {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }

    pub fn send_notes(&mut self, notes: impl IntoIterator<Item = RecordedNote>) {
        for note in notes {
            self.send(Recorded::Note(note));
        }
    }
}

fn room_needed_for(recorded: Recorded) -> usize {
    match recorded {
        Recorded::Note(_) | Recorded::Held(_) => 1 + KEPT_FOR_THE_MARKER,
        Recorded::EndOfPass(_) | Recorded::EndOfTake(_) => 1,
    }
}

pub(crate) fn recorded_queue() -> (Recorder, RecordedNotes) {
    let (sent, received) = RingBuffer::new(RECORDED_QUEUE_CAPACITY);
    let dropped = Arc::new(AtomicU64::new(0));
    (Recorder { recorded: sent, dropped: Arc::clone(&dropped) }, RecordedNotes { recorded: received, dropped })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct HeldStart {
    start_tick: u64,
    velocity: u8,
}

impl HeldStart {
    fn ended_at(self, track: TrackId, pitch: u8, end_tick: u64) -> RecordedNote {
        let duration_ticks = end_tick.saturating_sub(self.start_tick).max(SHORTEST_NOTE_TICKS);
        RecordedNote { track, pitch, velocity: self.velocity, start_tick: self.start_tick, duration_ticks }
    }

    fn held_on(self, track: TrackId, pitch: u8) -> HeldNote {
        HeldNote { track, pitch, velocity: self.velocity, start_tick: self.start_tick }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct KeyDown {
    ended: Option<RecordedNote>,
    held: HeldNote,
}

impl KeyDown {
    pub fn recorded(self) -> impl Iterator<Item = Recorded> {
        self.ended.map(Recorded::Note).into_iter().chain(std::iter::once(Recorded::Held(self.held)))
    }
}

pub(crate) struct HeldStarts {
    track: TrackId,
    held: [Option<HeldStart>; PITCHES],
}

impl HeldStarts {
    pub fn on(track: TrackId) -> Self {
        Self { track, held: [None; PITCHES] }
    }

    pub fn down(&mut self, pitch: u8, velocity: u8, tick: u64) -> Option<KeyDown> {
        let track = self.track;
        let held = self.held.get_mut(usize::from(pitch))?;
        let ended = held.map(|start| start.ended_at(track, pitch, tick));
        let start = HeldStart { start_tick: tick, velocity };
        *held = Some(start);
        Some(KeyDown { ended, held: start.held_on(track, pitch) })
    }

    pub fn up(&mut self, pitch: u8, tick: u64) -> Option<RecordedNote> {
        let held = self.held.get_mut(usize::from(pitch))?.take()?;
        Some(held.ended_at(self.track, pitch, tick))
    }

    pub fn all_ended_at(&mut self, tick: u64) -> impl Iterator<Item = RecordedNote> + '_ {
        let track = self.track;
        (0..=u8::MAX).zip(self.held.iter_mut()).filter_map(move |(pitch, held)| Some(held.take()?.ended_at(track, pitch, tick)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stretch {
    rendered_from: u64,
    frame: u64,
    ends_a_pass_at: Option<u64>,
}

impl Stretch {
    fn frame_heard_at(self, rendered: u64) -> u64 {
        self.frame + rendered.saturating_sub(self.rendered_from)
    }

    fn is_heard_by(self, rendered: u64) -> bool {
        self.rendered_from <= rendered
    }

    fn runs_on_into(self, next: Stretch) -> bool {
        next.ends_a_pass_at.is_none() && self.frame_heard_at(next.rendered_from) == next.frame
    }

    fn merged_into(self, newer: Stretch) -> Stretch {
        Stretch { ends_a_pass_at: newer.ends_a_pass_at.or(self.ends_a_pass_at), ..newer }
    }
}

pub(crate) struct HeardPlayhead {
    heard: Stretch,
    waiting: [Option<Stretch>; STRETCHES_WAITING_TO_BE_HEARD],
}

impl HeardPlayhead {
    pub fn began_at(rendered: u64, frame: u64) -> Self {
        Self { heard: Stretch { rendered_from: rendered, frame, ends_a_pass_at: None }, waiting: [None; STRETCHES_WAITING_TO_BE_HEARD] }
    }

    pub fn wrapped(&mut self, rendered: u64, to_frame: u64, pass_ends_at_tick: u64) {
        self.wait_to_be_heard(Stretch { rendered_from: rendered, frame: to_frame, ends_a_pass_at: Some(pass_ends_at_tick) });
    }

    pub fn jumped(&mut self, rendered: u64, to_frame: u64) {
        let jump = Stretch { rendered_from: rendered, frame: to_frame, ends_a_pass_at: None };
        if !self.newest().runs_on_into(jump) {
            self.wait_to_be_heard(jump);
        }
    }

    fn wait_to_be_heard(&mut self, stretch: Stretch) {
        let room = self.waiting.iter().position(Option::is_none).unwrap_or(STRETCHES_WAITING_TO_BE_HEARD - 1);
        let place = &mut self.waiting[room];
        *place = Some(place.map_or(stretch, |newest| newest.merged_into(stretch)));
    }

    fn newest(&self) -> Stretch {
        self.waiting.iter().rev().find_map(|waiting| *waiting).unwrap_or(self.heard)
    }

    pub fn frame_heard_at(&self, rendered: u64) -> u64 {
        let waiting_heard = self.waiting.iter().flatten().rev().find(|stretch| stretch.is_heard_by(rendered));
        waiting_heard.copied().unwrap_or(self.heard).frame_heard_at(rendered)
    }

    pub fn next_pass_ended_by(&mut self, rendered: u64) -> Option<u64> {
        std::iter::from_fn(|| self.take_up_the_oldest_heard_by(rendered)).find_map(|stretch| stretch.ends_a_pass_at)
    }

    fn take_up_the_oldest_heard_by(&mut self, rendered: u64) -> Option<Stretch> {
        let oldest = self.waiting[0].filter(|stretch| stretch.is_heard_by(rendered))?;
        self.waiting.rotate_left(1);
        self.waiting[STRETCHES_WAITING_TO_BE_HEARD - 1] = None;
        self.heard = oldest;
        Some(oldest)
    }

    pub fn carried(&mut self, rendered: u64, carry: impl Fn(u64) -> u64) {
        let from = rendered.max(self.heard.rendered_from);
        self.heard = Stretch { rendered_from: from, frame: carry(self.frame_heard_at(from)), ends_a_pass_at: None };
        for stretch in self.waiting.iter_mut().flatten() {
            stretch.frame = carry(stretch.frame);
        }
    }
}

pub(crate) struct Recording {
    pub heard: HeardPlayhead,
    pub held: HeldStarts,
    keys_stamped_from: u64,
}

impl Recording {
    pub fn of(track: TrackId, rendered: u64, frame: u64) -> Self {
        Self { heard: HeardPlayhead::began_at(rendered, frame), held: HeldStarts::on(track), keys_stamped_from: 0 }
    }

    pub fn after_a_count_in(track: TrackId, rendered: u64, frame: u64) -> Self {
        Self { keys_stamped_from: rendered, ..Self::of(track, rendered, frame) }
    }

    pub fn stamps_a_key_heard_at(&self, rendered: u64) -> bool {
        rendered >= self.keys_stamped_from
    }

    pub fn is_of(&self, track: TrackId) -> bool {
        self.held.track == track
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRACK: TrackId = TrackId(7);
    const C4: u8 = 60;
    const E4: u8 = 64;
    const LOUD: u8 = 110;
    const SOFT: u8 = 40;
    const BEAT: u64 = 960;

    fn note(pitch: u8, velocity: u8, start_tick: u64, duration_ticks: u64) -> RecordedNote {
        RecordedNote { track: TRACK, pitch, velocity, start_tick, duration_ticks }
    }

    fn held(pitch: u8, velocity: u8, start_tick: u64) -> HeldNote {
        HeldNote { track: TRACK, pitch, velocity, start_tick }
    }

    fn sent(down: Option<KeyDown>) -> Vec<Recorded> {
        down.into_iter().flat_map(KeyDown::recorded).collect()
    }

    #[test]
    fn a_key_down_then_up_is_a_note_from_one_to_the_other_at_the_velocity_it_went_down_with() {
        let mut held = HeldStarts::on(TRACK);
        held.down(C4, SOFT, BEAT);
        assert_eq!(held.up(C4, 3 * BEAT), Some(note(C4, SOFT, BEAT, 2 * BEAT)));
        assert_eq!(held.up(C4, 4 * BEAT), None, "let go once");
    }

    #[test]
    fn a_key_down_sends_that_its_note_is_held_from_there_at_its_velocity() {
        let mut keys = HeldStarts::on(TRACK);
        assert_eq!(sent(keys.down(C4, SOFT, BEAT)), vec![Recorded::Held(held(C4, SOFT, BEAT))]);
    }

    #[test]
    fn a_second_key_down_on_a_held_pitch_ends_the_first_there_before_the_second_is_held() {
        let mut keys = HeldStarts::on(TRACK);
        keys.down(C4, LOUD, 0);
        assert_eq!(sent(keys.down(C4, SOFT, BEAT)), vec![Recorded::Note(note(C4, LOUD, 0, BEAT)), Recorded::Held(held(C4, SOFT, BEAT))]);
        assert_eq!(keys.up(C4, 2 * BEAT), Some(note(C4, SOFT, BEAT, BEAT)));
    }

    #[test]
    fn a_key_up_on_a_pitch_not_held_or_past_the_last_pitch_is_nothing() {
        let mut held = HeldStarts::on(TRACK);
        held.down(C4, LOUD, 0);
        assert_eq!(held.up(E4, BEAT), None);
        assert_eq!(held.down(u8::MAX, LOUD, 0), None);
        assert_eq!(held.up(u8::MAX, BEAT), None);
    }

    #[test]
    fn ending_every_held_note_ends_each_there_from_the_lowest_and_leaves_none_held() {
        let mut held = HeldStarts::on(TRACK);
        held.down(E4, LOUD, BEAT);
        held.down(C4, SOFT, 0);

        let ended: Vec<RecordedNote> = held.all_ended_at(2 * BEAT).collect();

        assert_eq!(ended, vec![note(C4, SOFT, 0, 2 * BEAT), note(E4, LOUD, BEAT, BEAT)]);
        assert_eq!(held.all_ended_at(3 * BEAT).count(), 0);
    }

    #[test]
    fn a_note_is_at_least_one_tick_long() {
        let mut held = HeldStarts::on(TRACK);
        held.down(C4, LOUD, BEAT);
        assert_eq!(held.up(C4, BEAT), Some(note(C4, LOUD, BEAT, 1)));
        held.down(C4, LOUD, BEAT);
        assert_eq!(held.up(C4, BEAT - 10), Some(note(C4, LOUD, BEAT, 1)));
    }

    const BEGAN_AT: u64 = 1_000;
    const FROM_FRAME: u64 = 5_000;
    const CYCLE_START: u64 = 0;
    const CYCLE_END: u64 = 9_000;
    const CYCLE_END_TICK: u64 = 360;
    const WRAP_RENDERED_AT: u64 = BEGAN_AT + CYCLE_END - FROM_FRAME;

    const NO_PASS_ENDED: Vec<u64> = Vec::new();

    fn passes_ended(heard: &mut HeardPlayhead, rendered: u64) -> Vec<u64> {
        std::iter::from_fn(|| heard.next_pass_ended_by(rendered)).collect()
    }

    fn wrapping() -> HeardPlayhead {
        let mut heard = HeardPlayhead::began_at(BEGAN_AT, FROM_FRAME);
        heard.wrapped(WRAP_RENDERED_AT, CYCLE_START, CYCLE_END_TICK);
        heard
    }

    #[test]
    fn the_frame_heard_runs_on_from_where_recording_began_and_is_where_it_began_before_that_is_heard() {
        let heard = HeardPlayhead::began_at(BEGAN_AT, FROM_FRAME);
        assert_eq!(heard.frame_heard_at(BEGAN_AT + 10), FROM_FRAME + 10);
        assert_eq!(heard.frame_heard_at(BEGAN_AT - 10), FROM_FRAME);
    }

    #[test]
    fn before_a_wrap_rendered_is_heard_the_frame_heard_is_in_the_pass_before_it() {
        let heard = wrapping();
        assert_eq!(heard.frame_heard_at(WRAP_RENDERED_AT - 1), CYCLE_END - 1);
        assert_eq!(heard.frame_heard_at(WRAP_RENDERED_AT), CYCLE_START);
        assert_eq!(heard.frame_heard_at(WRAP_RENDERED_AT + 25), CYCLE_START + 25);
    }

    #[test]
    fn a_wrap_ends_its_pass_once_and_only_when_it_is_heard() {
        let mut heard = wrapping();
        assert_eq!(passes_ended(&mut heard, WRAP_RENDERED_AT - 1), NO_PASS_ENDED);
        assert_eq!(passes_ended(&mut heard, WRAP_RENDERED_AT), vec![CYCLE_END_TICK]);
        assert_eq!(passes_ended(&mut heard, WRAP_RENDERED_AT + 1), NO_PASS_ENDED);
        assert_eq!(heard.frame_heard_at(WRAP_RENDERED_AT + 1), CYCLE_START + 1);
    }

    #[test]
    fn a_jump_is_a_new_stretch_that_ends_no_pass_and_one_that_runs_on_is_no_jump() {
        let mut heard = HeardPlayhead::began_at(BEGAN_AT, FROM_FRAME);
        heard.jumped(BEGAN_AT + 10, FROM_FRAME + 10);
        assert_eq!(heard.newest(), heard.heard, "ran on");

        heard.jumped(BEGAN_AT + 20, CYCLE_START);
        assert_eq!(heard.frame_heard_at(BEGAN_AT + 19), FROM_FRAME + 19);
        assert_eq!(passes_ended(&mut heard, BEGAN_AT + 20), NO_PASS_ENDED);
        assert_eq!(heard.frame_heard_at(BEGAN_AT + 21), CYCLE_START + 1);
    }

    #[test]
    fn carrying_to_a_new_tempo_carries_the_frame_heard_now_and_every_stretch_waiting() {
        let mut heard = wrapping();
        let twice_as_slow = |frame: u64| frame * 2;
        let now = WRAP_RENDERED_AT - 100;

        heard.carried(now, twice_as_slow);

        assert_eq!(heard.frame_heard_at(now), 2 * (CYCLE_END - 100));
        assert_eq!(passes_ended(&mut heard, WRAP_RENDERED_AT), vec![CYCLE_END_TICK]);
        assert_eq!(heard.frame_heard_at(WRAP_RENDERED_AT), 2 * CYCLE_START);
    }

    #[test]
    fn carrying_before_where_recording_began_is_heard_keeps_it_where_it_began() {
        let mut heard = HeardPlayhead::began_at(BEGAN_AT, FROM_FRAME);
        let twice_as_slow = |frame: u64| frame * 2;

        heard.carried(BEGAN_AT - 100, twice_as_slow);

        assert_eq!(heard.frame_heard_at(BEGAN_AT - 50), 2 * FROM_FRAME);
        assert_eq!(heard.frame_heard_at(BEGAN_AT + 10), 2 * FROM_FRAME + 10);
    }

    #[test]
    fn with_every_place_waiting_taken_a_new_stretch_takes_the_newest_place_and_keeps_its_pass_end() {
        let mut heard = HeardPlayhead::began_at(0, 0);
        for n in 1..=STRETCHES_WAITING_TO_BE_HEARD as u64 {
            heard.wrapped(n * 10, 0, n);
        }
        heard.jumped(1_000, 500);

        let every_pass: Vec<u64> = (1..=STRETCHES_WAITING_TO_BE_HEARD as u64).collect();
        assert_eq!(passes_ended(&mut heard, u64::MAX), every_pass);
        assert_eq!(heard.frame_heard_at(1_010), 510);
    }

    #[test]
    fn a_take_after_a_count_in_stamps_only_keys_heard_once_it_began_and_one_begun_at_once_stamps_every_key() {
        let counted_in = Recording::after_a_count_in(TRACK, BEGAN_AT, FROM_FRAME);
        assert!(!counted_in.stamps_a_key_heard_at(BEGAN_AT - 1));
        assert!(counted_in.stamps_a_key_heard_at(BEGAN_AT));

        assert!(Recording::of(TRACK, BEGAN_AT, FROM_FRAME).stamps_a_key_heard_at(0));
    }

    fn filled_with_notes(recorder: &mut Recorder, notes: usize) {
        recorder.send_notes(std::iter::repeat_n(note(C4, LOUD, 0, BEAT), notes));
    }

    #[test]
    fn a_full_ring_drops_and_counts_notes_but_keeps_its_last_place_for_a_marker() {
        let (mut recorder, mut recorded) = recorded_queue();
        filled_with_notes(&mut recorder, RECORDED_QUEUE_CAPACITY);
        assert_eq!(recorded.dropped(), 1);

        recorder.send(Recorded::EndOfPass(PlayNumber::default()));
        recorder.send(Recorded::EndOfPass(PlayNumber::default()));

        assert_eq!(recorded.dropped(), 2);
        assert_eq!(recorded.by_ref().count(), RECORDED_QUEUE_CAPACITY);
    }

    #[test]
    fn what_is_sent_comes_back_in_order() {
        let (mut recorder, recorded) = recorded_queue();
        let sent = [Recorded::Note(note(C4, LOUD, 0, BEAT)), Recorded::EndOfPass(PlayNumber::default()), Recorded::Note(note(E4, SOFT, BEAT, 1))];
        for recorded in sent {
            recorder.send(recorded);
        }
        assert_eq!(recorded.collect::<Vec<_>>(), sent);
    }
}
