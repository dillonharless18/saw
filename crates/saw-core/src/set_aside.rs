use std::cell::RefCell;
use std::sync::Arc;
use std::time::SystemTime;

use crate::{BringBackError, Proposal};

pub const MAX_SET_ASIDE: usize = 10;

pub const MAX_SET_ASIDE_NOTES: usize = 20_000;

pub fn open_proposal_set_aside_in_words(set_aside: Option<u32>) -> String {
    set_aside
        .map(|id| format!(" The proposal that was open (number {id}) was set aside; the user can bring it back."))
        .unwrap_or_default()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhySetAside {
    Rejected,
    HandEdit,
    Undo,
    Redo,
    Replaced,
    TrackChange,
    ClipChange,
    CutOff,
    Saved,
    LeftOut,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SetAside {
    pub proposal: Proposal,
    pub why: WhySetAside,
    pub set_aside_at: SystemTime,
    pub too_big_to_save: bool,
}

impl SetAside {
    pub(crate) fn new(proposal: Proposal, why: WhySetAside, set_aside_at: SystemTime) -> Self {
        let too_big_to_save = proposal.notes_held() > MAX_SET_ASIDE_NOTES;
        Self {
            proposal,
            why,
            set_aside_at,
            too_big_to_save,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeptNow<'a> {
    pub kept: &'a SetAside,
    pub(crate) as_it_would_come_back: Result<Arc<Proposal>, BringBackError>,
}

impl KeptNow<'_> {
    pub fn card(&self) -> &Proposal {
        self.as_it_would_come_back.as_deref().unwrap_or(&self.kept.proposal)
    }

    pub fn refusal(&self) -> Option<&BringBackError> {
        self.as_it_would_come_back.as_ref().err()
    }

    pub fn can_bring_back(&self) -> Result<(), BringBackError> {
        self.refusal().cloned().map_or(Ok(()), Err)
    }
}

#[derive(Debug)]
pub(crate) struct KeptAnswers<At, Answer> {
    answered: RefCell<Option<(At, Vec<Answer>)>>,
}

impl<At, Answer> Default for KeptAnswers<At, Answer> {
    fn default() -> Self {
        Self { answered: RefCell::new(None) }
    }
}

impl<At: PartialEq, Answer: Clone> KeptAnswers<At, Answer> {
    pub(crate) fn asked_at(&self, at: At, work_out: impl FnOnce() -> Vec<Answer>) -> Vec<Answer> {
        if let Some(answers) = answers_still_holding(self.answered.borrow().as_ref(), &at) {
            return answers;
        }
        let answers = work_out();
        *self.answered.borrow_mut() = Some((at, answers.clone()));
        answers
    }
}

fn answers_still_holding<At: PartialEq, Answer: Clone>(answered: Option<&(At, Vec<Answer>)>, at: &At) -> Option<Vec<Answer>> {
    answered.filter(|(answered_at, _)| answered_at == at).map(|(_, answers)| answers.clone())
}

pub(crate) fn kept_with_newest(newest: SetAside, older: Vec<SetAside>) -> Vec<SetAside> {
    let mut kept: Vec<SetAside> = std::iter::once(newest).chain(older).collect();
    while kept.len() > 1 && over_a_cap(&kept) {
        kept.pop();
    }
    kept
}

pub(crate) fn kept_in_turn(newest_first: Vec<SetAside>) -> Vec<SetAside> {
    newest_first.into_iter().rev().fold(Vec::new(), |kept, newest| kept_with_newest(newest, kept))
}

pub(crate) fn to_save(open: Option<&Proposal>, kept: &[SetAside], now: SystemTime) -> Vec<SetAside> {
    let savable: Vec<SetAside> = kept.iter().filter(|kept| !kept.too_big_to_save).cloned().collect();
    match open.map(|open| SetAside::new(open.clone(), WhySetAside::Saved, now)).filter(|open| !open.too_big_to_save) {
        Some(open) => kept_with_newest(open, savable),
        None => savable,
    }
}

fn over_a_cap(kept: &[SetAside]) -> bool {
    let notes: usize = kept.iter().map(|entry| entry.proposal.notes_held()).sum();
    kept.len() > MAX_SET_ASIDE || notes > MAX_SET_ASIDE_NOTES
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use super::{KeptAnswers, MAX_SET_ASIDE, MAX_SET_ASIDE_NOTES, SetAside, WhySetAside, kept_with_newest};
    use crate::{BringBackError, Changed, ClipId, Note, NoteId, NoteRef, Part, Picks, Proposal, Proposer, Takes, TrackId, Variation};

    fn adding_and_removing(id: u32, added: usize, removed: usize) -> SetAside {
        let part = Part {
            track: TrackId(1),
            start_tick: 0,
            end_tick: 3_840,
            takes: Takes::Bars,
            bars_taken: vec![(0, 3_840)],
            removed: (0..removed as u32).map(|n| NoteRef { clip: ClipId(2), note: NoteId(n) }).collect(),
            added: (0..added as u64).map(|n| Note::new(60, n, 1, 100)).collect(),
            paired: Vec::new(),
            track_name: "Synth".to_string(),
            changed: Changed::default(),
            summary: String::new(),
        };
        let proposal = Proposal {
            id,
            variations: vec![Variation { label: String::new(), parts: vec![part] }],
            picks: Picks::default(),
            by: Proposer::Assistant,
        };
        SetAside::new(proposal, WhySetAside::Rejected, SystemTime::UNIX_EPOCH)
    }

    fn ids(kept: &[SetAside]) -> Vec<u32> {
        kept.iter().map(|entry| entry.proposal.id).collect()
    }

    fn set_aside_in_turn(entries: impl IntoIterator<Item = SetAside>) -> Vec<SetAside> {
        entries.into_iter().fold(Vec::new(), |kept, newest| kept_with_newest(newest, kept))
    }

    type Answers = KeptAnswers<u32, Result<(), BringBackError>>;

    #[test]
    fn answers_asked_at_the_same_point_are_given_back_without_working_them_out_again() {
        let kept = Answers::default();
        kept.asked_at(1, || vec![Ok(())]);

        let again = kept.asked_at(1, || unreachable!("worked out again"));

        assert_eq!(again, vec![Ok(())]);
    }

    #[test]
    fn answers_asked_at_another_point_are_worked_out_again_and_kept_for_it() {
        let kept = Answers::default();
        kept.asked_at(1, || vec![Ok(())]);

        let moved = kept.asked_at(2, || vec![Err(BringBackError::WouldChangeNothing)]);
        let again = kept.asked_at(2, || unreachable!("worked out again"));

        assert_eq!((moved, again), (vec![Err(BringBackError::WouldChangeNothing)], vec![Err(BringBackError::WouldChangeNothing)]));
    }

    #[test]
    fn the_notes_counted_are_the_added_notes_and_the_removed_refs_over_every_variation() {
        let mut entry = adding_and_removing(1, 3, 2);
        let second = entry.proposal.variations[0].clone();
        entry.proposal.variations.push(second);

        assert_eq!(entry.proposal.notes_held(), 10);
    }

    #[test]
    fn an_eleventh_drops_the_oldest() {
        let kept = set_aside_in_turn((1..=MAX_SET_ASIDE as u32 + 1).map(|id| adding_and_removing(id, 1, 1)));

        assert_eq!(ids(&kept), (2..=MAX_SET_ASIDE as u32 + 1).rev().collect::<Vec<_>>());
    }

    #[test]
    fn proposals_over_the_note_budget_in_all_drop_the_oldest_until_within() {
        let a_third_of_the_budget_and_more = MAX_SET_ASIDE_NOTES / 3 + 1;
        let each = |id| adding_and_removing(id, a_third_of_the_budget_and_more, 0);

        let kept = set_aside_in_turn([each(1), each(2), each(3)]);

        assert_eq!(ids(&kept), [3, 2]);
        assert!(kept.iter().all(|entry| !entry.too_big_to_save));
    }

    #[test]
    fn a_budget_reached_exactly_keeps_them_all() {
        let half = MAX_SET_ASIDE_NOTES / 2;

        let kept = set_aside_in_turn([adding_and_removing(1, half, 0), adding_and_removing(2, 0, half)]);

        assert_eq!(ids(&kept), [2, 1]);
    }

    #[test]
    fn one_proposal_over_the_note_budget_is_kept_alone_and_marked_too_big_to_save() {
        let too_big = adding_and_removing(3, MAX_SET_ASIDE_NOTES, 1);

        let kept = set_aside_in_turn([adding_and_removing(1, 1, 1), adding_and_removing(2, 1, 1), too_big]);

        assert_eq!(ids(&kept), [3]);
        assert!(kept[0].too_big_to_save);
    }

    #[test]
    fn a_proposal_too_big_to_save_is_dropped_by_the_next_one_set_aside() {
        let kept = set_aside_in_turn([adding_and_removing(1, MAX_SET_ASIDE_NOTES + 1, 0), adding_and_removing(2, 1, 1)]);

        assert_eq!(ids(&kept), [2]);
    }
}
