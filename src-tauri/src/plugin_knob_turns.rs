use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use saw_core::KnobScale;
use saw_engine::Knobs;
use saw_plugin_host::link::MOST_FRAMES;
use saw_plugin_host::{MOST_TURNS, Parameter};

use crate::plugin_controls::control_for_the_core;

pub const FRAMES_A_STEP: u64 = 64;
pub const MOST_KNOBS_TURNED: usize = MOST_TURNS / (MOST_FRAMES / FRAMES_A_STEP as usize);

pub fn knob_scale_of(knob: &Parameter) -> KnobScale {
    control_for_the_core(knob).scale()
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct KnobScales(Vec<(u32, KnobScale)>);

impl KnobScales {
    pub fn of(knobs: &[Parameter]) -> KnobScales {
        KnobScales(knobs.iter().filter(|knob| knob.writable).map(|knob| (knob.id, knob_scale_of(knob))).collect())
    }

    fn of_knob(&self, control: u32) -> Option<KnobScale> {
        self.0.iter().find(|(id, _)| *id == control).map(|(_, scale)| *scale)
    }
}

#[derive(Debug, Clone, Default)]
pub struct StateWantedBack(Arc<AtomicBool>);

impl StateWantedBack {
    fn raise(&self) {
        self.0.store(true, Ordering::Release);
    }

    pub fn taken(&self) -> bool {
        self.0.swap(false, Ordering::AcqRel)
    }
}

pub struct KnobsTurned {
    scales: KnobScales,
    turned: Vec<u32>,
    turning: Vec<u32>,
    wanted_back: StateWantedBack,
}

impl KnobsTurned {
    pub fn new(scales: KnobScales) -> KnobsTurned {
        KnobsTurned { scales, turned: Vec::with_capacity(MOST_KNOBS_TURNED), turning: Vec::with_capacity(MOST_KNOBS_TURNED), wanted_back: StateWantedBack::default() }
    }

    pub fn state_wanted_back(&self) -> StateWantedBack {
        self.wanted_back.clone()
    }

    pub fn turned_through(&mut self, knobs: Knobs<'_>, frames: usize, turn: impl FnMut(usize, u32, f32)) {
        if self.lets_go_through(knobs, frames, turn) {
            self.wanted_back.raise();
        }
    }

    fn lets_go_through(&mut self, knobs: Knobs<'_>, frames: usize, mut turn: impl FnMut(usize, u32, f32)) -> bool {
        if knobs.is_empty() && self.turned.is_empty() {
            return false;
        }
        self.turning.clear();
        for step in knobs.each_step(frames, FRAMES_A_STEP) {
            let Some(scale) = self.scales.of_knob(step.control) else { continue };
            if !self.turning.contains(&step.control) {
                if self.turning.len() == MOST_KNOBS_TURNED {
                    continue;
                }
                self.turning.push(step.control);
            }
            turn(step.at, step.control, scale.units_at(step.position));
        }
        let let_go = self.turned.iter().any(|knob| !self.turning.contains(knob));
        std::mem::swap(&mut self.turned, &mut self.turning);
        let_go
    }
}

#[cfg(test)]
mod tests {
    use saw_core::{Automated, AutomationPoint, Curve, TimeSignature, TrackId};
    use saw_engine::{FrameCurve, KnobFrameCurve, Transport};

    use super::*;

    const LEVEL: u32 = 0;
    const CUTOFF: u32 = 1;
    const GONE: u32 = 7;

    fn knob(id: u32, (least, most): (f32, f32), logarithmic: bool, value_names: &[&str]) -> Parameter {
        Parameter {
            id,
            name: format!("Knob {id}"),
            value: least,
            least,
            most,
            unit: String::new(),
            writable: true,
            logarithmic,
            can_ramp: false,
            value_names: value_names.iter().map(|name| name.to_string()).collect(),
        }
    }

    fn the_swept_fakes_knobs() -> Vec<Parameter> {
        vec![knob(LEVEL, (0.0, 1.0), false, &[]), knob(CUTOFF, (10.0, 20_000.0), true, &[])]
    }

    fn held_at(position: f32) -> FrameCurve {
        FrameCurve::of(&Curve::checked(vec![AutomationPoint::straight(0, position)], Automated::Volume(TrackId(1))).unwrap(), |tick| tick)
    }

    fn rising_over(frames: u64) -> FrameCurve {
        let points = vec![AutomationPoint::straight(0, 0.0), AutomationPoint::straight(frames, 1.0)];
        FrameCurve::of(&Curve::checked(points, Automated::Volume(TrackId(1))).unwrap(), |tick| tick)
    }

    fn playing_at(frame: u64) -> Transport {
        Transport { playing: true, frame, tempo_bpm: 120.0, meter: TimeSignature::new(4, 4), looped: None }
    }

    fn turned(knobs: &mut KnobsTurned, curves: &[KnobFrameCurve], frames: usize) -> Vec<(usize, u32, f32)> {
        let mut turns = Vec::new();
        knobs.turned_through(Knobs::following(curves, playing_at(0)), frames, |at, control, value| turns.push((at, control, value)));
        turns
    }

    #[test]
    fn a_knob_with_named_values_steps_a_logarithmic_one_moves_through_the_octaves_and_any_other_moves_evenly() {
        assert_eq!(knob_scale_of(&knob(3, (0.0, 3.0), true, &["Off", "Slow", "Fast", "Wild"])), KnobScale::in_steps(0.0, 3.0));
        assert_eq!(knob_scale_of(&knob(4, (1.0, 9.0), false, &["One", "Two", "Three"])), KnobScale::in_steps(1.0, 3.0), "one step a name, from the least");
        assert_eq!(knob_scale_of(&knob(5, (20_000.0, 10.0), true, &[])), KnobScale::linear(20_000.0, 10.0), "as the lane draws it");
        assert_eq!(knob_scale_of(&knob(1, (10.0, 20_000.0), true, &[])), KnobScale::logarithmic(10.0, 20_000.0));
        assert_eq!(knob_scale_of(&knob(0, (-20.0, 40.0), false, &[])), KnobScale::linear(-20.0, 40.0));
    }

    #[test]
    fn an_on_or_off_knob_switches_at_the_middle_of_its_travel() {
        let bypass = Parameter { unit: saw_plugin_host::ON_OR_OFF.to_string(), ..knob(6, (0.0, 1.0), false, &[]) };
        assert_eq!(knob_scale_of(&bypass), KnobScale::in_steps(0.0, 1.0));
        assert_eq!([0.2, 0.49, 0.5, 0.9].map(|position| knob_scale_of(&bypass).units_at(position)), [0.0, 0.0, 1.0, 1.0]);
    }

    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct KnobOfACase {
        unit: String,
        least: f32,
        most: f32,
        logarithmic: bool,
        value_names: Vec<String>,
    }

    #[derive(serde::Deserialize)]
    struct Case {
        knob: KnobOfACase,
        at: Vec<(f32, f32)>,
    }

    const AS_NEAR_AS_A_LANE_SHOWS: f32 = 1e-4;

    #[test]
    fn a_plugins_knob_is_turned_to_the_value_its_lane_draws_at_every_position_of_the_cases_the_lane_reads_too() {
        let cases: Vec<Case> = serde_json::from_str(include_str!("../../crates/saw-core/src/knob_scale_cases.json")).expect("the cases are plain data");
        for Case { knob: case, at } in &cases {
            let names: Vec<&str> = case.value_names.iter().map(String::as_str).collect();
            let reported = Parameter { unit: case.unit.clone(), ..knob(0, (case.least, case.most), case.logarithmic, &names) };
            for &(position, units) in at {
                let turned_to = knob_scale_of(&reported).units_at(position);
                assert!((turned_to - units).abs() <= units.abs().max(1.0) * AS_NEAR_AS_A_LANE_SHOWS, "{names:?} {}..{} at {position}: {turned_to}, not {units}", case.least, case.most);
            }
        }
    }

    #[test]
    fn only_a_knob_the_plugin_lets_be_set_has_a_scale() {
        let read_only = Parameter { writable: false, ..knob(2, (0.0, 1.0), false, &[]) };
        let scales = KnobScales::of(&[knob(0, (0.0, 1.0), false, &[]), read_only]);
        assert!(scales.of_knob(0).is_some() && scales.of_knob(2).is_none());
    }

    #[test]
    fn each_step_of_a_curve_is_turned_in_the_knobs_own_units_every_64_frames() {
        let mut knobs = KnobsTurned::new(KnobScales::of(&the_swept_fakes_knobs()));
        let curves = [KnobFrameCurve { control: LEVEL, curve: rising_over(256) }, KnobFrameCurve { control: CUTOFF, curve: held_at(0.5) }];

        let turns = turned(&mut knobs, &curves, 128);

        let middle_of_the_octaves = KnobScale::logarithmic(10.0, 20_000.0).units_at(0.5);
        assert_eq!(turns, [(0, LEVEL, 0.0), (0, CUTOFF, middle_of_the_octaves), (64, LEVEL, 0.25), (64, CUTOFF, middle_of_the_octaves)]);
    }

    #[test]
    fn a_curve_on_a_knob_the_plugin_no_longer_reports_turns_nothing() {
        let mut knobs = KnobsTurned::new(KnobScales::of(&the_swept_fakes_knobs()));
        assert_eq!(turned(&mut knobs, &[KnobFrameCurve { control: GONE, curve: held_at(0.5) }], 512), []);
        assert!(!knobs.state_wanted_back().taken());
    }

    #[test]
    fn a_knob_whose_range_changed_plays_the_curves_positions_over_its_new_range() {
        let mut knobs = KnobsTurned::new(KnobScales::of(&[knob(LEVEL, (0.0, 10.0), false, &[])]));
        assert_eq!(turned(&mut knobs, &[KnobFrameCurve { control: LEVEL, curve: held_at(0.5) }], 1), [(0, LEVEL, 5.0)]);
    }

    #[test]
    fn once_a_knob_it_turned_has_no_curve_the_plugins_saved_state_is_wanted_back_once() {
        let mut knobs = KnobsTurned::new(KnobScales::of(&the_swept_fakes_knobs()));
        let wanted_back = knobs.state_wanted_back();
        let both = [KnobFrameCurve { control: LEVEL, curve: held_at(0.5) }, KnobFrameCurve { control: CUTOFF, curve: held_at(0.5) }];
        turned(&mut knobs, &both, 512);
        turned(&mut knobs, &both, 512);
        assert!(!wanted_back.taken(), "both still curved");

        turned(&mut knobs, &both[..1], 512);

        assert!(wanted_back.taken());
        assert!(!wanted_back.taken(), "taken once");
        turned(&mut knobs, &both[..1], 512);
        assert!(!wanted_back.taken(), "nothing more let go");
        turned(&mut knobs, &[], 512);
        assert!(wanted_back.taken(), "the last curve cleared");
    }

    #[test]
    fn at_most_128_knobs_are_turned_a_run_so_a_runs_turns_fit_the_helpers_list() {
        let many: Vec<Parameter> = (0..200).map(|id| knob(id, (0.0, 1.0), false, &[])).collect();
        let mut knobs = KnobsTurned::new(KnobScales::of(&many));
        let curves: Vec<KnobFrameCurve> = (0..200).map(|control| KnobFrameCurve { control, curve: rising_over(512) }).collect();

        let turns = turned(&mut knobs, &curves, MOST_FRAMES);

        assert_eq!(MOST_KNOBS_TURNED, 128);
        assert_eq!(turns.len(), MOST_TURNS);
        assert!(turns.iter().all(|(_, control, _)| *control < 128));
    }

    fn nanoseconds_a_frame_turning(curved: u32) -> f64 {
        const RUNS: u64 = 20_000;
        let five: Vec<Parameter> = (0..5).map(|id| knob(id, (10.0, 20_000.0), id % 2 == 1, &[])).collect();
        let mut knobs = KnobsTurned::new(KnobScales::of(&five));
        let curves: Vec<KnobFrameCurve> = (0..curved).map(|control| KnobFrameCurve { control, curve: rising_over(48_000 * 60) }).collect();
        let mut heard = 0.0;
        let started = std::time::Instant::now();
        for run in 0..RUNS {
            let now = playing_at(run * MOST_FRAMES as u64);
            knobs.turned_through(Knobs::following(&curves, now), MOST_FRAMES, |_, _, value| heard += value);
        }
        std::hint::black_box(heard);
        started.elapsed().as_nanos() as f64 / (RUNS as f64 * MOST_FRAMES as f64)
    }

    #[test]
    #[ignore = "a timing, printed not asserted: run with --run-ignored only --no-capture"]
    fn what_turning_a_plugins_curved_knobs_costs_a_frame() {
        for round in 0..2 {
            let [none, one, five] = [0, 1, 5].map(nanoseconds_a_frame_turning);
            println!("round {round}: turning a plugin's curved knobs, ns a frame: none {none:.1}, one {one:.1}, five {five:.1}");
        }
    }
}
