use std::io;

use saw_core::PluginRef;
use saw_engine::{Effect, Filter, FilterDial, FilterMode, FilterSetting, LEAST_CUTOFF_HZ, MOST_CUTOFF_HZ, Reverb, ReverbDial, ReverbSetting};
use saw_plugin_host::{Found, Parameter, PluginKind, Setting};

use crate::effect_start::{HeldBy, RunningEffect, StartsEffects};
use crate::plugin_helper::Starting;

pub const SAWS_REVERB: &str = "saw:reverb";
pub const SAWS_FILTER: &str = "saw:filter";
const SAW: &str = "SAW";
pub const SIZE: u32 = 0;
pub const MIX: u32 = 1;
const MODE: u32 = 0;
const CUTOFF: u32 = 1;
const RESONANCE: u32 = 2;
const LAST_MODE: usize = FilterMode::ALL.len() - 1;
const HUNDREDTHS: f32 = 100.0;

type Started = (Box<dyn Effect>, BuiltInDial);

struct BuiltIn {
    id: &'static str,
    name: &'static str,
    kind: &'static str,
    has_a_window: bool,
    as_added: fn() -> Vec<u8>,
    controls: fn(&[u8]) -> Vec<Parameter>,
    with: fn(&[u8], &[Setting]) -> io::Result<Vec<u8>>,
    started: fn(u32, &[u8]) -> Started,
}

const BUILT_INS: [BuiltIn; 2] = [
    BuiltIn { id: SAWS_REVERB, name: "Reverb", kind: "Reverb", has_a_window: true, as_added: reverb_as_added, controls: reverb_controls, with: reverb_with, started: reverb_started },
    BuiltIn { id: SAWS_FILTER, name: "Filter", kind: "Filter", has_a_window: false, as_added: filter_as_added, controls: filter_controls, with: filter_with, started: filter_started },
];

fn built_in(id: &str) -> Option<&'static BuiltIn> {
    BUILT_INS.iter().find(|built_in| built_in.id == id)
}

fn found(built_in: &BuiltIn) -> Found {
    Found { id: built_in.id.to_string(), name: built_in.name.to_string(), maker: SAW.to_string(), kind: PluginKind::Effect, declared: vec![built_in.kind.to_string()] }
}

pub fn built_in_effects() -> Vec<Found> {
    BUILT_INS.iter().map(found).collect()
}

pub fn without_a_window_yet(plugin: &PluginRef) -> Option<&'static str> {
    built_in(&plugin.id).filter(|built_in| !built_in.has_a_window).map(|built_in| built_in.name)
}

pub fn with_the_built_ins(found: Vec<Found>) -> Vec<Found> {
    built_in_effects().into_iter().chain(found).collect()
}

pub enum BuiltInDial {
    Reverb(ReverbDial),
    Filter(FilterDial),
}

impl BuiltInDial {
    pub fn turned_to(&self, plugin: &PluginRef) {
        match self {
            BuiltInDial::Reverb(dial) => dial.turn_to(ReverbSetting::from_state(&plugin.state)),
            BuiltInDial::Filter(dial) => dial.turn_to(FilterSetting::from_state(&plugin.state)),
        }
    }
}

fn built_in_started(plugin: &PluginRef, sample_rate: u32) -> Option<Started> {
    built_in(&plugin.id).map(|built_in| (built_in.started)(sample_rate, &plugin.state))
}

pub fn as_added(id: String) -> PluginRef {
    let state = built_in(&id).map_or_else(Vec::new, |built_in| (built_in.as_added)());
    PluginRef { id, state }
}

pub fn built_in_controls(plugin: &PluginRef) -> Option<Vec<Parameter>> {
    built_in(&plugin.id).map(|built_in| (built_in.controls)(&plugin.state))
}

pub fn built_in_with(plugin: &PluginRef, settings: &[Setting]) -> io::Result<PluginRef> {
    let built_in = built_in(&plugin.id).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, format!("{} is not built into SAW", plugin.id)))?;
    Ok(PluginRef { id: plugin.id.clone(), state: (built_in.with)(&plugin.state, settings)? })
}

fn no_such_control(name: &str, id: u32) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, format!("SAW's {name} has no control {id}"))
}

