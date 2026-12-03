use std::ops::Range;

use crate::ClipPlacement;
use crate::repeats::reaches_into;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cut {
    Shortened { placement: ClipPlacement, ends_at: u64 },
    TakenOut { placement: ClipPlacement },
    Split { placement: ClipPlacement, ends_at: u64, after_starts: u64 },
    Trimmed { placement: ClipPlacement, starts_at: u64 },
}

impl Cut {
    pub(crate) fn placement(&self) -> ClipPlacement {
        match self {
            Cut::Shortened { placement, .. } | Cut::TakenOut { placement } | Cut::Split { placement, .. } | Cut::Trimmed { placement, .. } => *placement,
        }
    }

    pub(crate) fn adds_a_part(&self) -> bool {
        matches!(self, Cut::Split { .. })
    }
}

fn under(placement: ClipPlacement, length_ticks: u64, covered: &Range<u64>) -> Option<Cut> {
    let plays = placement.ticks_played(length_ticks);
    let overlaps = plays.start < covered.end && covered.start < plays.end;
    if !overlaps {
        return None;
    }
    let its_start = placement.clip_ticks(length_ticks).start;
    let ends_at = placement.to_clip(covered.start, length_ticks).filter(|ends_at| *ends_at > its_start);
    let resumes = placement.to_clip(covered.end, length_ticks);
    Some(match (ends_at, resumes) {
        (None, None) => Cut::TakenOut { placement },
        (Some(ends_at), None) => Cut::Shortened { placement, ends_at },
        (Some(ends_at), Some(after_starts)) => Cut::Split { placement, ends_at, after_starts },
        (None, Some(starts_at)) => Cut::Trimmed { placement, starts_at },
    })
}

pub(crate) fn parts_added(cuts: &[Cut]) -> usize {
    cuts.iter().filter(|cut| cut.adds_a_part()).count()
}

fn in_start_order<'a>(placed: impl Iterator<Item = &'a (ClipPlacement, u64)>) -> Vec<&'a (ClipPlacement, u64)> {
    let mut in_order: Vec<&(ClipPlacement, u64)> = placed.collect();
    in_order.sort_by_key(|(placement, _)| placement.start_tick);
    in_order
}

pub(crate) fn cuts_over(placed: &[(ClipPlacement, u64)], covered: Range<u64>) -> Vec<Cut> {
    in_start_order(placed.iter())
        .into_iter()
        .filter_map(|(placement, length_ticks)| under(*placement, *length_ticks, &covered))
        .collect()
}

pub(crate) fn repeats_landed_on(placed: &[(ClipPlacement, u64)]) -> Option<(ClipPlacement, u64)> {
    let lands_on = |looped: &ClipPlacement, repeats: &Range<u64>| {
        placed.iter().any(|(other, length)| other != looped && reaches_into(repeats, &other.ticks_covered(*length)))
    };
    placed
        .iter()
        .map(|(looped, length)| (*looped, *length, looped.repeats(*length)))
        .filter(|(_, _, repeats)| !repeats.is_empty())
        .find(|(looped, _, repeats)| lands_on(looped, repeats))
        .map(|(looped, length, _)| (looped, length))
}

