use std::ops::Range;

pub(crate) fn nearest_step_within(position: u64, step: u64, range: Range<u64>) -> u64 {
    let before = position - position % step;
    let after = before + step;
    let (nearest, other) = if position - before < after - position { (before, after) } else { (after, before) };
    if range.contains(&nearest) {
        return nearest;
    }
    if range.contains(&other) {
        return other;
    }
    position
}