fn hundredths_control(id: u32, name: &str, unit: &str, fraction: f32) -> Parameter {
    Parameter { id, name: name.to_string(), value: (fraction * HUNDREDTHS).round(), least: 0.0, most: HUNDREDTHS, unit: unit.to_string(), writable: true, value_names: Vec::new() }
}

fn fraction_of(value: f32) -> f32 {
    (value / HUNDREDTHS).clamp(0.0, 1.0)
}

fn reverb_as_added() -> Vec<u8> {
    ReverbSetting::AS_ADDED.state().to_vec()
}

fn reverb_controls(state: &[u8]) -> Vec<Parameter> {
    let setting = ReverbSetting::from_state(state);
    vec![hundredths_control(SIZE, "Size", "", setting.size), hundredths_control(MIX, "Mix", "%", setting.mix)]
}

fn reverb_set(setting: ReverbSetting, &(id, value): &Setting) -> io::Result<ReverbSetting> {
    match id {
        SIZE => Ok(ReverbSetting { size: fraction_of(value), ..setting }),
        MIX => Ok(ReverbSetting { mix: fraction_of(value), ..setting }),
        _ => Err(no_such_control("Reverb", id)),
    }
}

fn reverb_with(state: &[u8], settings: &[Setting]) -> io::Result<Vec<u8>> {
    Ok(settings.iter().try_fold(ReverbSetting::from_state(state), reverb_set)?.state().to_vec())
}

fn reverb_started(sample_rate: u32, state: &[u8]) -> Started {
    let reverb = Reverb::from_state(sample_rate, state);
    let dial = BuiltInDial::Reverb(reverb.dial());
    (Box::new(reverb), dial)
}

fn filter_as_added() -> Vec<u8> {
    FilterSetting::AS_ADDED.state().to_vec()
}

fn filter_controls(state: &[u8]) -> Vec<Parameter> {
    let setting = FilterSetting::from_state(state);
    let mode = Parameter {
        id: MODE,
        name: "Mode".to_string(),
        value: setting.mode.index() as f32,
        least: 0.0,
        most: LAST_MODE as f32,
        unit: String::new(),
        writable: true,
        value_names: FilterMode::ALL.map(|mode| mode.name().to_string()).to_vec(),
    };
    let cutoff = Parameter { id: CUTOFF, name: "Cutoff".to_string(), value: setting.cutoff_hz.round(), least: LEAST_CUTOFF_HZ, most: MOST_CUTOFF_HZ, unit: "Hz".to_string(), writable: true, value_names: Vec::new() };
    vec![mode, cutoff, hundredths_control(RESONANCE, "Resonance", "", setting.resonance)]
}

fn mode_at(value: f32) -> FilterMode {
    FilterMode::ALL[value.round().clamp(0.0, LAST_MODE as f32) as usize]
}

fn filter_set(setting: FilterSetting, &(id, value): &Setting) -> io::Result<FilterSetting> {
    match id {
        MODE => Ok(setting.switched_to(mode_at(value))),
        CUTOFF => Ok(FilterSetting { cutoff_hz: value, ..setting }),
        RESONANCE => Ok(FilterSetting { resonance: fraction_of(value), ..setting }),
        _ => Err(no_such_control("Filter", id)),
    }
}

fn filter_with(state: &[u8], settings: &[Setting]) -> io::Result<Vec<u8>> {
    Ok(settings.iter().try_fold(FilterSetting::from_state(state), filter_set)?.state().to_vec())
}

fn filter_started(sample_rate: u32, state: &[u8]) -> Started {
    let filter = Filter::from_state(sample_rate, state);
    let dial = BuiltInDial::Filter(filter.dial());
    (Box::new(filter), dial)
}

pub struct BuiltInsFirst<'a, S> {
    pub sample_rate: u32,
    pub otherwise: &'a S,
}

