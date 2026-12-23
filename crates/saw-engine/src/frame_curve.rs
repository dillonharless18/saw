use saw_core::{Curve, ramp_value};

#[derive(Debug, Clone, Copy, PartialEq)]
struct FramePoint {
    frame: u64,
    value: f32,
    bend: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrameCurve {
    points: Vec<FramePoint>,
}

impl FrameCurve {
    pub const NONE: FrameCurve = FrameCurve { points: Vec::new() };

    pub fn of(curve: &Curve, frame_at: impl Fn(u64) -> u64) -> FrameCurve {
        let points = curve.points().iter().map(|point| FramePoint { frame: frame_at(point.tick), value: point.value, bend: point.bend }).collect();
        FrameCurve { points }
    }

    pub fn is_none(&self) -> bool {
        self.points.is_empty()
    }

    pub fn value_at(&self, frame: u64) -> Option<f32> {
        if self.is_none() {
            return None;
        }
        let after = self.points.partition_point(|point| point.frame <= frame);
        let at_or_before = after.checked_sub(1).map(|place| self.points[place]);
        match (at_or_before, self.points.get(after)) {
            (None, None) => None,
            (None, Some(first)) => Some(first.value),
            (Some(last), None) => Some(last.value),
            (Some(from), Some(to)) => Some(ramped(from, *to, frame)),
        }
    }
}

fn ramped(from: FramePoint, to: FramePoint, frame: u64) -> f32 {
    ramp_value(from.value, to.value, from.bend, (frame - from.frame) as f64 / (to.frame - from.frame) as f64)
}

#[cfg(test)]
mod tests {
    use saw_core::{Automated, AutomationPoint, CurveEdit, TrackId, Which};

    use super::*;

    const FRAMES_A_TICK: u64 = 25;

    fn curve(points: &[(u64, f32)]) -> FrameCurve {
        let points = points.iter().map(|&(tick, value)| AutomationPoint::straight(tick, value)).collect();
        let curve = Curve::checked(points, Automated::Volume(TrackId(1))).unwrap();
        FrameCurve::of(&curve, |tick| tick * FRAMES_A_TICK)
    }

    #[test]
    fn no_points_give_no_value_so_the_setting_itself_applies() {
        assert_eq!(FrameCurve::NONE.value_at(0), None);
        assert!(FrameCurve::NONE.is_none() && curve(&[]).is_none() && !curve(&[(0, 0.0)]).is_none());
        assert_eq!(curve(&[]).value_at(1_000), None);
    }

    #[test]
    fn a_curve_is_flat_before_its_first_point_and_after_its_last() {
        let curve = curve(&[(10, 0.25), (20, 0.75)]);
        assert_eq!(curve.value_at(0), Some(0.25));
        assert_eq!(curve.value_at(10 * FRAMES_A_TICK), Some(0.25));
        assert_eq!(curve.value_at(20 * FRAMES_A_TICK), Some(0.75));
        assert_eq!(curve.value_at(u64::MAX), Some(0.75));
    }

    #[test]
    fn between_two_points_the_value_ramps_frame_by_frame_not_tick_by_tick() {
        let curve = curve(&[(0, 0.0), (1, 1.0)]);
        let values: Vec<f32> = (0..=FRAMES_A_TICK).map(|frame| curve.value_at(frame).unwrap()).collect();
        assert!(values.windows(2).all(|pair| pair[0] < pair[1]));
        assert_eq!(values[0], 0.0);
        assert_eq!(values[FRAMES_A_TICK as usize / 5], 0.2);
        assert_eq!(values[FRAMES_A_TICK as usize], 1.0);
    }

    #[test]
    fn a_bent_ramp_matches_the_projects_own_value_at_every_tick() {
        let of = Automated::Volume(TrackId(1));
        let mut as_written = Curve::checked(vec![AutomationPoint::straight(0, 0.1), AutomationPoint::straight(40, 0.9)], of).unwrap();
        as_written = as_written.edited(CurveEdit::Bend { tick: 0, which: Which::First, bend: 0.7 }, of).unwrap();
        let in_frames = FrameCurve::of(&as_written, |tick| tick * FRAMES_A_TICK);
        for tick in 0..=40 {
            assert_eq!(in_frames.value_at(tick * FRAMES_A_TICK), as_written.value_at(tick));
        }
    }

    #[test]
    fn a_curve_matches_the_projects_own_value_at_every_tick() {
        let points = [(0, 0.1), (3, 0.9), (7, 0.4)];
        let in_frames = curve(&points);
        let as_written = Curve::checked(points.iter().map(|&(tick, value)| AutomationPoint::straight(tick, value)).collect(), Automated::Volume(TrackId(1))).unwrap();
        for tick in 0..10 {
            assert_eq!(in_frames.value_at(tick * FRAMES_A_TICK), as_written.value_at(tick));
        }
    }
}
