use saw_core::{LiveSetting, PluginRef, Project, Session, StripKey};
use serde::Serialize;

use crate::built_in_effects::{as_added, built_in_controls, built_in_row, built_in_with};
use crate::effect_helpers::effects_of;
use crate::view::StripDto;
use crate::{AppState, ProjectView, play_session, session_taken_now};

#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EffectControlView {
    id: u32,
    name: String,
    unit: String,
    least: f32,
    most: f32,
    value: f32,
    rest: f32,
    value_names: Vec<String>,
    row: u32,
}

fn effect_at(project: &Project, strip: StripKey, place: usize) -> Result<&PluginRef, String> {
    effects_of(project, strip).get(place).ok_or_else(|| format!("{strip} has no effect in place {}", place + 1))
}

pub(crate) fn controls_drawn(project: &Project, strip: StripKey, place: usize) -> Result<Vec<EffectControlView>, String> {
    let effect = effect_at(project, strip, place)?;
    let drawn = |plugin: &PluginRef| built_in_controls(plugin).ok_or_else(|| "SAW draws no window for this effect".to_string());
    let at_rest = drawn(&as_added(effect.id.clone()))?;
    Ok(drawn(effect)?
        .into_iter()
        .zip(at_rest)
        .map(|(control, at_rest)| EffectControlView {
            id: control.id,
            row: built_in_row(effect, control.id),
            name: control.name,
            unit: control.unit,
            least: control.least,
            most: control.most,
            value: control.value,
            rest: at_rest.value,
            value_names: control.value_names,
        })
        .collect())
}

pub(crate) fn control_dragged(project: &Project, strip: StripKey, place: usize, control: u32, value: f32) -> Result<LiveSetting, String> {
    let effect = built_in_with(effect_at(project, strip, place)?, &[(control, value)]).map_err(|error| error.to_string())?;
    Ok(LiveSetting::Effect { strip, place, effect })
}

pub(crate) fn effect_control_dragged(session: &mut Session, strip: StripKey, place: usize, control: u32, value: f32) -> Result<ProjectView, String> {
    let setting = control_dragged(session.project(), strip, place, control, value)?;
    session.drag(setting).map_err(|error| error.to_string())?;
    Ok(ProjectView::of(session))
}

#[tauri::command]
pub(crate) fn effect_controls(state: tauri::State<'_, AppState>, of: StripDto, place: usize) -> Result<Vec<EffectControlView>, String> {
    controls_drawn(session_taken_now(&state.session)?.project(), of.into(), place)
}

#[tauri::command]
pub(crate) fn drag_effect_control(state: tauri::State<'_, AppState>, of: StripDto, place: usize, control: u32, value: f32) -> Result<ProjectView, String> {
    let mut session = session_taken_now(&state.session)?;
    let view = effect_control_dragged(&mut session, of.into(), place, control, value);
    drop(play_session(&state, session)?);
    view
}

#[cfg(test)]
mod tests {
    use saw_core::{Command, PluginRef, Project, Session, StripKey, TimeSignature};
    use serde_json::json;

    use super::{controls_drawn, effect_control_dragged};
    use crate::built_in_effects::{CUTOFF, MIX, MODE, RESONANCE, SIZE, WOBBLE_DEPTH, WOBBLE_RATE, WOBBLE_SHAPE};
    use crate::testing::{page_json, saws_filter_at, saws_reverb};

    fn with_saws_reverb_and_another_effect_on_the_master() -> Session {
        let mut session = Session::new(Project::new(120.0, TimeSignature::new(4, 4)));
        let quieter = PluginRef { id: "fake:quieter".to_string(), state: vec![1] };
        session.edit(vec![Command::AddEffect { strip: StripKey::Master, effect: quieter }, Command::AddEffect { strip: StripKey::Master, effect: saws_reverb() }]).expect("the effects go on");
        session
    }

    #[test]
    fn the_window_reads_saws_reverbs_size_and_mix_for_the_page() {
        let session = with_saws_reverb_and_another_effect_on_the_master();

        let controls = page_json(controls_drawn(session.project(), StripKey::Master, 1).expect("SAW draws it"));

        assert_eq!(controls, json!([
            { "id": SIZE, "name": "Size", "unit": "", "least": 0.0, "most": 100.0, "value": 50.0, "rest": 50.0, "valueNames": [], "row": 0 },
            { "id": MIX, "name": "Mix", "unit": "%", "least": 0.0, "most": 100.0, "value": 50.0, "rest": 40.0, "valueNames": [], "row": 0 },
        ]));
    }

