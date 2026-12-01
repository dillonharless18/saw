use std::ops::Range;

use crate::ClipPlacement;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cut {
    Shortened { placement: ClipPlacement, length_ticks: u64 },
    TakenOut { placement: ClipPlacement },
}

impl Cut {
    pub(crate) fn placement(&self) -> ClipPlacement {
        match self {
            Cut::Shortened { placement, .. } | Cut::TakenOut { placement } => *placement,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Under {
    Untouched,
    Cut(Cut),
    NotYet,
}

fn under(placement: ClipPlacement, plays: &Range<u64>, covered: &Range<u64>) -> Under {
    let overlaps = plays.start < covered.end && covered.start < plays.end;
    if !overlaps {
        return Under::Untouched;
    }
    let covers_its_start = covered.start <= plays.start;
    let covers_its_end = plays.end <= covered.end;
    match (covers_its_start, covers_its_end) {
        (true, true) => Under::Cut(Cut::TakenOut { placement }),
        (false, true) => Under::Cut(Cut::Shortened {
            placement,
            length_ticks: covered.start - plays.start,
        }),
        (_, false) => Under::NotYet,
    }
}

pub(crate) fn cuts_under(placed: &[(ClipPlacement, Range<u64>)], covered: Range<u64>, except: ClipPlacement) -> Result<Vec<Cut>, Vec<ClipPlacement>> {
    let mut in_order: Vec<&(ClipPlacement, Range<u64>)> = placed.iter().filter(|(placement, _)| *placement != except).collect();
    in_order.sort_by_key(|(placement, _)| placement.start_tick);
    let mut cuts = Vec::new();
    let mut not_yet = Vec::new();
    for (placement, plays) in in_order {
        match under(*placement, plays, &covered) {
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
    const OTHER_PLAYS: Range<u64> = 100..200;

    fn under_other(covered: Range<u64>) -> Under {
        under(OTHER, &OTHER_PLAYS, &covered)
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
    fn a_span_inside_a_clip_or_over_its_start_cannot_cut_it_yet() {
        assert_eq!(under_other(120..180), Under::NotYet);
        assert_eq!(under_other(50..150), Under::NotYet);
        assert_eq!(under_other(100..150), Under::NotYet);
    }

    #[test]
    fn the_cuts_are_in_the_order_the_clips_start_and_leave_out_the_clip_excepted() {
        let first = ClipPlacement { clip: ClipId(2), start_tick: 0 };
        let moving = ClipPlacement { clip: ClipId(3), start_tick: 400 };
        let placed = [(OTHER, OTHER_PLAYS), (moving, 400..500), (first, 0..100)];

        assert_eq!(
            cuts_under(&placed, 50..450, moving),
            Ok(vec![Cut::Shortened { placement: first, length_ticks: 50 }, Cut::TakenOut { placement: OTHER }])
        );
    }

    #[test]
    fn any_clip_that_cannot_be_cut_yet_is_named_instead_of_the_cuts() {
        let placed = [(OTHER, OTHER_PLAYS)];
        let moving = ClipPlacement { clip: ClipId(3), start_tick: 400 };

        assert_eq!(cuts_under(&placed, 50..150, moving), Err(vec![OTHER]));
    }
}
