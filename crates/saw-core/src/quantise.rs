use std::fmt;
use std::ops::{RangeBounds, RangeInclusive};

use crate::Grid;

pub const SWING_STEPS: [Grid; 2] = [Grid::Eighth, Grid::Sixteenth];
pub const SWING_PERCENTS: RangeInclusive<u32> = 50..=75;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwingRefusal {
    Step { step_ticks: u64 },
    Percent { percent: u32 },
}

impl fmt::Display for SwingRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SwingRefusal::Step { step_ticks } => {
                let steps = swing_step_names();
                write!(f, "swing plays every second {steps} late, so its step is {steps}, not a step of {step_ticks} ticks")
            }
            SwingRefusal::Percent { percent } => write!(
                f,
                "swing is {} (straight) to {} percent, not {percent}; 67 is close to triplets",
                SWING_PERCENTS.start(),
                SWING_PERCENTS.end()
            ),
        }
    }
}

pub fn swing_step_names() -> String {
    SWING_STEPS.map(Grid::name).join(" or ")
}

pub(crate) fn swing_allowed(step_ticks: u64, percent: u32) -> Result<(), SwingRefusal> {
    if !SWING_STEPS.iter().any(|grid| grid.ticks() == step_ticks) {
        return Err(SwingRefusal::Step { step_ticks });
    }
    if !SWING_PERCENTS.contains(&percent) {
        return Err(SwingRefusal::Percent { percent });
    }
    Ok(())
}

pub(crate) fn swung_grid(step_ticks: u64, percent: u32, bar: u64) -> Result<SnapGrid, SwingRefusal> {
    swing_allowed(step_ticks, percent).map(|()| SnapGrid::Swung { step: step_ticks, percent, bar })
}

pub(crate) fn length_keeping_its_end(start_tick: u64, duration_ticks: u64, new_start: u64) -> u64 {
    let end = start_tick + duration_ticks;
    if new_start < end { end - new_start } else { duration_ticks }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SnapGrid {
    Straight { step: u64 },
    Swung { step: u64, percent: u32, bar: u64 },
}

impl SnapGrid {
    fn points_around(self, position: u64) -> (u64, u64) {
        match self {
            SnapGrid::Straight { step } => {
                let before = position - position % step;
                (before, before + step)
            }
            SnapGrid::Swung { step, percent, bar } => {
                let bar_start = position - position % bar;
                let (before, after) = swung_points_around(position - bar_start, step, percent, bar);
                (bar_start + before, bar_start + after)
            }
        }
    }
}

fn swung_points_around(in_bar: u64, step: u64, percent: u32, bar: u64) -> (u64, u64) {
    let pair = 2 * step;
    let pair_start = in_bar - in_bar % pair;
    let next = (pair_start + pair).min(bar);
    let whole_pair = pair_start + pair <= bar;
    let swung_point = pair_start + (pair * u64::from(percent) + 50) / 100;
    match (whole_pair, in_bar >= swung_point) {
        (true, true) => (swung_point, next),
        (true, false) => (pair_start, swung_point),
        (false, _) => (pair_start, next),
    }
}

pub(crate) fn nearest_step_within(position: u64, step: u64, range: impl RangeBounds<u64>) -> u64 {
    nearest_within(position, SnapGrid::Straight { step }, range)
}

pub(crate) fn snapped_length(start_tick: u64, duration_ticks: u64, step_ticks: u64) -> u64 {
    nearest_step_within(start_tick.saturating_add(duration_ticks), step_ticks, start_tick + 1..) - start_tick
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
mod swung {
    use super::{SnapGrid, nearest_within};

    const SIXTEENTH: u64 = 240;
    const EIGHTH: u64 = 480;
    const QUARTER: u64 = 960;
    const BAR_OF_FOUR: u64 = 3840;
    const BAR_OF_SEVEN_EIGHTHS: u64 = 3360;
    const TRIPLET_EIGHTH: u64 = 320;

    fn swung(step: u64, percent: u32, bar: u64) -> SnapGrid {
        SnapGrid::Swung { step, percent, bar }
    }

    fn snapped(position: u64, grid: SnapGrid) -> u64 {
        nearest_within(position, grid, 0..u64::MAX)
    }

    #[test]
    fn at_fifty_percent_the_swung_grid_is_the_straight_grid() {
        for position in (0..BAR_OF_FOUR * 2).step_by(37) {
            assert_eq!(snapped(position, swung(SIXTEENTH, 50, BAR_OF_FOUR)), snapped(position, SnapGrid::Straight { step: SIXTEENTH }), "at {position}");
        }
    }

    #[test]
    fn at_sixty_seven_percent_the_second_sixteenth_of_each_pair_lands_within_two_ticks_of_the_triplet() {
        let grid = swung(SIXTEENTH, 67, BAR_OF_FOUR);
        for pair_start in (0..BAR_OF_FOUR * 2).step_by(2 * SIXTEENTH as usize) {
            let second = snapped(pair_start + SIXTEENTH, grid);
            assert!(second.abs_diff(pair_start + TRIPLET_EIGHTH) <= 2, "{second} for the pair at {pair_start}");
            assert_eq!(snapped(pair_start, grid), pair_start, "the first of each pair stays");
        }
    }

    #[test]
    fn at_sixty_percent_every_and_lands_a_tenth_of_a_quarter_late() {
        let grid = swung(EIGHTH, 60, BAR_OF_FOUR);
        for beat in (0..BAR_OF_FOUR * 2).step_by(QUARTER as usize) {
            assert_eq!(snapped(beat + EIGHTH, grid), beat + EIGHTH + QUARTER / 10);
        }
    }

    #[test]
    fn a_swung_point_snaps_to_itself_so_swinging_twice_is_swinging_once() {
        let grid = swung(EIGHTH, 60, BAR_OF_FOUR);
        for position in (0..BAR_OF_FOUR * 2).step_by(53) {
            let once = snapped(position, grid);
            assert_eq!(snapped(once, grid), once, "from {position}");
        }
    }

    #[test]
    fn a_start_snaps_to_whichever_point_of_the_pair_is_nearer() {
        let grid = swung(EIGHTH, 60, BAR_OF_FOUR);
        assert_eq!(snapped(287, grid), 0);
        assert_eq!(snapped(288, grid), 576, "halfway goes to the later point");
        assert_eq!(snapped(767, grid), 576);
        assert_eq!(snapped(768, grid), QUARTER);
    }

    #[test]
    fn pairs_start_again_at_each_bar_line_and_an_odd_step_left_at_the_end_of_a_bar_stays_straight() {
        let grid = swung(EIGHTH, 60, BAR_OF_SEVEN_EIGHTHS);
        assert_eq!(snapped(3 * QUARTER + 100, grid), 3 * QUARTER, "the seventh eighth has no partner");
        assert_eq!(snapped(BAR_OF_SEVEN_EIGHTHS + EIGHTH, grid), BAR_OF_SEVEN_EIGHTHS + 576);
    }

    #[test]
    fn a_nearest_point_outside_the_range_takes_the_other_one() {
        let grid = swung(EIGHTH, 60, BAR_OF_FOUR);
        assert_eq!(nearest_within(500, grid, 0..576), 0);
        assert_eq!(nearest_within(500, grid, 100..1000), 576);
    }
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
