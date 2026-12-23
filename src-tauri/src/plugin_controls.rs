use std::sync::Mutex;

use saw_core::tool_input::PluginControlsAsked;
use saw_core::{ControlsChanged, ControlsOf, ControlsToSet, PluginControl, PluginControls, PluginPlace, Session, StripKey};

use saw_plugin_host::{Found, Parameter};

use crate::built_in_effects::is_saws_own;
use crate::plugin_helpers::{PlaceRead, PluginHelpers};
use crate::plugin_scan::name_of;
use crate::{AppState, lock, session_taken_now};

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

pub fn controls_for_the_core(read: Vec<PlaceRead>, found: &[Found]) -> PluginControls {
    PluginControls {
        read: read
            .into_iter()
            .map(|place| ControlsOf {
                strip: place.strip,
                place: place.place,
                name: name_of(found, &place.plugin).to_string(),
                controls: place.controls.iter().map(control_for_the_core).collect(),
                curves_followed: is_saws_own(&place.plugin),
                plugin: place.plugin,
            })
            .collect(),
    }
}

pub fn told_unless_known(session: &mut Session, controls: PluginControls) {
    if *session.plugin_controls_known() != controls {
        session.know_plugin_controls(controls);
    }
}

pub(crate) fn controls_followed(state: &AppState, found: &[Found]) -> Result<(), String> {
    controls_followed_into(&mut *session_taken_now(&state.session)?, &state.plugins, found)
}

pub(crate) fn controls_followed_into(session: &mut Session, plugins: &Mutex<PluginHelpers>, found: &[Found]) -> Result<(), String> {
    let read = lock(plugins, "plugins")?.controls_known();
    told_unless_known(session, controls_for_the_core(read, found));
    Ok(())
}

pub fn controls_set_through(helpers: &mut PluginHelpers, to_set: &ControlsToSet) -> Result<ControlsChanged, String> {
    let set = match (to_set.place, to_set.strip) {
        (PluginPlace::Effect(place), strip) => helpers.set_effect_controls(strip, place, &to_set.settings),
        (PluginPlace::Instrument, StripKey::Track(track)) => helpers.set_controls(track, &to_set.settings),
        (PluginPlace::Instrument, strip) => return Err(format!("{strip} plays no instrument plugin")),
    };
    set.map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) fn plugin_controls(state: tauri::State<'_, AppState>, track: String, place: u32, words: String) -> Result<String, String> {
    let session = session_taken_now(&state.session)?;
    session.plugin_controls(&PluginControlsAsked { track, place, words }).map_err(|refused| refused.to_string())
}

#[cfg(test)]
mod tests {
    use saw_core::{ON_OR_OFF, PluginPlace, StripKey, TrackId};
    use saw_plugin_host::{Found, Parameter, PluginKind};

    use super::{PlaceRead, controls_for_the_core};

    #[test]
    fn the_core_and_the_host_word_on_or_off_alike() {
        assert_eq!(ON_OR_OFF, saw_plugin_host::ON_OR_OFF);
    }

    #[test]
    fn controls_read_reach_the_core_named_as_the_scan_found_the_plugin() {
        let cutoff = Parameter { id: 7, name: "Cutoff".to_string(), value: 1200.0, least: 20.0, most: 20_000.0, unit: "Hz".to_string(), writable: true, logarithmic: true, can_ramp: false, value_names: Vec::new() };
        let read = vec![PlaceRead { strip: StripKey::Track(TrackId(2)), place: PluginPlace::Effect(0), plugin: "au:aufx:Filt:ACME".to_string(), controls: vec![cutoff] }];
        let found = [Found { id: "au:aufx:Filt:ACME".to_string(), name: "Filter".to_string(), maker: "ACME".to_string(), kind: PluginKind::Effect, declared: vec![] }];

        let core = controls_for_the_core(read, &found);

        let told = &core.read[0];
        assert_eq!((told.strip, told.place, told.plugin.as_str(), told.name.as_str()), (StripKey::Track(TrackId(2)), PluginPlace::Effect(0), "au:aufx:Filt:ACME", "Filter"));
        assert_eq!((told.controls[0].id, told.controls[0].name.as_str(), told.controls[0].value), (7, "Cutoff", 1200.0));
    }

    #[test]
    fn a_master_effects_controls_reach_the_core_on_the_master() {
        let read = vec![PlaceRead { strip: StripKey::Master, place: PluginPlace::Effect(0), plugin: "au:aufx:Comp:ACME".to_string(), controls: Vec::new() }];

        let core = controls_for_the_core(read, &[]);

        assert_eq!((core.read[0].strip, core.read[0].place), (StripKey::Master, PluginPlace::Effect(0)));
    }
}
