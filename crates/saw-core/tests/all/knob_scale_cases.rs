use saw_core::PluginControl;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Knob {
    unit: String,
    least: f32,
    most: f32,
    logarithmic: bool,
    value_names: Vec<String>,
}

#[derive(Deserialize)]
struct Case {
    knob: Knob,
    at: Vec<(f32, f32)>,
    of: Vec<(f32, f32)>,
}

const AS_NEAR_AS_A_LANE_SHOWS: f32 = 1e-4;
const KINDS_OF_KNOB_TRIED: usize = 9;

fn the_cases_the_lane_reads_too() -> Vec<Case> {
    serde_json::from_str(include_str!("../../src/knob_scale_cases.json")).expect("the cases are plain data")
}

fn as_the_plugin_reports(knob: &Knob) -> PluginControl {
    PluginControl {
        id: 0,
        name: "Knob".to_string(),
        unit: knob.unit.clone(),
        least: knob.least,
        most: knob.most,
        value: knob.least,
        value_names: knob.value_names.clone(),
        logarithmic: knob.logarithmic,
    }
}

#[test]
fn every_knob_of_the_cases_the_lane_reads_too_is_at_the_same_value_at_each_position() {
    let cases = the_cases_the_lane_reads_too();
    assert!(cases.len() >= KINDS_OF_KNOB_TRIED, "linear, logarithmic, named from 0, from 1 and past its names, and on or off are all tried");
    for case in &cases {
        let scale = as_the_plugin_reports(&case.knob).scale();
        for &(position, units) in &case.at {
            let played = scale.units_at(position);
            assert!(
                (played - units).abs() <= units.abs().max(1.0) * AS_NEAR_AS_A_LANE_SHOWS,
                "{:?} {}..{} at {position}: {played}, not {units}",
                case.knob.value_names,
                case.knob.least,
                case.knob.most
            );
        }
    }
}

#[test]
fn every_knob_of_the_cases_is_at_the_same_position_for_each_value_as_the_lane_puts_it() {
    for case in &the_cases_the_lane_reads_too() {
        let scale = as_the_plugin_reports(&case.knob).scale();
        for &(units, position) in &case.of {
            let placed = scale.position_of(units);
            assert!((placed - position).abs() <= AS_NEAR_AS_A_LANE_SHOWS, "{:?} {}..{} for {units}: {placed}, not {position}", case.knob.value_names, case.knob.least, case.knob.most);
        }
    }
}
