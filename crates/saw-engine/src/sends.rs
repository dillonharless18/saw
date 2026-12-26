use crate::LEVEL_SLOTS;
use crate::buses::BUS_SLOTS;
use crate::effect_chain::MOST_FRAMES_A_RUN;
use crate::frame_curve::FrameCurve;
use crate::gains::{arrived, level_glide};
use crate::route::SentAs;
use crate::stereo::Stereo;

pub(crate) const MOST_SENDS: usize = 256;
const TRACK_SENDERS: usize = LEVEL_SLOTS;
const _: () = assert!(MOST_SENDS <= u16::MAX as usize);
const SENDERS: usize = TRACK_SENDERS + BUS_SLOTS;
const NOTHING: f32 = 0.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sender {
    Track(u32),
    Bus(u32),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SendMix {
    pub from: Sender,
    pub to: u32,
    pub amount: f32,
    pub curve: FrameCurve,
}

impl SendMix {
    pub fn silenced(self) -> SendMix {
        SendMix { amount: NOTHING, curve: FrameCurve::NONE, ..self }
    }

    fn amount_at(&self, frame: u64) -> f32 {
        self.curve.value_at(frame).map_or(self.amount, fraction_sent)
    }
}

pub(crate) fn sends_of(project: &saw_core::Project, frame_at: impl Fn(u64) -> u64 + Copy) -> Vec<SendMix> {
    let of = |from: Sender, strip: &saw_core::Strip| -> Vec<SendMix> {
        strip.sends.iter().map(|send| SendMix { from, to: send.bus.0, amount: amount_of(send.amount), curve: FrameCurve::of(&send.curve, frame_at) }).collect()
    };
    let from_tracks = project.tracks().iter().flat_map(|track| of(Sender::Track(track.id.0), &track.strip));
    let from_buses = project.buses().iter().flat_map(|bus| of(Sender::Bus(bus.id.0), &bus.strip));
    from_tracks.chain(from_buses).collect()
}

fn amount_of(amount: saw_core::SendAmount) -> f32 {
    fraction_sent(f32::from(amount.percent()))
}

fn fraction_sent(percent: f32) -> f32 {
    percent / f32::from(saw_core::LOUDEST_SEND)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FromSlot {
    Track(usize),
    Bus(usize),
}

impl FromSlot {
    fn sender(self) -> Option<usize> {
        match self {
            FromSlot::Track(slot) => Some(slot).filter(|slot| *slot < TRACK_SENDERS),
            FromSlot::Bus(slot) => Some(TRACK_SENDERS + slot).filter(|sender| *sender < SENDERS),
        }
    }
}

struct BySender {
    held: [u16; MOST_SENDS],
    first: [u16; SENDERS + 1],
}

impl BySender {
    const NONE: BySender = BySender { held: [0; MOST_SENDS], first: [0; SENDERS + 1] };

    fn of(sends: &[HeldSend]) -> BySender {
        let sender_of = |held: &HeldSend| held.placed.and_then(|(from, _)| from.sender());
        let mut by = BySender::NONE;
        for sender in sends.iter().filter_map(sender_of) {
            by.first[sender + 1] += 1;
        }
        for sender in 0..SENDERS {
            by.first[sender + 1] += by.first[sender];
        }
        let mut next = by.first;
        for (place, sender) in sends.iter().enumerate().filter_map(|(place, held)| Some((place, sender_of(held)?))) {
            by.held[usize::from(next[sender])] = place as u16;
            next[sender] += 1;
        }
        by
    }

    fn of_the(&self, sender: FromSlot) -> &[u16] {
        sender.sender().map_or(&[], |sender| &self.held[usize::from(self.first[sender])..usize::from(self.first[sender + 1])])
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct HeldSend {
    from: Sender,
    to: u32,
    start: f32,
    target: f32,
    placed: Option<(FromSlot, usize)>,
    following: Option<usize>,
}

impl HeldSend {
    const NONE: HeldSend = HeldSend { from: Sender::Track(0), to: 0, start: NOTHING, target: NOTHING, placed: None, following: None };

    fn is(&self, send: &SendMix) -> bool {
        self.from == send.from && self.to == send.to
    }

    fn amount_at(&self, kept: f32) -> f32 {
        self.target + (self.start - self.target) * kept
    }

    fn is_done(&self) -> bool {
        self.following.is_none() && self.start == NOTHING && self.target == NOTHING
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct LeftBehind {
    slot: usize,
    at_load: u32,
    to: usize,
    amount: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LetGo {
    Nothing,
    AtLeastOne,
}

pub(crate) struct HeldSends {
    held: [HeldSend; MOST_SENDS],
    len: usize,
    left_behind: [LeftBehind; MOST_SENDS],
    left_behind_len: usize,
    left_behind_next: usize,
    kept: [f32; MOST_FRAMES_A_RUN],
    by_sender: BySender,
}

impl HeldSends {
    pub fn new(sample_rate: u32) -> HeldSends {
        let kept_each_frame = 1.0 - level_glide(sample_rate);
        let mut kept = [NOTHING; MOST_FRAMES_A_RUN];
        let mut so_far = 1.0;
        for at in kept.iter_mut() {
            so_far *= kept_each_frame;
            *at = so_far;
        }
        let nothing_left = LeftBehind { slot: 0, at_load: 0, to: 0, amount: NOTHING };
        HeldSends { held: [HeldSend::NONE; MOST_SENDS], len: 0, left_behind: [nothing_left; MOST_SENDS], left_behind_len: 0, left_behind_next: 0, kept, by_sender: BySender::NONE }
    }

    fn each(&self) -> &[HeldSend] {
        &self.held[..self.len]
    }

    pub fn aimed_at(&mut self, sends: &[SendMix]) {
        self.changing_which_are_held_or_where(|held, len| {
            for held in held[..*len].iter_mut() {
                let place = sends.iter().position(|send| held.is(send));
                held.target = place.map_or(NOTHING, |place| sends[place].amount);
                held.following = place.filter(|place| !sends[*place].curve.is_none());
            }
            for (place, send) in sends.iter().enumerate() {
                if *len < MOST_SENDS && !held[..*len].iter().any(|held| held.is(send)) {
                    let following = (!send.curve.is_none()).then_some(place);
                    held[*len] = HeldSend { from: send.from, to: send.to, start: NOTHING, target: send.amount, placed: None, following };
                    *len += 1;
                }
            }
        });
    }

    fn changing_which_are_held_or_where<T>(&mut self, change: impl FnOnce(&mut [HeldSend; MOST_SENDS], &mut usize) -> T) -> T {
        let changed = change(&mut self.held, &mut self.len);
        self.by_sender = BySender::of(&self.held[..self.len]);
        changed
    }

    pub fn following_their_curves(&mut self, sends: &[SendMix], frame: u64) {
        for held in self.held[..self.len].iter_mut() {
            if let Some(send) = held.following.and_then(|place| sends.get(place)) {
                held.target = send.amount_at(frame);
            }
        }
    }

    pub fn left_behind_by_the_tracks_gone(&mut self, slot_before: impl Fn(u32) -> Option<usize>, slot_now: impl Fn(u32) -> Option<usize>, bus_slot: impl Fn(u32) -> Option<usize>, at_load: u32) {
        let gone = self.held[..self.len].iter().filter_map(|held| match held.from {
            Sender::Track(track) if slot_now(track).is_none() => {
                let (slot, to) = slot_before(track).zip(bus_slot(held.to))?;
                Some(LeftBehind { slot, at_load, to, amount: held.start })
            }
            Sender::Track(_) | Sender::Bus(_) => None,
        });
        for left in gone {
            self.left_behind[self.left_behind_next] = left;
            self.left_behind_next = (self.left_behind_next + 1) % MOST_SENDS;
            self.left_behind_len = (self.left_behind_len + 1).min(MOST_SENDS);
        }
    }

    pub fn forget_what_deleted_tracks_sent(&mut self) {
        self.left_behind_len = 0;
        self.left_behind_next = 0;
    }

    pub fn placed_by(&mut self, track_slot: impl Fn(u32) -> Option<usize>, bus_slot: impl Fn(u32) -> Option<usize>) {
        self.changing_which_are_held_or_where(|held, len| {
            for held in held[..*len].iter_mut() {
                let from = match held.from {
                    Sender::Track(track) => track_slot(track).map(FromSlot::Track),
                    Sender::Bus(bus) => bus_slot(bus).map(FromSlot::Bus),
                };
                held.placed = from.zip(bus_slot(held.to));
            }
        });
    }

    pub fn settle(&mut self) -> LetGo {
        self.held[..self.len].iter_mut().for_each(|held| held.start = held.target);
        self.let_go_of_the_done()
    }

    pub fn ran(&mut self, frames: usize) -> LetGo {
        let kept = self.kept[frames.clamp(1, MOST_FRAMES_A_RUN) - 1];
        for held in self.held[..self.len].iter_mut() {
            let reached = held.amount_at(kept);
            held.start = if arrived(reached, held.target) { held.target } else { reached };
        }
        self.let_go_of_the_done()
    }

    fn let_go_of_the_done(&mut self) -> LetGo {
        self.changing_which_are_held_or_where(|held, len| {
            let mut still_held = 0;
            for place in 0..*len {
                if !held[place].is_done() {
                    held[still_held] = held[place];
                    still_held += 1;
                }
            }
            let let_go = if still_held < *len { LetGo::AtLeastOne } else { LetGo::Nothing };
            *len = still_held;
            let_go
        })
    }

    pub fn each_send(&self) -> impl Iterator<Item = (Sender, u32)> + Clone + '_ {
        self.each().iter().map(|held| (held.from, held.to))
    }

    fn placed_at(&self, at: usize) -> impl Iterator<Item = (FromSlot, usize, f32)> + '_ {
        let kept = self.kept[at];
        self.each().iter().filter_map(move |held| held.placed.map(|(from, to)| (from, to, held.amount_at(kept))))
    }

    pub fn sent_by_each_track(&self, at: usize) -> impl Iterator<Item = (usize, usize, f32)> + '_ {
        self.placed_at(at).filter_map(|(from, to, amount)| match from {
            FromSlot::Track(slot) => Some((slot, to, amount)),
            FromSlot::Bus(_) => None,
        })
    }

    pub fn sent_by(&self, sender: FromSlot, at: usize) -> impl Iterator<Item = (usize, f32)> + '_ {
        let kept = self.kept[at];
        let its_own = self.by_sender.of_the(sender).iter().map(|place| &self.held[usize::from(*place)]);
        its_own.filter_map(move |held| held.placed.map(|(_, to)| (to, held.amount_at(kept))))
    }

    pub fn sent_as(&self, sent_as: SentAs, at: usize) -> impl Iterator<Item = (usize, f32)> + '_ {
        let (live, deleted) = match sent_as {
            SentAs::Nowhere => (None, None),
            SentAs::Track(slot) => (Some(FromSlot::Track(slot)), None),
            SentAs::Deleted { slot, at_load } => (None, Some((slot, at_load))),
        };
        let from_a_track = self.placed_at(at).filter(move |(from, _, _)| Some(*from) == live).map(|(_, to, amount)| (to, amount));
        let looked_through = if deleted.is_some() { self.left_behind_len } else { 0 };
        let left_behind = self.left_behind[..looked_through].iter().filter(move |left| Some((left.slot, left.at_load)) == deleted).map(|left| (left.to, left.amount));
        from_a_track.chain(left_behind)
    }

    pub fn between_buses(&self) -> impl Iterator<Item = (usize, usize)> + Clone + '_ {
        self.each().iter().filter_map(|held| match held.placed {
            Some((FromSlot::Bus(from), to)) => Some((from, to)),
            Some((FromSlot::Track(_), _)) | None => None,
        })
    }

    pub fn reach_or_leave(&self, bus_slot: usize) -> bool {
        self.each().iter().any(|held| match held.placed {
            Some((from, to)) => to == bus_slot || from == FromSlot::Bus(bus_slot),
            None => false,
        })
    }
}

pub(crate) fn sent_into(inputs: &mut [Stereo; BUS_SLOTS], heard: Stereo, sends: impl Iterator<Item = (usize, f32)>) {
    for (to, amount) in sends {
        inputs[to] = inputs[to] + heard * amount;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RATE: u32 = 48_000;
    const HALF: f32 = 0.5;
    const A_RUN: usize = 512;

    fn to(bus: u32, amount: f32) -> SendMix {
        SendMix { from: Sender::Track(7), to: bus, amount, curve: FrameCurve::NONE }
    }

    fn placed(sends: &mut HeldSends) {
        sends.placed_by(|track| (track == 7).then_some(2), |bus| Some(bus as usize));
    }

    fn amounts_at(sends: &HeldSends, at: usize) -> Vec<(usize, usize, f32)> {
        sends.sent_by_each_track(at).collect()
    }

    #[test]
    fn a_new_send_glides_up_from_nothing_frame_by_frame_and_one_settled_is_at_its_amount_at_once() {
        let mut sends = HeldSends::new(SAMPLE_RATE);
        sends.aimed_at(&[to(4, HALF)]);
        placed(&mut sends);
        let (first, last) = (amounts_at(&sends, 0)[0].2, amounts_at(&sends, A_RUN - 1)[0].2);
        assert!(0.0 < first && first < last && last < HALF, "{first} then {last}");

        sends.settle();
        assert_eq!(amounts_at(&sends, 0), vec![(2, 4, HALF)]);
    }

    fn following(bus: u32, points: &[(u64, f32)]) -> SendMix {
        let points = points.iter().map(|&(tick, value)| saw_core::AutomationPoint::straight(tick, value)).collect();
        let lane = saw_core::Automated::Send { from: saw_core::StripKey::Track(saw_core::TrackId(7)), to: saw_core::BusId(bus) };
        let curve = saw_core::Curve::checked(points, lane).unwrap();
        SendMix { curve: FrameCurve::of(&curve, |tick| tick), ..to(bus, HALF) }
    }

    #[test]
    fn a_send_following_its_curve_is_aimed_at_the_curves_value_and_held_while_the_curve_is_at_nothing() {
        let mut sends = HeldSends::new(SAMPLE_RATE);
        let sequence = [following(4, &[(0, 0.0), (1_000, 0.0), (1_001, 100.0)])];
        sends.aimed_at(&sequence);
        sends.following_their_curves(&sequence, 0);
        sends.settle();
        placed(&mut sends);
        assert_eq!(amounts_at(&sends, 0), vec![(2, 4, 0.0)], "held at nothing, not let go");

        sends.following_their_curves(&sequence, 2_000);
        for _ in 0..40 {
            sends.ran(A_RUN);
        }
        assert_eq!(amounts_at(&sends, 0), vec![(2, 4, 1.0)]);
    }

    #[test]
    fn a_send_following_a_curve_and_gone_from_the_sequence_is_let_go_once_it_glides_down() {
        let mut sends = HeldSends::new(SAMPLE_RATE);
        sends.aimed_at(&[following(4, &[(0, 0.0)])]);
        sends.settle();
        sends.aimed_at(&[]);
        sends.settle();
        placed(&mut sends);
        assert!(amounts_at(&sends, 0).is_empty());
    }

    #[test]
    fn a_run_carries_the_glide_on_from_where_it_reached_until_it_arrives() {
        let mut sends = HeldSends::new(SAMPLE_RATE);
        sends.aimed_at(&[to(4, HALF)]);
        placed(&mut sends);
        let reached = amounts_at(&sends, A_RUN - 1)[0].2;
        sends.ran(A_RUN);
        let next = amounts_at(&sends, 0)[0].2;
        assert!(reached < next && next < HALF);
        for _ in 0..40 {
            sends.ran(A_RUN);
        }
        assert_eq!(amounts_at(&sends, 0), vec![(2, 4, HALF)]);
    }

    #[test]
    fn a_send_gone_from_the_sequence_glides_down_and_is_then_let_go() {
        let mut sends = HeldSends::new(SAMPLE_RATE);
        sends.aimed_at(&[to(4, HALF)]);
        sends.settle();
        sends.aimed_at(&[]);
        placed(&mut sends);
        assert!(sends.reach_or_leave(4));
        assert!(amounts_at(&sends, 0)[0].2 > 0.0);
        for _ in 0..40 {
            sends.ran(A_RUN);
        }
        assert!(amounts_at(&sends, 0).is_empty());
        assert!(!sends.reach_or_leave(4));
    }

    #[test]
    fn a_send_gone_from_the_sequence_is_still_counted_among_the_sends_until_the_run_that_says_it_was_let_go() {
        let mut sends = HeldSends::new(SAMPLE_RATE);
        sends.aimed_at(&[to(4, HALF), to(5, HALF)]);
        sends.settle();
        sends.aimed_at(&[to(5, HALF)]);
        let mut runs_said = Vec::new();
        while sends.each_send().any(|(_, to)| to == 4) {
            runs_said.push(sends.ran(A_RUN));
        }
        let (last, before) = runs_said.split_last().unwrap();
        assert!(!before.is_empty() && before.iter().all(|said| *said == LetGo::Nothing));
        assert_eq!(*last, LetGo::AtLeastOne);
        assert_eq!(sends.each_send().collect::<Vec<_>>(), vec![(Sender::Track(7), 5)]);
        assert_eq!(sends.ran(A_RUN), LetGo::Nothing);
    }

    #[test]
    fn a_send_whose_strip_or_bus_has_no_slot_is_held_but_not_heard() {
        let mut sends = HeldSends::new(SAMPLE_RATE);
        sends.aimed_at(&[to(4, HALF), SendMix { from: Sender::Track(8), ..to(5, HALF) }]);
        sends.settle();
        sends.placed_by(|track| (track == 7).then_some(2), |bus| (bus == 5).then_some(0));
        assert!(amounts_at(&sends, 0).is_empty());
    }

    #[test]
    fn sends_between_buses_name_their_slots_and_a_bus_reads_only_its_own() {
        let mut sends = HeldSends::new(SAMPLE_RATE);
        let from_bus = |from: u32, to: u32| SendMix { from: Sender::Bus(from), to, amount: HALF, curve: FrameCurve::NONE };
        sends.aimed_at(&[from_bus(1, 3), from_bus(3, 6), to(6, HALF)]);
        sends.settle();
        placed(&mut sends);
        assert_eq!(sends.between_buses().collect::<Vec<_>>(), vec![(1, 3), (3, 6)]);
        assert_eq!(sends.sent_by(FromSlot::Bus(3), 0).collect::<Vec<_>>(), vec![(6, HALF)]);
        assert!(sends.reach_or_leave(1) && sends.reach_or_leave(6) && !sends.reach_or_leave(2));
    }

    #[test]
    fn each_strip_reads_its_own_sends_as_they_are_held_let_go_and_placed_again() {
        let mut sends = HeldSends::new(SAMPLE_RATE);
        let from_bus = |from: u32, to: u32| SendMix { from: Sender::Bus(from), to, amount: HALF, curve: FrameCurve::NONE };
        let sending = [from_bus(1, 3), to(6, HALF), from_bus(3, 6), from_bus(1, 6), SendMix { from: Sender::Track(8), ..to(3, 1.0) }];
        sends.aimed_at(&sending);
        sends.settle();
        sends.placed_by(|track| Some(track as usize - 5), |bus| Some(bus as usize));
        let read = |sends: &HeldSends, from: FromSlot| sends.sent_by(from, 0).collect::<Vec<_>>();
        assert_eq!(read(&sends, FromSlot::Bus(1)), vec![(3, HALF), (6, HALF)]);
        assert_eq!((read(&sends, FromSlot::Bus(3)), read(&sends, FromSlot::Track(2)), read(&sends, FromSlot::Track(3))), (vec![(6, HALF)], vec![(6, HALF)], vec![(3, 1.0)]));
        assert!(read(&sends, FromSlot::Bus(6)).is_empty() && read(&sends, FromSlot::Bus(BUS_SLOTS)).is_empty() && read(&sends, FromSlot::Track(TRACK_SENDERS)).is_empty());

        sends.aimed_at(&[from_bus(3, 6), from_bus(1, 6)]);
        sends.settle();
        assert_eq!((read(&sends, FromSlot::Bus(1)), read(&sends, FromSlot::Track(2))), (vec![(6, HALF)], vec![]));

        sends.placed_by(|_| None, |bus| (bus != 3).then_some(bus as usize + 10));
        assert_eq!((read(&sends, FromSlot::Bus(11)), read(&sends, FromSlot::Bus(3)), read(&sends, FromSlot::Bus(13))), (vec![(16, HALF)], vec![], vec![]));
    }

    #[test]
    fn no_more_sends_are_held_than_there_is_room_for() {
        let mut sends = HeldSends::new(SAMPLE_RATE);
        sends.aimed_at(&(0..MOST_SENDS as u32 + 3).map(|bus| to(bus, HALF)).collect::<Vec<_>>());
        sends.settle();
        sends.placed_by(|_| Some(0), |_| Some(0));
        assert_eq!(sends.sent_by_each_track(0).count(), MOST_SENDS);
    }

    #[test]
    fn a_track_gone_from_the_sequence_leaves_behind_its_sends_as_they_had_reached_at_its_slot_before_the_load_through_later_loads() {
        let mut sends = HeldSends::new(SAMPLE_RATE);
        sends.aimed_at(&[to(4, HALF), to(5, 1.0), SendMix { from: Sender::Track(8), ..to(4, HALF) }]);
        sends.settle();
        let before = |track: u32| Some(track as usize - 5);
        let bus_slot = |bus: u32| Some(bus as usize);
        sends.left_behind_by_the_tracks_gone(before, |track| (track == 8).then_some(0), bus_slot, 0);
        sends.aimed_at(&[]);

        let deleted = |slot| SentAs::Deleted { slot, at_load: 0 };
        assert_eq!(sends.sent_as(deleted(2), 0).collect::<Vec<_>>(), vec![(4, HALF), (5, 1.0)]);
        assert_eq!(sends.sent_as(deleted(2), A_RUN - 1).collect::<Vec<_>>(), vec![(4, HALF), (5, 1.0)], "held, not glided");
        assert!(sends.sent_as(deleted(3), 0).next().is_none());
        assert!(sends.sent_as(SentAs::Deleted { slot: 2, at_load: 1 }, 0).next().is_none(), "deleted at another load");
        assert!(sends.sent_as(SentAs::Nowhere, 0).next().is_none());

        sends.left_behind_by_the_tracks_gone(|track| (track == 7).then_some(1), |_| None, bus_slot, 1);
        assert_eq!(sends.sent_as(deleted(2), 0).collect::<Vec<_>>(), vec![(4, HALF), (5, 1.0)], "kept through the next load");
        assert_eq!(sends.sent_as(SentAs::Deleted { slot: 1, at_load: 1 }, 0).collect::<Vec<_>>(), vec![(4, HALF), (5, 1.0)], "at the slot the sequence before the load gave it");
    }

    #[test]
    fn what_deleted_tracks_sent_is_kept_until_there_is_no_room_and_then_the_oldest_goes_first() {
        let mut sends = HeldSends::new(SAMPLE_RATE);
        sends.aimed_at(&[to(4, HALF)]);
        sends.settle();
        let deleted_at = |load: u32| SentAs::Deleted { slot: 2, at_load: load };
        let loads = MOST_SENDS as u32 + 1;
        for load in 0..loads {
            sends.left_behind_by_the_tracks_gone(|_| Some(2), |_| None, |bus| Some(bus as usize), load);
        }
        assert!(sends.sent_as(deleted_at(0), 0).next().is_none(), "the oldest made room");
        assert_eq!(sends.sent_as(deleted_at(1), 0).collect::<Vec<_>>(), vec![(4, HALF)]);
        assert_eq!(sends.sent_as(deleted_at(loads - 1), 0).collect::<Vec<_>>(), vec![(4, HALF)]);

        sends.forget_what_deleted_tracks_sent();
        assert!(sends.sent_as(deleted_at(loads - 1), 0).next().is_none());
        sends.left_behind_by_the_tracks_gone(|_| Some(2), |_| None, |bus| Some(bus as usize), loads);
        assert_eq!(sends.sent_as(deleted_at(loads), 0).collect::<Vec<_>>(), vec![(4, HALF)]);
    }

    #[test]
    fn a_sound_sent_as_a_track_sends_reads_that_tracks_sends_now() {
        let mut sends = HeldSends::new(SAMPLE_RATE);
        sends.aimed_at(&[to(4, HALF), SendMix { from: Sender::Track(8), ..to(5, HALF) }]);
        sends.settle();
        sends.placed_by(|track| Some(track as usize - 5), |bus| Some(bus as usize));
        assert_eq!(sends.sent_as(SentAs::Track(2), 0).collect::<Vec<_>>(), vec![(4, HALF)]);
    }

    #[test]
    fn a_send_adds_its_amount_of_what_is_heard_into_its_bus() {
        let mut inputs = [Stereo::SILENCE; BUS_SLOTS];
        let heard = Stereo { left: 0.5, right: -0.25 };
        sent_into(&mut inputs, heard, [(1, HALF), (3, 1.0)].into_iter());
        sent_into(&mut inputs, heard, [(1, HALF)].into_iter());
        assert_eq!((inputs[0], inputs[1], inputs[3]), (Stereo::SILENCE, heard, heard));
    }
}
