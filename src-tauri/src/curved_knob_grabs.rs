use saw_core::{ControlId, ControlsOf, EffectSlot, PluginRef, HeldIn, Session};

use crate::plugin_helpers::KnobGrabbed;

const A_KNOB_WITH_NO_NAME_READ: &str = "This knob";

fn name_read(read: &ControlsOf, control: u32) -> Option<String> {
    let told = read.knobs_told().into_iter().find(|(knob, _)| knob.id == control).map(|(_, name)| name);
    told.or_else(|| read.controls.iter().find(|knob| knob.id == control).map(|knob| knob.name.clone()))
}

fn effect_grabbed<'s>(session: &'s Session, grabbed: &KnobGrabbed) -> Option<(&'s PluginRef, &'s EffectSlot)> {
    let on = session.project().strip(grabbed.strip)?;
    Some((on.effects.get(grabbed.place)?, on.effect_slots.get(grabbed.place)?))
}

fn name_of_the_knob(session: &Session, grabbed: &KnobGrabbed, plugin: &PluginRef, slot: &EffectSlot) -> String {
    let read = session.plugin_controls_known().of_plugin_held_in(HeldIn::EffectSlot(slot.id), &plugin.id);
    read.and_then(|read| name_read(read, grabbed.control)).unwrap_or_else(|| A_KNOB_WITH_NO_NAME_READ.to_string())
}

fn follows_a_curve(slot: &EffectSlot, grabbed: &KnobGrabbed) -> bool {
    !slot.curve_of(ControlId(grabbed.control)).is_empty()
}

pub fn the_curve_wins_note(session: &Session, grabbed: &KnobGrabbed) -> Option<String> {
    let (plugin, slot) = effect_grabbed(session, grabbed)?;
    follows_a_curve(slot, grabbed).then(|| format!("{} follows its curve: edit or clear the curve to change it", name_of_the_knob(session, grabbed, plugin, slot)))
}

pub fn the_curve_wins_notes(session: &Session, grabbed: &[KnobGrabbed]) -> Vec<String> {
    let noted = grabbed.iter().filter_map(|grab| the_curve_wins_note(session, grab));
    noted.fold(Vec::new(), |mut notes, note| {
        if !notes.contains(&note) {
            notes.push(note);
        }
        notes
    })
}

#[cfg(test)]
mod tests {
    use saw_core::{Automated, Command, ControlsOf, CurveEdit, PluginControl, PluginControls, PluginRef, Project, StripKey, TimeSignature};

    use super::*;

    const LOWPASS: &str = "au:aufx:lpas:ACME";
    const CUTOFF: u32 = 0;
    const RESONANCE: u32 = 1;
    const SLOT_WITH_NO_NAME: u32 = 4;

    fn slot_of_the_effect(session: &Session, strip: StripKey) -> HeldIn {
        HeldIn::EffectSlot(session.project().strip(strip).expect("the strip").effect_slots[0].id)
    }

    fn knob(id: u32, name: &str) -> PluginControl {
        PluginControl { id, name: name.to_string(), unit: String::new(), least: 0.0, most: 1.0, value: 0.0, value_names: Vec::new(), logarithmic: false }
    }

    fn keys_through_a_lowpass_read() -> (Session, StripKey) {
        let mut session = Session::new(Project::empty_with_track_named("Keys", TimeSignature::new(4, 4)));
        let strip = StripKey::Track(session.project().tracks()[0].id);
        session.edit(vec![Command::AddEffect { strip, effect: PluginRef { id: LOWPASS.to_string(), state: vec![1] } }]).expect("the plugin goes on");
        let controls = vec![knob(CUTOFF, "Cutoff"), knob(RESONANCE, "Resonance"), knob(SLOT_WITH_NO_NAME, "Param 4")];
        session.know_plugin_controls(PluginControls { read: vec![ControlsOf { held_in: slot_of_the_effect(&session, strip), plugin: LOWPASS.to_string(), name: "Lowpass".to_string(), controls }] });
        (session, strip)
    }

