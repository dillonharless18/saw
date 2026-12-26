use std::sync::Mutex;

use saw_core::tool_input::PluginControlsAsked;
use saw_core::{ControlsChanged, ControlsOf, ControlsToSet, EffectSlotId, HeldIn, PluginControl, PluginControls, PluginLabel, PluginPlace, Session, StripKey};

use saw_plugin_host::{Found, Parameter};

use crate::built_in_effects::is_saws_own;
use crate::lent_helpers::{self, Held};
use crate::plugin_helpers::{PluginHelpers, PluginRead};
use crate::plugin_scan::name_of;
use crate::what_helpers_share::SetOrLent;
use crate::{AppState, session_taken_now};

pub fn control_for_the_core(control: &Parameter) -> PluginControl {
    PluginControl {
        id: control.id,
        name: control.name.clone(),
        unit: control.unit.clone(),
        least: control.least,
        most: control.most,
        value: control.value,
        value_names: control.value_names.clone(),
        logarithmic: control.logarithmic,
    }
}

pub fn controls_for_the_core(read: Vec<PluginRead>, found: &[Found]) -> PluginControls {
    PluginControls {
        read: read
            .into_iter()
            .map(|read| ControlsOf {
                held_in: read.held_in,
                name: name_of(found, &read.plugin).to_string(),
                controls: read.controls.iter().map(control_for_the_core).collect(),
                plugin: read.plugin,
            })
            .collect(),
    }
}

fn read_of_plugins(controls: &PluginControls) -> Vec<&ControlsOf> {
    controls.read.iter().filter(|read| !is_saws_own(&read.plugin)).collect()
}

pub fn told_unless_known(session: &mut Session, controls: PluginControls) -> bool {
    if *session.plugin_controls_known() == controls {
        return false;
    }
    let a_plugins_knobs_differ = read_of_plugins(session.plugin_controls_known()) != read_of_plugins(&controls);
    session.know_plugin_controls(controls);
    a_plugins_knobs_differ
}

pub fn labels_of(found: &[Found]) -> Vec<PluginLabel> {
    found.iter().map(|plugin| PluginLabel::of(&plugin.id, &plugin.name, &plugin.maker)).collect()
}

pub fn labels_told_unless_known(session: &mut Session, labels: Vec<PluginLabel>) -> bool {
    let news = session.plugin_labels_known() != labels;
    if news {
        session.know_plugin_labels(labels);
    }
    news
}

pub(crate) fn controls_followed(state: &AppState, found: &[Found]) -> Result<bool, String> {
    let read = lent_helpers::controls_read(&*state.plugins)?;
    Ok(controls_told(&mut *session_taken_now(&state.session)?, read, found))
}

fn controls_told(session: &mut Session, read: Vec<PluginRead>, found: &[Found]) -> bool {
    let labels_news = labels_told_unless_known(session, labels_of(found));
    let controls_news = told_unless_known(session, controls_for_the_core(read, found));
    labels_news || controls_news
}

const ITS_EFFECTS_ARE_RESTARTING: &str = "its strip's effects are restarting. Try again in a moment.";

fn another_effect_runs_there(running: Option<EffectSlotId>, asked: HeldIn) -> bool {
    running.is_some_and(|slot| HeldIn::EffectSlot(slot) != asked)
}

fn lent_or_set(helpers: &mut PluginHelpers, to_set: &ControlsToSet) -> Result<SetOrLent, String> {
    let lent = match (to_set.place, to_set.strip) {
        (PluginPlace::Effect(place), strip) if another_effect_runs_there(helpers.effect_slot_running_at(strip, place), to_set.held_in) => return Err(ITS_EFFECTS_ARE_RESTARTING.to_string()),
        (PluginPlace::Effect(place), strip) => helpers.effect_lent_to_set(strip, place, &to_set.settings),
        (PluginPlace::Instrument, StripKey::Track(track)) => helpers.instrument_lent(track).map(SetOrLent::Lent),
        (PluginPlace::Instrument, strip) => return Err(format!("{strip} plays no instrument plugin")),
    };
    lent.map_err(|error| error.to_string())
}

pub fn controls_set_through(helpers: &mut PluginHelpers, to_set: &ControlsToSet) -> Result<ControlsChanged, String> {
    lent_helpers::controls_set(&Held::of(helpers), |helpers| lent_or_set(helpers, to_set), &to_set.settings)
}

