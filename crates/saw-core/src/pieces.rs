use crate::some_bars::Bars;
use crate::{Hearing, Locks, Proposal, TrackId};

#[derive(Debug, Clone)]
pub(crate) struct Piece {
    pub(crate) step: u64,
    pub(crate) before: Proposal,
    pub(crate) hearing_before: Hearing,
    pub(crate) accepted_before: Vec<Bars>,
    pub(crate) bars: Bars,
    pub(crate) rest: Proposal,
    pub(crate) taken_tracks: Vec<TrackId>,
    pub(crate) next_proposal_id: u32,
}

impl Piece {
    pub(crate) fn undoes_back_to_before<'a>(&self, open: Option<&Proposal>, mut kept: impl Iterator<Item = &'a Proposal>, next_proposal_id: u32, locks: &Locks) -> bool {
        match open {
            Some(open) => same_proposal(open, &self.rest),
            None => next_proposal_id == self.next_proposal_id && kept.all(|kept| self.left(kept, locks)),
        }
    }

    fn left(&self, kept: &Proposal, locks: &Locks) -> bool {
        same_proposal(kept, &self.rest) || self.rest.left_out_rest(locks).is_some_and(|left_out| same_proposal(kept, &left_out))
    }

    pub(crate) fn redone_from<'a>(&self, open: Option<&Proposal>, mut kept: impl Iterator<Item = &'a Proposal>, next_proposal_id: u32) -> Option<RedoneFrom> {
        match open {
            Some(open) => same_proposal(open, &self.before).then_some(RedoneFrom::Open),
            None => (next_proposal_id == self.next_proposal_id && kept.any(|kept| same_proposal(kept, &self.before))).then_some(RedoneFrom::SetAside),
        }
    }

    pub(crate) fn left_to_set_aside(&self, locks: &Locks) -> Option<Proposal> {
        if self.rest.takes_a_row(locks) { Some(self.rest.clone()) } else { self.rest.left_out_rest(locks) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RedoneFrom {
    Open,
    SetAside,
}

fn same_proposal(one: &Proposal, other: &Proposal) -> bool {
    one.id == other.id && one.variations == other.variations
}

#[derive(Debug, Default)]
pub(crate) struct Pieces(Vec<Piece>);

impl Pieces {
    pub(crate) fn with(self, newest: Piece, still_held: impl Fn(u64) -> bool) -> Pieces {
        let step = newest.step;
        let kept = self.0.into_iter().filter(|piece| piece.step != step && still_held(piece.step));
        Pieces(kept.chain([newest]).collect())
    }

    pub(crate) fn of_step(&self, step: Option<u64>) -> Option<&Piece> {
        step.and_then(|step| self.0.iter().find(|piece| piece.step == step))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Picks, Proposer, Variation};

    fn proposal(id: u32, labels: &[&str]) -> Proposal {
        let variations = labels.iter().map(|label| Variation { label: (*label).to_string(), parts: Vec::new() }).collect();
        Proposal { id, variations, picks: Picks::default(), by: Proposer::Assistant }
    }

    fn piece(step: u64) -> Piece {
        Piece {
            step,
            before: proposal(3, &["a", "b"]),
            hearing_before: Hearing::Proposal,
            accepted_before: Vec::new(),
            bars: (0, 3_840),
            rest: proposal(3, &["a"]),
            taken_tracks: Vec::new(),
            next_proposal_id: 4,
        }
    }

    #[test]
    fn a_piece_undoes_back_while_its_rest_is_open_as_it_left_it() {
        let piece = piece(1);
        assert!(piece.undoes_back_to_before(Some(&proposal(3, &["a"])), [].into_iter(), 4, &Locks::none()));
        assert!(!piece.undoes_back_to_before(Some(&proposal(3, &["a", "c"])), [].into_iter(), 4, &Locks::none()));
        assert!(!piece.undoes_back_to_before(Some(&proposal(4, &["a"])), [].into_iter(), 5, &Locks::none()));
    }

    #[test]
    fn a_piece_undoes_back_with_nothing_open_while_no_proposal_opened_since() {
        let piece = piece(1);
        assert!(piece.undoes_back_to_before(None, [].into_iter(), 4, &Locks::none()));
        assert!(!piece.undoes_back_to_before(None, [].into_iter(), 5, &Locks::none()));
    }

    #[test]
    fn a_piece_undoes_back_with_nothing_open_only_over_its_own_rest_set_aside() {
        let piece = piece(1);
        assert!(piece.undoes_back_to_before(None, [&proposal(3, &["a"])].into_iter(), 4, &Locks::none()));
        assert!(!piece.undoes_back_to_before(None, [&proposal(3, &["a", "joined"])].into_iter(), 4, &Locks::none()));
    }

    #[test]
    fn a_piece_redoes_only_from_the_proposal_it_was_taken_from() {
        let piece = piece(1);
        let none = || [].into_iter();
        assert_eq!(piece.redone_from(Some(&proposal(3, &["a", "b"])), none(), 4), Some(RedoneFrom::Open));
        assert_eq!(piece.redone_from(Some(&proposal(3, &["a"])), none(), 4), None);
        assert_eq!(piece.redone_from(None, none(), 4), None);
    }

    #[test]
    fn a_piece_redoes_over_the_proposal_it_was_taken_from_set_aside_while_none_opened_since() {
        let piece = piece(1);
        let before = proposal(3, &["a", "b"]);
        assert_eq!(piece.redone_from(None, [&before].into_iter(), 4), Some(RedoneFrom::SetAside));
        assert_eq!(piece.redone_from(None, [&before].into_iter(), 5), None);
        assert_eq!(piece.redone_from(None, [&proposal(3, &["a", "joined"])].into_iter(), 4), None);
    }

    #[test]
    fn pieces_keep_only_the_steps_still_held() {
        let pieces = Pieces::default().with(piece(1), |_| true).with(piece(2), |_| true).with(piece(3), |step| step != 1);
        assert!(pieces.of_step(Some(1)).is_none());
        assert_eq!(pieces.of_step(Some(2)).map(|piece| piece.step), Some(2));
        assert_eq!(pieces.of_step(Some(3)).map(|piece| piece.step), Some(3));
        assert!(pieces.of_step(None).is_none());
    }
}