    fn curved(session: &mut Session, strip: StripKey, control: u32) {
        let effect = session.project().strip(strip).expect("the strip").effect_slots[0].id;
        let of = Automated::Control { strip, effect, control: ControlId(control) };
        session.edit(vec![Command::EditCurve { of, edit: CurveEdit::Add { tick: 0, value: 0.5 } }]).expect("a point");
    }

    fn grabbed(strip: StripKey, control: u32) -> KnobGrabbed {
        KnobGrabbed { strip, place: 0, control }
    }

    #[test]
    fn a_hand_on_a_knob_that_follows_a_curve_is_told_the_curve_wins_and_how_to_change_it() {
        let (mut session, strip) = keys_through_a_lowpass_read();
        curved(&mut session, strip, CUTOFF);

        assert_eq!(the_curve_wins_note(&session, &grabbed(strip, CUTOFF)), Some("Cutoff follows its curve: edit or clear the curve to change it".to_string()));
    }

    #[test]
    fn a_hand_on_a_knob_with_no_curve_or_on_an_effect_no_longer_there_gets_no_note() {
        let (mut session, strip) = keys_through_a_lowpass_read();
        curved(&mut session, strip, CUTOFF);

        assert_eq!(the_curve_wins_note(&session, &grabbed(strip, RESONANCE)), None);
        assert_eq!(the_curve_wins_note(&session, &KnobGrabbed { strip, place: 3, control: CUTOFF }), None);
        assert_eq!(the_curve_wins_note(&session, &grabbed(StripKey::Master, CUTOFF)), None);
    }

    #[test]
    fn a_curved_knob_saw_cannot_name_is_called_as_the_plugin_calls_it_and_one_never_read_this_knob() {
        let (mut session, strip) = keys_through_a_lowpass_read();
        curved(&mut session, strip, SLOT_WITH_NO_NAME);
        assert_eq!(the_curve_wins_note(&session, &grabbed(strip, SLOT_WITH_NO_NAME)), Some("Param 4 follows its curve: edit or clear the curve to change it".to_string()));

        session.know_plugin_controls(PluginControls::default());
        assert_eq!(the_curve_wins_note(&session, &grabbed(strip, SLOT_WITH_NO_NAME)), Some("This knob follows its curve: edit or clear the curve to change it".to_string()));
    }

    #[test]
    fn a_knob_grabbed_again_and_again_in_one_look_is_noted_once_even_with_another_grabbed_between() {
        let (mut session, strip) = keys_through_a_lowpass_read();
        curved(&mut session, strip, CUTOFF);
        curved(&mut session, strip, RESONANCE);

        let notes = the_curve_wins_notes(&session, &[grabbed(strip, CUTOFF), grabbed(strip, RESONANCE), grabbed(strip, CUTOFF), grabbed(strip, SLOT_WITH_NO_NAME)]);

        assert_eq!(notes, vec!["Cutoff follows its curve: edit or clear the curve to change it".to_string(), "Resonance follows its curve: edit or clear the curve to change it".to_string()]);
    }

    #[test]
    fn knobs_read_from_another_plugin_that_stood_in_the_slot_do_not_name_the_knob() {
        let (mut session, strip) = keys_through_a_lowpass_read();
        curved(&mut session, strip, CUTOFF);
        let read_of_another = ControlsOf { held_in: slot_of_the_effect(&session, strip), plugin: "au:aufx:dely:ACME".to_string(), name: "Delay".to_string(), controls: vec![knob(CUTOFF, "Delay Time")] };
        session.know_plugin_controls(PluginControls { read: vec![read_of_another] });

        assert_eq!(the_curve_wins_note(&session, &grabbed(strip, CUTOFF)), Some("This knob follows its curve: edit or clear the curve to change it".to_string()));
    }
}