pub(crate) fn controls_set_off_the_lock(plugins: &Mutex<PluginHelpers>, to_set: &ControlsToSet) -> Result<ControlsChanged, String> {
    lent_helpers::controls_set(plugins, |helpers| lent_or_set(helpers, to_set), &to_set.settings)
}

#[tauri::command]
pub(crate) fn plugin_controls(state: tauri::State<'_, AppState>, track: String, place: u32, words: String) -> Result<String, String> {
    let session = session_taken_now(&state.session)?;
    session.plugin_controls(&PluginControlsAsked { track, place, words }).map_err(|refused| refused.to_string())
}

#[cfg(test)]
mod tests {
    use saw_core::{EffectSlotId, ON_OR_OFF, HeldIn, TrackId};
    use saw_plugin_host::{Found, Parameter, PluginKind};

    use super::{PluginRead, controls_for_the_core, labels_of, labels_told_unless_known, told_unless_known};

    const A_SLOT: HeldIn = HeldIn::EffectSlot(EffectSlotId(7));

    #[test]
    fn the_core_and_the_host_word_on_or_off_alike() {
        assert_eq!(ON_OR_OFF, saw_plugin_host::ON_OR_OFF);
    }

    #[test]
    fn controls_read_reach_the_core_named_as_the_scan_found_the_plugin() {
        let cutoff = Parameter { id: 7, name: "Cutoff".to_string(), value: 1200.0, least: 20.0, most: 20_000.0, unit: "Hz".to_string(), writable: true, logarithmic: true, can_ramp: false, value_names: Vec::new() };
        let read = vec![PluginRead { held_in: A_SLOT, plugin: "au:aufx:Filt:ACME".to_string(), controls: vec![cutoff] }];
        let found = [Found { id: "au:aufx:Filt:ACME".to_string(), name: "Filter".to_string(), maker: "ACME".to_string(), kind: PluginKind::Effect, declared: vec![] }];

        let core = controls_for_the_core(read, &found);

        let told = &core.read[0];
        assert_eq!((told.held_in, told.plugin.as_str(), told.name.as_str()), (A_SLOT, "au:aufx:Filt:ACME", "Filter"));
        assert_eq!((told.controls[0].id, told.controls[0].name.as_str(), told.controls[0].value), (7, "Cutoff", 1200.0));
    }

    #[test]
    fn an_instruments_controls_reach_the_core_by_its_track() {
        let read = vec![PluginRead { held_in: HeldIn::Instrument(TrackId(2)), plugin: "au:aumu:Smpl:ACME".to_string(), controls: Vec::new() }];

        let core = controls_for_the_core(read, &[]);

        assert_eq!(core.read[0].held_in, HeldIn::Instrument(TrackId(2)));
    }

    #[test]
    fn what_the_scan_found_and_what_was_read_are_news_to_the_session_only_when_they_differ_from_what_it_knows() {
        let mut session = crate::testing::demo_session();
        let found = [crate::testing::lowpass_found()];
        let read = || vec![PluginRead { held_in: A_SLOT, plugin: found[0].id.clone(), controls: Vec::new() }];

        let news_at_first = (labels_told_unless_known(&mut session, labels_of(&found)), told_unless_known(&mut session, controls_for_the_core(read(), &found)));
        let news_again = (labels_told_unless_known(&mut session, labels_of(&found)), told_unless_known(&mut session, controls_for_the_core(read(), &found)));

        assert_eq!((news_at_first, news_again), ((true, true), (false, false)));
        assert_eq!(session.plugin_label(&found[0].id), Some("AULowpass (Apple)"));
    }

    #[test]
    fn a_knob_of_saws_own_effect_turned_is_told_to_the_session_and_is_no_news_of_a_plugins_knobs() {
        let mut session = crate::testing::demo_session();
        let saws_filter = |cutoff_hz: f32| {
            let plugin = crate::testing::saws_filter_at(0, 0, cutoff_hz);
            let controls = crate::built_in_effects::built_in_controls(&plugin).expect("SAW's Filter has knobs");
            controls_for_the_core(vec![PluginRead { held_in: A_SLOT, plugin: plugin.id, controls }], &[])
        };
        told_unless_known(&mut session, saws_filter(400.0));

        let news = told_unless_known(&mut session, saws_filter(800.0));

        assert!(!news);
        assert_eq!(*session.plugin_controls_known(), saws_filter(800.0));
    }
}