impl<S: StartsEffects> StartsEffects for BuiltInsFirst<'_, S> {
    fn effect_started(&self, plugin: &PluginRef, starting: Starting) -> io::Result<RunningEffect> {
        match built_in_started(plugin, self.sample_rate) {
            Some((effect, dial)) => Ok(RunningEffect { effect, held_by: HeldBy::InProcess(dial) }),
            None => self.otherwise.effect_started(plugin, starting),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use saw_core::PluginRef;

    use super::{BuiltInsFirst, CUTOFF, MIX, MODE, RESONANCE, SAWS_FILTER, SAWS_REVERB, SIZE, as_added, built_in_controls, built_in_effects, built_in_with};
    use crate::effect_start::{HeldBy, StartsEffects};
    use crate::testing::{saws_filter, saws_filter_at, saws_reverb, with_no_plugin_helper};

    const RATE: u32 = 48_000;

    #[test]
    fn saws_reverb_starts_in_process_with_no_plugin_helper() {
        let helpers = with_no_plugin_helper(RATE);
        let start = BuiltInsFirst { sample_rate: RATE, otherwise: &helpers };

        let started = start.effect_started(&PluginRef { state: vec![30, 100], ..saws_reverb() }, helpers.starting()).expect("SAW's Reverb needs no helper");

        assert!(matches!(started.held_by, HeldBy::InProcess(_)));
        assert_eq!(started.effect.latency_frames(), 0);
    }

    #[test]
    fn any_other_effect_is_started_by_the_plugin_helper() {
        let helpers = with_no_plugin_helper(RATE);
        let start = BuiltInsFirst { sample_rate: RATE, otherwise: &helpers };

        let started = start.effect_started(&PluginRef { id: "fake:quieter".to_string(), state: Vec::new() }, helpers.starting());

        assert_eq!(started.err().map(|error| error.kind()), Some(io::ErrorKind::NotFound), "the helper's program is missing");
    }

    fn reverb_at(state: Vec<u8>) -> PluginRef {
        PluginRef { state, ..saws_reverb() }
    }

    fn values_of(plugin: &PluginRef) -> Vec<(u32, String, f32, String)> {
        built_in_controls(plugin).expect("SAW's Reverb has controls").into_iter().map(|control| (control.id, control.name, control.value, control.unit)).collect()
    }

    #[test]
    fn saws_reverbs_controls_are_size_and_mix_from_0_to_100_read_from_its_state() {
        assert_eq!(values_of(&reverb_at(vec![30, 70])), vec![(SIZE, "Size".to_string(), 30.0, String::new()), (MIX, "Mix".to_string(), 70.0, "%".to_string())]);
        let size = &built_in_controls(&saws_reverb()).expect("listed")[0];
        assert_eq!((size.least, size.most, size.writable, size.value), (0.0, 100.0, true, 50.0));
    }

    #[test]
    fn a_new_saws_reverb_starts_at_size_50_and_mix_40_and_a_new_plugin_with_no_state() {
        assert_eq!(values_of(&as_added(SAWS_REVERB.to_string())), vec![(SIZE, "Size".to_string(), 50.0, String::new()), (MIX, "Mix".to_string(), 40.0, "%".to_string())]);
        assert_eq!(as_added("fake:quieter".to_string()), PluginRef { id: "fake:quieter".to_string(), state: Vec::new() });
    }

    #[test]
    fn saws_reverb_saved_before_it_had_state_bytes_reads_as_size_50_and_mix_50() {
        assert_eq!(values_of(&saws_reverb()).into_iter().map(|(_, _, value, _)| value).collect::<Vec<_>>(), vec![50.0, 50.0]);
    }

    #[test]
    fn an_effect_not_built_into_saw_has_no_controls_known_here() {
        assert_eq!(built_in_controls(&PluginRef { id: "fake:quieter".to_string(), state: vec![30, 70] }), None);
    }

    #[test]
    fn controls_set_on_saws_reverb_give_its_new_state_kept_within_range() {
        assert_eq!(built_in_with(&saws_reverb(), &[(MIX, 25.0)]).expect("set").state, vec![50, 25]);
        assert_eq!(built_in_with(&reverb_at(vec![10, 20]), &[(SIZE, 140.0), (MIX, -3.0)]).expect("set").state, vec![100, 0]);
        assert_eq!(built_in_with(&reverb_at(vec![10, 20]), &[(SIZE, 33.4)]).expect("set").state, vec![33, 20]);
    }

    #[test]
    fn a_control_saws_reverb_does_not_have_or_another_effect_is_refused() {
        assert_eq!(built_in_with(&saws_reverb(), &[(7, 1.0)]).err().map(|error| error.kind()), Some(io::ErrorKind::InvalidInput));
        assert!(built_in_with(&PluginRef { id: "fake:quieter".to_string(), state: Vec::new() }, &[(SIZE, 1.0)]).is_err());
    }

    #[test]
    fn saws_filter_is_listed_as_a_filter_by_saw_beside_its_reverb() {
        let listed: Vec<(String, String, String, Vec<String>)> = built_in_effects().into_iter().map(|found| (found.id, found.name, found.maker, found.declared)).collect();
        assert_eq!(listed[1], (SAWS_FILTER.to_string(), "Filter".to_string(), "SAW".to_string(), vec!["Filter".to_string()]));
    }

    #[test]
    fn saws_filter_starts_in_process_with_no_plugin_helper() {
        let helpers = with_no_plugin_helper(RATE);
        let start = BuiltInsFirst { sample_rate: RATE, otherwise: &helpers };

        let started = start.effect_started(&saws_filter_at(1, 50, 400.0), helpers.starting()).expect("SAW's Filter needs no helper");

        assert!(matches!(started.held_by, HeldBy::InProcess(_)));
        assert_eq!(started.effect.latency_frames(), 0);
    }

    #[test]
    fn saws_filters_controls_are_mode_by_name_cutoff_in_hz_and_resonance_read_from_its_state() {
        let controls = built_in_controls(&saws_filter_at(2, 35, 432.4)).expect("SAW's Filter has controls");
        let read: Vec<(u32, &str, f32, f32, f32, &str)> = controls.iter().map(|control| (control.id, control.name.as_str(), control.value, control.least, control.most, control.unit.as_str())).collect();
        assert_eq!(read, vec![(MODE, "Mode", 2.0, 0.0, 2.0, ""), (CUTOFF, "Cutoff", 432.0, 20.0, 20_000.0, "Hz"), (RESONANCE, "Resonance", 35.0, 0.0, 100.0, "")]);
        assert_eq!(controls[0].value_names, vec!["Low-pass", "Band-pass", "High-pass"]);
        assert!(controls.iter().all(|control| control.writable));
    }

    #[test]
    fn a_new_saws_filter_is_a_low_pass_fully_open_with_no_resonance_as_is_one_with_no_state() {
        let fresh = built_in_controls(&as_added(SAWS_FILTER.to_string())).expect("listed");
        assert_eq!(fresh.iter().map(|control| control.value).collect::<Vec<_>>(), vec![0.0, 20_000.0, 0.0]);
        assert_eq!(built_in_controls(&saws_filter()), Some(fresh));
    }

    #[test]
    fn controls_set_on_saws_filter_give_its_new_state_kept_within_range() {
        assert_eq!(built_in_with(&saws_filter(), &[(CUTOFF, 400.0), (RESONANCE, 30.0)]).expect("set"), saws_filter_at(0, 30, 400.0));
        assert_eq!(built_in_with(&saws_filter_at(1, 10, 900.0), &[(MODE, 2.0)]).expect("set"), saws_filter_at(2, 10, 900.0), "the cutoff stays where it was");
        assert_eq!(built_in_with(&saws_filter(), &[(MODE, 7.0), (CUTOFF, 1.0e6), (RESONANCE, 140.0)]).expect("set"), saws_filter_at(2, 100, 20_000.0));
        assert_eq!(built_in_with(&saws_filter(), &[(MODE, 2.0)]).expect("set"), saws_filter_at(2, 0, 20.0), "a cutoff left fully open stays fully open for the new mode");
        assert_eq!(built_in_with(&saws_filter(), &[(CUTOFF, 3.0)]).expect("set"), saws_filter_at(0, 0, 20.0));
    }

    #[test]
    fn a_control_saws_filter_does_not_have_is_refused() {
        assert_eq!(built_in_with(&saws_filter(), &[(3, 1.0)]).err().map(|error| error.to_string()), Some("SAW's Filter has no control 3".to_string()));
    }
}
