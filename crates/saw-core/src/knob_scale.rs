use crate::KNOB_RANGE;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KnobScale {
    pub least: f32,
    pub most: f32,
    pub logarithmic: bool,
    pub stepped: bool,
}

impl KnobScale {
    pub const fn linear(least: f32, most: f32) -> KnobScale {
        KnobScale { least, most, logarithmic: false, stepped: false }
    }

    pub const fn logarithmic(least: f32, most: f32) -> KnobScale {
        KnobScale { least, most, logarithmic: true, stepped: false }
    }

    pub const fn in_steps(least: f32, most: f32) -> KnobScale {
        KnobScale { least, most, logarithmic: false, stepped: true }
    }

    pub fn units_at(self, position: f32) -> f32 {
        let along = if position.is_nan() { *KNOB_RANGE.start() } else { position.clamp(*KNOB_RANGE.start(), *KNOB_RANGE.end()) };
        let units = if self.through_the_octaves() { self.least * (self.most / self.least).powf(along) } else { self.least + (self.most - self.least) * along };
        if self.stepped { self.least + (units - self.least).round() } else { units }
    }

    pub fn position_of(self, units: f32) -> f32 {
        let (start, end) = (*KNOB_RANGE.start(), *KNOB_RANGE.end());
        let along = if self.through_the_octaves() {
            (units / self.least).ln() / (self.most / self.least).ln()
        } else {
            (units - self.least) / (self.most - self.least)
        };
        if along.is_finite() { along.clamp(start, end) } else { start }
    }

    fn through_the_octaves(self) -> bool {
        self.logarithmic && !self.stepped && self.least > 0.0 && self.most > 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::KnobScale;

    const CUTOFF: KnobScale = KnobScale::logarithmic(20.0, 20_000.0);

    fn near(one: f32, other: f32) -> bool {
        (one - other).abs() <= other.abs() * 1e-5
    }

    #[test]
    fn a_linear_knob_moves_evenly_from_its_least_to_its_most() {
        let percent = KnobScale::linear(0.0, 100.0);
        assert_eq!([0.0, 0.25, 0.5, 1.0].map(|at| percent.units_at(at)), [0.0, 25.0, 50.0, 100.0]);
        assert_eq!(KnobScale::linear(-20.0, 40.0).units_at(0.5), 10.0);
    }

    #[test]
    fn a_logarithmic_knob_moves_evenly_through_the_octaves() {
        assert!(near(CUTOFF.units_at(0.0), 20.0) && near(CUTOFF.units_at(1.0), 20_000.0));
        assert!(near(CUTOFF.units_at(1.0 / 3.0), 200.0), "{}", CUTOFF.units_at(1.0 / 3.0));
        assert!(near(CUTOFF.units_at(2.0 / 3.0), 2_000.0));
    }

    #[test]
    fn a_stepped_knob_takes_the_nearest_step() {
        let rate = KnobScale::in_steps(0.0, 9.0);
        assert_eq!([0.0, 0.05, 0.06, 0.5, 0.94, 1.0].map(|at| rate.units_at(at)), [0.0, 0.0, 1.0, 5.0, 8.0, 9.0]);
        assert_eq!(KnobScale::in_steps(1.0, 4.0).units_at(0.4), 2.0);
    }

    #[test]
    fn a_position_outside_0_to_1_is_kept_at_the_nearest_end() {
        assert_eq!(KnobScale::linear(0.0, 100.0).units_at(1.5), 100.0);
        assert_eq!(KnobScale::linear(0.0, 100.0).units_at(-0.5), 0.0);
        assert_eq!(KnobScale::linear(0.0, 100.0).units_at(f32::NAN), 0.0);
        assert!(near(CUTOFF.units_at(7.0), 20_000.0));
    }

    #[test]
    fn a_value_in_the_knobs_units_is_at_the_position_that_reads_it_back() {
        assert!(near(CUTOFF.position_of(200.0), 1.0 / 3.0));
        assert!(near(CUTOFF.units_at(CUTOFF.position_of(400.0)), 400.0));
        assert_eq!(KnobScale::linear(-20.0, 40.0).position_of(10.0), 0.5);
        let mode = KnobScale::in_steps(0.0, 2.0);
        assert_eq!([0.0, 1.0, 2.0].map(|step| mode.units_at(mode.position_of(step))), [0.0, 1.0, 2.0]);
    }

    #[test]
    fn a_value_past_a_knobs_ends_or_a_knob_with_no_span_is_at_an_end() {
        assert_eq!(KnobScale::linear(0.0, 100.0).position_of(150.0), 1.0);
        assert_eq!(CUTOFF.position_of(1.0), 0.0);
        assert_eq!(KnobScale::linear(5.0, 5.0).position_of(5.0), 0.0);
    }

    #[test]
    fn a_logarithmic_knob_that_reaches_zero_or_below_moves_linearly() {
        assert_eq!(KnobScale::logarithmic(0.0, 10.0).units_at(0.5), 5.0);
        assert_eq!(KnobScale::logarithmic(-10.0, 10.0).units_at(0.5), 0.0);
    }
}
