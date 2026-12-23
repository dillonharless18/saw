use std::io;

use saw_core::PluginRef;
use saw_engine::{Effect, Reverb, ReverbDial, ReverbSetting};
use saw_plugin_host::{Found, Parameter, PluginKind, Setting};

use crate::effect_start::{HeldBy, RunningEffect, StartsEffects};
use crate::plugin_helper::Starting;

pub const SAWS_REVERB: &str = "saw:reverb";
const SAW: &str = "SAW";
pub const SIZE: u32 = 0;
pub const MIX: u32 = 1;
const HUNDREDTHS: f32 = 100.0;

type Started = (Box<dyn Effect>, BuiltInDial);

struct BuiltIn {
    id: &'static str,
    name: &'static str,
    kind: &'static str,
    as_added: fn() -> Vec<u8>,
    controls: fn(&[u8]) -> Vec<Parameter>,
    with: fn(&[u8], &[Setting]) -> io::Result<Vec<u8>>,
    started: fn(u32, &[u8]) -> Started,
}

const BUILT_INS: [BuiltIn; 1] = [BuiltIn {
    id: SAWS_REVERB,
    name: "Reverb",
    kind: "Reverb",
    as_added: reverb_as_added,
    controls: reverb_controls,
    with: reverb_with,
    started: reverb_started,
}];

fn built_in(id: &str) -> Option<&'static BuiltIn> {
    BUILT_INS.iter().find(|built_in| built_in.id == id)
}

fn found(built_in: &BuiltIn) -> Found {
    Found { id: built_in.id.to_string(), name: built_in.name.to_string(), maker: SAW.to_string(), kind: PluginKind::Effect, declared: vec![built_in.kind.to_string()] }
}

pub fn built_in_effects() -> Vec<Found> {
    BUILT_INS.iter().map(found).collect()
}

pub fn with_the_built_ins(found: Vec<Found>) -> Vec<Found> {
    built_in_effects().into_iter().chain(found).collect()
}

pub enum BuiltInDial {
    Reverb(ReverbDial),
}

impl BuiltInDial {
    pub fn turned_to(&self, plugin: &PluginRef) {
        match self {
            BuiltInDial::Reverb(dial) => dial.turn_to(ReverbSetting::from_state(&plugin.state)),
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

    use super::{BuiltInsFirst, MIX, SAWS_REVERB, SIZE, as_added, built_in_controls, built_in_with};
    use crate::effect_start::{HeldBy, StartsEffects};
    use crate::testing::{saws_reverb, with_no_plugin_helper};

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
}
