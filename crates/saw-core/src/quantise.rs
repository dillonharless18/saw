use std::ops::RangeBounds;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SnapGrid {
    Straight { step: u64 },
}

impl SnapGrid {
    fn points_around(self, position: u64) -> (u64, u64) {
        match self {
            SnapGrid::Straight { step } => {
                let before = position - position % step;
                (before, before + step)
            }
        }
    }
}

pub(crate) fn nearest_step_within(position: u64, step: u64, range: impl RangeBounds<u64>) -> u64 {
    nearest_within(position, SnapGrid::Straight { step }, range)
}

pub(crate) fn nearest_within(position: u64, grid: SnapGrid, range: impl RangeBounds<u64>) -> u64 {
    let (before, after) = grid.points_around(position);
    let (nearest, other) = if position - before < after - position { (before, after) } else { (after, before) };
    if range.contains(&nearest) {
        return nearest;
    }
    if range.contains(&other) {
        return other;
    }
    position
}

#[cfg(test)]
mod tests {
    use super::nearest_step_within;

    const STEP: u64 = 240;

    #[test]
    fn a_position_goes_to_the_nearest_multiple_of_the_step() {
        assert_eq!(nearest_step_within(500, STEP, 0..1000), 480);
        assert_eq!(nearest_step_within(130, STEP, 0..1000), 240);
        assert_eq!(nearest_step_within(110, STEP, 0..1000), 0);
    }

    #[test]
    fn a_position_halfway_between_two_multiples_goes_to_the_later_one() {
        assert_eq!(nearest_step_within(120, STEP, 0..1000), 240);
        assert_eq!(nearest_step_within(360, STEP, 0..1000), 480);
    }

    #[test]
    fn a_nearest_multiple_past_the_range_end_takes_the_step_before() {
        assert_eq!(nearest_step_within(950, STEP, 0..900), 720);
    }

    #[test]
    fn a_nearest_multiple_before_the_range_start_takes_the_step_after() {
        assert_eq!(nearest_step_within(10, STEP, 200..1000), 240);
    }

    #[test]
    fn a_position_stays_where_it_is_when_neither_multiple_fits_the_range() {
        assert_eq!(nearest_step_within(130, STEP, 130..131), 130);
    }
}
