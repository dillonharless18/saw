use std::ops::Range;

use crate::ClipPlacement;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cut {
    Shortened { placement: ClipPlacement, length_ticks: u64 },
    TakenOut { placement: ClipPlacement },
    Split { placement: ClipPlacement, length_ticks: u64, after_starts: u64 },
}

impl Cut {
    pub(crate) fn placement(&self) -> ClipPlacement {
        match self {
            Cut::Shortened { placement, .. } | Cut::TakenOut { placement } | Cut::Split { placement, .. } => *placement,
        }
    }

    pub(crate) fn makes_a_clip(&self) -> bool {
        matches!(self, Cut::Split { .. })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Under {
    Untouched,
    Cut(Cut),
    NotYet,
}

fn under(placement: ClipPlacement, length_ticks: u64, covered: &Range<u64>) -> Under {
    let plays = placement.start_tick..placement.to_timeline(length_ticks);
    let overlaps = plays.start < covered.end && covered.start < plays.end;
    if !overlaps {
        return Under::Untouched;
    }
    let kept = placement.to_clip(covered.start, length_ticks).filter(|kept| *kept > 0);
    let resumes = placement.to_clip(covered.end, length_ticks);
    match (kept, resumes) {
        (None, None) => Under::Cut(Cut::TakenOut { placement }),
        (Some(length_ticks), None) => Under::Cut(Cut::Shortened { placement, length_ticks }),
        (Some(length_ticks), Some(after_starts)) => Under::Cut(Cut::Split { placement, length_ticks, after_starts }),
        (None, Some(_)) => Under::NotYet,
    }
}

fn under_the_moving_clip(placement: ClipPlacement, length_ticks: u64, covered: &Range<u64>) -> Under {
    match under(placement, length_ticks, covered) {
        Under::Untouched => Under::Untouched,
        Under::Cut(_) | Under::NotYet => Under::NotYet,
    }
}

pub(crate) fn cuts_under(placed: &[(ClipPlacement, u64)], covered: Range<u64>, except: ClipPlacement) -> Result<Vec<Cut>, Vec<ClipPlacement>> {
    let mut in_order: Vec<&(ClipPlacement, u64)> = placed.iter().filter(|(placement, _)| *placement != except).collect();
    in_order.sort_by_key(|(placement, _)| placement.start_tick);
    let mut cuts = Vec::new();
    let mut not_yet = Vec::new();
    for (placement, length_ticks) in in_order {
        let judged = if placement.clip == except.clip { under_the_moving_clip } else { under };
        match judged(*placement, *length_ticks, &covered) {
            Under::Untouched => {}
            Under::Cut(cut) => cuts.push(cut),
            Under::NotYet => not_yet.push(*placement),
        }
    }
    if not_yet.is_empty() { Ok(cuts) } else { Err(not_yet) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ClipId;

    const OTHER: ClipPlacement = ClipPlacement { clip: ClipId(1), start_tick: 100 };
    const OTHER_LENGTH: u64 = 100;

    fn under_other(covered: Range<u64>) -> Under {
        under(OTHER, OTHER_LENGTH, &covered)
    }

    #[test]
    fn a_span_that_only_touches_a_clip_leaves_it_alone() {
        assert_eq!(under_other(0..100), Under::Untouched);
        assert_eq!(under_other(200..300), Under::Untouched);
    }

    #[test]
    fn a_span_from_inside_a_clip_to_its_end_or_past_shortens_it_to_where_the_span_starts() {
        let shortened = Under::Cut(Cut::Shortened { placement: OTHER, length_ticks: 50 });

        assert_eq!(under_other(150..200), shortened);
        assert_eq!(under_other(150..300), shortened);
    }

    #[test]
    fn a_span_over_all_of_a_clip_takes_it_out_even_when_their_ends_meet_exactly() {
        let taken_out = Under::Cut(Cut::TakenOut { placement: OTHER });

        assert_eq!(under_other(100..200), taken_out);
        assert_eq!(under_other(0..300), taken_out);
    }

    #[test]
    fn a_span_inside_a_clip_splits_it_the_part_before_up_to_the_span_and_the_part_after_from_its_end() {
        assert_eq!(under_other(120..180), Under::Cut(Cut::Split { placement: OTHER, length_ticks: 20, after_starts: 80 }));
        assert_eq!(under_other(101..199), Under::Cut(Cut::Split { placement: OTHER, length_ticks: 1, after_starts: 99 }));
    }

    #[test]
    fn a_span_over_a_clips_start_cannot_cut_it_yet() {
        assert_eq!(under_other(50..150), Under::NotYet);
        assert_eq!(under_other(100..150), Under::NotYet);
    }

    #[test]
    fn the_cuts_are_in_the_order_the_clips_start_and_leave_out_the_clip_excepted() {
        let first = ClipPlacement { clip: ClipId(2), start_tick: 0 };
        let moving = ClipPlacement { clip: ClipId(3), start_tick: 400 };
        let placed = [(OTHER, OTHER_LENGTH), (moving, 100), (first, 100)];

        assert_eq!(
            cuts_under(&placed, 50..450, moving),
            Ok(vec![Cut::Shortened { placement: first, length_ticks: 50 }, Cut::TakenOut { placement: OTHER }])
        );
    }

    #[test]
    fn a_span_never_cuts_another_placement_of_the_clip_excepted() {
        let moving = ClipPlacement { clip: OTHER.clip, start_tick: 400 };
        let placed = [(OTHER, OTHER_LENGTH), (moving, OTHER_LENGTH)];

        assert_eq!(cuts_under(&placed, 150..250, moving), Err(vec![OTHER]));
        assert_eq!(cuts_under(&placed, 0..300, moving), Err(vec![OTHER]));
        assert_eq!(cuts_under(&placed, 120..180, moving), Err(vec![OTHER]));
    }

    #[test]
    fn any_clip_that_cannot_be_cut_yet_is_named_instead_of_the_cuts() {
        let placed = [(OTHER, OTHER_LENGTH)];
        let moving = ClipPlacement { clip: ClipId(3), start_tick: 400 };

        assert_eq!(cuts_under(&placed, 50..150, moving), Err(vec![OTHER]));
    }
}