pub(crate) fn cuts_under(placed: &[(ClipPlacement, u64)], covered: Range<u64>, except: ClipPlacement) -> Result<Vec<Cut>, Vec<ClipPlacement>> {
    let in_order = in_start_order(placed.iter().filter(|(placement, _)| *placement != except));
    let mut cuts = Vec::new();
    let mut its_own = Vec::new();
    for (placement, length_ticks) in in_order {
        let Some(cut) = under(*placement, *length_ticks, &covered) else { continue };
        if placement.clip == except.clip { its_own.push(*placement) } else { cuts.push(cut) }
    }
    if its_own.is_empty() { Ok(cuts) } else { Err(its_own) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ClipId;

    const OTHER: ClipPlacement = ClipPlacement::at(ClipId(1), 100);
    const OTHER_LENGTH: u64 = 100;

    fn under_other(covered: Range<u64>) -> Option<Cut> {
        under(OTHER, OTHER_LENGTH, &covered)
    }

    #[test]
    fn a_span_that_only_touches_a_clip_leaves_it_alone() {
        assert_eq!(under_other(0..100), None);
        assert_eq!(under_other(200..300), None);
    }

    #[test]
    fn a_span_from_inside_a_clip_to_its_end_or_past_shortens_it_to_where_the_span_starts() {
        let shortened = Some(Cut::Shortened { placement: OTHER, ends_at: 50 });

        assert_eq!(under_other(150..200), shortened);
        assert_eq!(under_other(150..300), shortened);
    }

    #[test]
    fn a_span_over_all_of_a_clip_takes_it_out_even_when_their_ends_meet_exactly() {
        let taken_out = Some(Cut::TakenOut { placement: OTHER });

        assert_eq!(under_other(100..200), taken_out);
        assert_eq!(under_other(0..300), taken_out);
    }

    #[test]
    fn a_span_inside_a_clip_splits_it_the_part_before_up_to_the_span_and_the_part_after_from_its_end() {
        assert_eq!(under_other(120..180), Some(Cut::Split { placement: OTHER, ends_at: 20, after_starts: 80 }));
        assert_eq!(under_other(101..199), Some(Cut::Split { placement: OTHER, ends_at: 1, after_starts: 99 }));
    }

    #[test]
    fn a_span_over_a_clips_start_trims_it_to_start_where_the_span_ends_even_when_their_starts_meet_exactly() {
        let trimmed = Some(Cut::Trimmed { placement: OTHER, starts_at: 50 });

        assert_eq!(under_other(50..150), trimmed);
        assert_eq!(under_other(100..150), trimmed);
        assert_eq!(under_other(0..199), Some(Cut::Trimmed { placement: OTHER, starts_at: 99 }));
    }

    #[test]
    fn a_clip_played_from_further_in_is_cut_at_the_clip_ticks_it_plays_there() {
        let played_from_30 = ClipPlacement { offset_ticks: 30, ..OTHER };
        let under_it = |covered: Range<u64>| under(played_from_30, OTHER_LENGTH, &covered);

        assert_eq!(under_it(150..300), Some(Cut::Shortened { placement: played_from_30, ends_at: 80 }));
        assert_eq!(under_it(120..180), Some(Cut::Split { placement: played_from_30, ends_at: 50, after_starts: 110 }));
        assert_eq!(under_it(50..150), Some(Cut::Trimmed { placement: played_from_30, starts_at: 80 }));
        assert_eq!(under_it(100..200), Some(Cut::TakenOut { placement: played_from_30 }));
    }

    #[test]
    fn the_cuts_are_in_the_order_the_clips_start_and_leave_out_the_clip_excepted() {
        let first = ClipPlacement::at(ClipId(2), 0);
        let moving = ClipPlacement::at(ClipId(3), 400);
        let placed = [(OTHER, OTHER_LENGTH), (moving, 100), (first, 100)];

        assert_eq!(
            cuts_under(&placed, 50..450, moving),
            Ok(vec![Cut::Shortened { placement: first, ends_at: 50 }, Cut::TakenOut { placement: OTHER }])
        );
    }

    #[test]
    fn a_span_with_nothing_excepted_cuts_every_clip_it_covers_in_the_order_they_start() {
        let first = ClipPlacement::at(ClipId(2), 0);
        let placed = [(OTHER, OTHER_LENGTH), (first, 100)];

        assert_eq!(cuts_over(&placed, 50..150), vec![Cut::Shortened { placement: first, ends_at: 50 }, Cut::Trimmed { placement: OTHER, starts_at: 50 }]);
        assert_eq!(cuts_over(&placed, 300..400), Vec::new());
    }

    #[test]
    fn repeats_land_on_a_clip_they_reach_into_and_a_clip_with_none_lands_on_nothing() {
        let looped = ClipPlacement::at(ClipId(2), 0).looping_over(300);
        let after_it = |start_tick| (ClipPlacement::at(ClipId(3), start_tick), 100);

        assert_eq!(repeats_landed_on(&[(looped, 100), after_it(250)]), Some((looped, 100)));
        assert_eq!(repeats_landed_on(&[(looped, 100), after_it(300)]), None);
        assert_eq!(repeats_landed_on(&[(ClipPlacement::at(ClipId(2), 0), 100), after_it(50)]), None, "no repeats, so nothing to land on");
    }

    #[test]
    fn a_span_never_cuts_another_placement_of_the_clip_excepted() {
        let moving = ClipPlacement::at(OTHER.clip, 400);
        let placed = [(OTHER, OTHER_LENGTH), (moving, OTHER_LENGTH)];

        assert_eq!(cuts_under(&placed, 150..250, moving), Err(vec![OTHER]));
        assert_eq!(cuts_under(&placed, 0..300, moving), Err(vec![OTHER]));
        assert_eq!(cuts_under(&placed, 120..180, moving), Err(vec![OTHER]));
        assert_eq!(cuts_under(&placed, 50..150, moving), Err(vec![OTHER]));
    }
}