    fn with_saws_filter_on_the_master() -> Session {
        let mut session = Session::new(Project::new(120.0, TimeSignature::new(4, 4)));
        session.edit(vec![Command::AddEffect { strip: StripKey::Master, effect: saws_filter_at(2, 30, 400.0) }]).expect("the filter goes on");
        session
    }

    #[test]
    fn the_window_reads_saws_filters_controls_for_the_page_with_the_wobbles_in_a_row_of_their_own() {
        let session = with_saws_filter_on_the_master();

        let controls = page_json(controls_drawn(session.project(), StripKey::Master, 0).expect("SAW draws it"));

        assert_eq!(controls, json!([
            { "id": MODE, "name": "Mode", "unit": "", "least": 0.0, "most": 2.0, "value": 2.0, "rest": 0.0, "valueNames": ["Low-pass", "Band-pass", "High-pass"], "row": 0 },
            { "id": CUTOFF, "name": "Cutoff", "unit": "Hz", "least": 20.0, "most": 20000.0, "value": 400.0, "rest": 20000.0, "valueNames": [], "row": 0 },
            { "id": RESONANCE, "name": "Resonance", "unit": "", "least": 0.0, "most": 100.0, "value": 30.0, "rest": 0.0, "valueNames": [], "row": 0 },
            { "id": WOBBLE_RATE, "name": "Wobble Rate", "unit": "", "least": 0.0, "most": 9.0, "value": 0.0, "rest": 0.0, "valueNames": ["Off", "1/1", "1/2", "1/4", "1/8", "1/16", "1/4T", "1/8T", "1/16T", "1/8."], "row": 1 },
            { "id": WOBBLE_DEPTH, "name": "Wobble Depth", "unit": "", "least": 0.0, "most": 100.0, "value": 50.0, "rest": 50.0, "valueNames": [], "row": 1 },
            { "id": WOBBLE_SHAPE, "name": "Wobble Shape", "unit": "", "least": 0.0, "most": 3.0, "value": 0.0, "rest": 0.0, "valueNames": ["Sine", "Triangle", "Saw down", "Square"], "row": 1 },
        ]));
    }

    #[test]
    fn saws_filters_cutoff_dragged_in_the_window_is_one_undo_step() {
        let mut session = with_saws_filter_on_the_master();
        let before = session.done_step_ids().len();

        for cutoff in [600.0, 1200.0, 2500.0] {
            effect_control_dragged(&mut session, StripKey::Master, 0, CUTOFF, cutoff).expect("the knob moves");
        }
        session.end_drag();

        assert_eq!(session.done_step_ids().len(), before + 1, "the drag is one step");
        assert_eq!(session.project().strip(StripKey::Master).expect("the master").effects[0], saws_filter_at(2, 30, 2500.0));
        session.undo().expect("it undoes");
        assert_eq!(session.project().strip(StripKey::Master).expect("the master").effects[0], saws_filter_at(2, 30, 400.0));
    }

    #[test]
    fn saw_draws_no_window_for_a_plugin_or_an_empty_place() {
        let session = with_saws_reverb_and_another_effect_on_the_master();

        assert_eq!(controls_drawn(session.project(), StripKey::Master, 0), Err("SAW draws no window for this effect".to_string()));
        assert_eq!(controls_drawn(session.project(), StripKey::Master, 2), Err("the master has no effect in place 3".to_string()));
    }

    #[test]
    fn a_knob_dragged_in_the_window_is_heard_as_it_moves_and_is_one_undo_step() {
        let mut session = with_saws_reverb_and_another_effect_on_the_master();
        let before = session.done_step_ids().len();

        for mix in [40.0, 30.0, 20.0] {
            effect_control_dragged(&mut session, StripKey::Master, 1, MIX, mix).expect("the knob moves");
        }
        assert_eq!(session.project().strip(StripKey::Master).expect("the master").effects[1].state, vec![50, 20]);
        assert_eq!(session.done_step_ids().len(), before, "not yet a step");

        session.end_drag();
        assert_eq!(session.done_step_ids().len(), before + 1, "the drag is one step");
        session.undo().expect("it undoes");
        assert_eq!(session.project().strip(StripKey::Master).expect("the master").effects[1].state, Vec::<u8>::new());
    }

    #[test]
    fn a_control_dragged_on_a_plugin_is_refused() {
        let mut session = with_saws_reverb_and_another_effect_on_the_master();

        assert!(effect_control_dragged(&mut session, StripKey::Master, 0, SIZE, 10.0).is_err());
    }
}
