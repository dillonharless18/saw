use saw_core::{ControlId, ControlsOf, EffectSlot, KnobCurve, NotRunning, PluginAt, PluginControl, PluginLabel, PluginRef, HeldIn, PluginsNotRunning, Session, StripKey};
use serde::Serialize;

use crate::built_in_effects::{built_in_controls, built_in_effects};
use crate::plugin_controls::control_for_the_core;
use crate::view::{CurvePointView, StripDto};

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
enum KnobsState {
    Read,
    Missing,
    NotRunning,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EffectKnobsView {
    of: StripDto,
    place: usize,
    slot: u32,
    effect: String,
    state: KnobsState,
    knobs: Vec<KnobView>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KnobView {
    id: u32,
    name: String,
    unit: String,
    least: f32,
    most: f32,
    logarithmic: bool,
    value_names: Vec<String>,
    value: f32,
    offered: bool,
    curve: Vec<CurvePointView>,
}

fn offered_knob(control: &PluginControl, name: String, slot: &EffectSlot) -> KnobView {
    KnobView {
        curve: CurvePointView::all_of(slot.curve_of(ControlId(control.id))),
        id: control.id,
        name,
        unit: control.unit.clone(),
        least: control.least,
        most: control.most,
        logarithmic: control.logarithmic,
        value_names: control.value_names.clone(),
        value: control.value,
        offered: true,
    }
}

fn knob_not_offered(kept: &KnobCurve) -> KnobView {
    KnobView {
        curve: CurvePointView::all_of(&kept.curve),
        id: kept.control.0,
        name: String::new(),
        unit: String::new(),
        least: 0.0,
        most: 1.0,
        logarithmic: false,
        value_names: Vec::new(),
        value: 0.0,
        offered: false,
    }
}

fn saws_own_knobs(effect: &PluginRef, slot: &EffectSlot) -> Option<Vec<KnobView>> {
    let controls = built_in_controls(effect)?;
    Some(controls.iter().map(control_for_the_core).map(|control| offered_knob(&control, control.name.clone(), slot)).collect())
}

fn curved_knob_it_did_not_name(read: &ControlsOf, kept: &KnobCurve, slot: &EffectSlot) -> KnobView {
    read.controls
        .iter()
        .find(|control| control.id == kept.control.0)
        .map_or_else(|| knob_not_offered(kept), |control| offered_knob(control, control.name.clone(), slot))
}

fn knobs_read(read: &ControlsOf, slot: &EffectSlot) -> Vec<KnobView> {
    let told = read.knobs_told();
    let named = |control: ControlId| told.iter().any(|(knob, _)| knob.id == control.0);
    let curved_and_not_named = slot.curves.iter().filter(|kept| !named(kept.control)).map(|kept| curved_knob_it_did_not_name(read, kept, slot));
    told.iter().map(|(control, name)| offered_knob(control, name.clone(), slot)).chain(curved_and_not_named).collect()
}

fn state_of_a_plugin_not_read(not_running: &PluginsNotRunning, strip: StripKey, place: usize) -> Option<KnobsState> {
    match not_running.state_of(PluginAt::Effect(strip, place))? {
        NotRunning::Missing => Some(KnobsState::Missing),
        NotRunning::Late | NotRunning::Stopped => Some(KnobsState::NotRunning),
        NotRunning::Starting => None,
    }
}

fn knobs_of(session: &Session, not_running: &PluginsNotRunning, strip: StripKey, place: usize, effect: &PluginRef, slot: &EffectSlot) -> Option<(KnobsState, Vec<KnobView>)> {
    if let Some(own) = saws_own_knobs(effect, slot) {
        return Some((KnobsState::Read, own));
    }
    match session.plugin_controls_known().of_plugin_held_in(HeldIn::EffectSlot(slot.id), &effect.id) {
        Some(read) => Some((KnobsState::Read, knobs_read(read, slot))),
        None => Some((state_of_a_plugin_not_read(not_running, strip, place)?, slot.curves.iter().map(knob_not_offered).collect())),
    }
}

fn label_of(session: &Session, effect: &PluginRef) -> String {
    let saws_own = built_in_effects().into_iter().find(|found| found.id == effect.id).map(|found| PluginLabel::of(&found.id, &found.name, &found.maker).shown);
    saws_own.or_else(|| session.plugin_label(&effect.id).map(str::to_string)).unwrap_or_else(|| effect.id.clone())
}

fn labels_on_a_strip(session: &Session, effects: &[PluginRef]) -> Vec<String> {
    let labels: Vec<String> = effects.iter().map(|effect| label_of(session, effect)).collect();
    let repeated = |label: &String| labels.iter().filter(|other| *other == label).count() > 1;
    labels
        .iter()
        .enumerate()
        .map(|(place, label)| {
            if repeated(label) {
                format!("{label} {}", place + 1)
            } else {
                label.clone()
            }
        })
        .collect()
}

fn knobs_on(session: &Session, not_running: &PluginsNotRunning, strip: StripKey) -> Vec<EffectKnobsView> {
    let Some(on) = session.project().strip(strip) else {
        return Vec::new();
    };
    let labels = labels_on_a_strip(session, &on.effects);
    on.effects
        .iter()
        .zip(&on.effect_slots)
        .zip(labels)
        .enumerate()
        .filter_map(|(place, ((effect, slot), effect_label))| {
            let (state, knobs) = knobs_of(session, not_running, strip, place, effect, slot)?;
            (!knobs.is_empty()).then(|| EffectKnobsView {
                of: StripDto::of(strip),
                place,
                slot: slot.id.0,
                effect: effect_label,
                state,
                knobs,
            })
        })
        .collect()
}

pub fn effect_knobs_of(session: &Session) -> Vec<EffectKnobsView> {
    let not_running = session.plugins_not_running_where_they_stand();
    session
        .project()
        .strip_keys()
        .flat_map(|strip| knobs_on(session, &not_running, strip))
        .collect()
}

#[cfg(test)]
mod tests {
    use saw_core::{
        Automated, AutomationPoint, Command, ControlId, ControlsOf, CurveEdit, NotRunning, ON_OR_OFF,
        PluginAt, PluginControl, PluginControls, PluginLabel, PluginRef, HeldIn, PluginsNotRunning,
        Project, Session, StripKey, TimeSignature, TrackId,
    };
    use serde_json::json;

    use super::effect_knobs_of;
    use crate::built_in_effects::{CUTOFF, SIZE};
    use crate::testing::{page_json, saws_filter_at, saws_reverb};

    fn a_project() -> Session {
        Session::new(Project::empty_with_track_named(
            "Keys",
            TimeSignature::new(4, 4),
        ))
    }

    fn first_track(session: &Session) -> TrackId {
        session.project().tracks()[0].id
    }

    fn slot_of(session: &Session, strip: StripKey, place: usize) -> u32 {
        session
            .project()
            .strip(strip)
            .expect("the strip")
            .effect_slots[place]
            .id
            .0
    }

    fn held_in(session: &Session, strip: StripKey, place: usize) -> HeldIn {
        HeldIn::EffectSlot(saw_core::EffectSlotId(slot_of(session, strip, place)))
    }

    #[test]
    fn saws_filter_on_a_track_lists_its_six_knobs_with_their_ranges_and_values() {
        let mut session = a_project();
        let track = StripKey::Track(first_track(&session));
        session
            .edit(vec![Command::AddEffect {
                strip: track,
                effect: saws_filter_at(0, 0, 400.0),
            }])
            .expect("it goes on");

        let listed = page_json(effect_knobs_of(&session));

        let slot = slot_of(&session, track, 0);
        assert_eq!(
            listed[0]["of"],
            json!({ "strip": "track", "track": first_track(&session).0 })
        );
        assert_eq!(listed[0]["place"], json!(0));
        assert_eq!(listed[0]["slot"], json!(slot));
        assert_eq!(listed[0]["effect"], json!("Filter (SAW)"));
        let names: Vec<&str> = listed[0]["knobs"]
            .as_array()
            .expect("knobs")
            .iter()
            .map(|knob| knob["name"].as_str().expect("a name"))
            .collect();
        assert_eq!(
            names,
            [
                "Mode",
                "Cutoff",
                "Resonance",
                "Wobble Rate",
                "Wobble Depth",
                "Wobble Shape"
            ]
        );
        assert_eq!(
            listed[0]["knobs"][1],
            json!({ "id": CUTOFF, "name": "Cutoff", "unit": "Hz", "least": 20.0, "most": 20000.0, "logarithmic": true, "valueNames": [], "value": 400.0, "offered": true, "curve": [] })
        );
        assert_eq!(
            listed[0]["knobs"][0]["valueNames"],
            json!(["Low-pass", "Band-pass", "High-pass"])
        );
    }

    #[test]
    fn a_knobs_curve_is_carried_with_it() {
        let mut session = a_project();
        let track = StripKey::Track(first_track(&session));
        session
            .edit(vec![Command::AddEffect {
                strip: track,
                effect: saws_filter_at(0, 0, 400.0),
            }])
            .expect("it goes on");
        let of = Automated::Control {
            strip: track,
            effect: session
                .project()
                .strip(track)
                .expect("the track")
                .effect_slots[0]
                .id,
            control: ControlId(CUTOFF),
        };
        session
            .edit(vec![Command::EditCurve {
                of,
                edit: CurveEdit::Write {
                    points: vec![
                        AutomationPoint {
                            bend: 0.5,
                            ..AutomationPoint::straight(0, 0.25)
                        },
                        AutomationPoint::straight(3_840, 1.0),
                    ],
                },
            }])
            .expect("the curve is drawn");

        let listed = page_json(effect_knobs_of(&session));

        assert_eq!(
            listed[0]["knobs"][1]["curve"],
            json!([{ "tick": 0, "value": 0.25, "bend": 0.5 }, { "tick": 3840, "value": 1.0 }])
        );
        assert_eq!(listed[0]["knobs"][0]["curve"], json!([]));
    }

    #[test]
    fn effects_on_buses_and_the_master_are_listed_after_the_tracks_and_a_plugin_not_read_with_no_curves_lists_nothing()
    {
        let mut session = a_project();
        session
            .edit(vec![Command::AddBus {
                name: "Room".to_string(),
            }])
            .expect("a bus");
        let room = session.project().buses()[0].id;
        let plugin = PluginRef {
            id: "acme:delay".to_string(),
            state: vec![1],
        };
        session
            .edit(vec![
                Command::AddEffect {
                    strip: StripKey::Master,
                    effect: saws_filter_at(0, 0, 20_000.0),
                },
                Command::AddEffect {
                    strip: StripKey::Bus(room),
                    effect: plugin,
                },
                Command::AddEffect {
                    strip: StripKey::Bus(room),
                    effect: saws_reverb(),
                },
            ])
            .expect("the effects go on");

        let listed = page_json(effect_knobs_of(&session));

        assert_eq!(listed.as_array().expect("a list").len(), 2);
        assert_eq!(listed[0]["of"], json!({ "strip": "bus", "bus": room.0 }));
        assert_eq!(listed[0]["place"], json!(1));
        assert_eq!(listed[0]["effect"], json!("Reverb (SAW)"));
        assert_eq!(listed[0]["knobs"][0]["id"], json!(SIZE));
        assert_eq!(listed[1]["of"], json!({ "strip": "master" }));
        assert_eq!(listed[1]["effect"], json!("Filter (SAW)"));
    }

    #[test]
    fn two_effects_of_one_name_on_a_strip_are_told_apart_by_their_place() {
        let mut session = a_project();
        session
            .edit(vec![
                Command::AddEffect {
                    strip: StripKey::Master,
                    effect: saws_reverb(),
                },
                Command::AddEffect {
                    strip: StripKey::Master,
                    effect: saws_reverb(),
                },
            ])
            .expect("both go on");

        let listed = page_json(effect_knobs_of(&session));

        assert_eq!(listed[0]["effect"], json!("Reverb (SAW) 1"));
        assert_eq!(listed[1]["effect"], json!("Reverb (SAW) 2"));
    }

    #[test]
    fn removing_an_effect_takes_its_knobs_and_undo_brings_them_back_with_their_curves() {
        let mut session = a_project();
        let track = StripKey::Track(first_track(&session));
        session
            .edit(vec![Command::AddEffect {
                strip: track,
                effect: saws_filter_at(0, 0, 400.0),
            }])
            .expect("it goes on");
        let slot = session
            .project()
            .strip(track)
            .expect("the track")
            .effect_slots[0]
            .id;
        let of = Automated::Control {
            strip: track,
            effect: slot,
            control: ControlId(CUTOFF),
        };
        session
            .edit(vec![Command::EditCurve {
                of,
                edit: CurveEdit::Add {
                    tick: 0,
                    value: 0.5,
                },
            }])
            .expect("a point");
        let before = page_json(effect_knobs_of(&session));

        session
            .edit(vec![Command::RemoveEffect {
                strip: track,
                place: 0,
            }])
            .expect("it comes off");
        assert_eq!(page_json(effect_knobs_of(&session)), json!([]));

        session.undo().expect("it undoes");
        assert_eq!(page_json(effect_knobs_of(&session)), before);
        assert_eq!(before[0]["slot"], json!(slot.0));
    }

    const LOWPASS: &str = "au:aufx:lpas:ACME";
    const LOWPASS_CUTOFF: u32 = 0;
    const LOWPASS_RESONANCE: u32 = 1;
    const A_KNOB_ACME_TOOK_AWAY: u32 = 9;
    const GAIN_OF_THE_LEFT: u32 = 2;
    const GAIN_OF_THE_RIGHT: u32 = 3;
    const SLOT_WITH_NO_NAME: u32 = 4;
    const BYPASS: u32 = 5;

    fn knob(id: u32, name: &str, (least, most): (f32, f32), unit: &str) -> PluginControl {
        PluginControl {
            id,
            name: name.to_string(),
            unit: unit.to_string(),
            least,
            most,
            value: least,
            value_names: Vec::new(),
            logarithmic: false,
        }
    }

    fn lowpass_knobs() -> Vec<PluginControl> {
        vec![
            PluginControl {
                logarithmic: true,
                value: 1_200.0,
                ..knob(LOWPASS_CUTOFF, "Cutoff", (10.0, 21_800.0), "Hz")
            },
            knob(LOWPASS_RESONANCE, "Resonance", (-20.0, 40.0), "dB"),
            knob(GAIN_OF_THE_LEFT, "Gain", (0.0, 1.0), ""),
            knob(GAIN_OF_THE_RIGHT, "Gain", (0.0, 1.0), ""),
            knob(SLOT_WITH_NO_NAME, "Param 4", (0.0, 1.0), ""),
            knob(BYPASS, "Bypass", (0.0, 1.0), ON_OR_OFF),
        ]
    }

    fn keys_through_a_lowpass() -> (Session, StripKey) {
        let mut session = a_project();
        let track = StripKey::Track(first_track(&session));
        session
            .edit(vec![Command::AddEffect {
                strip: track,
                effect: PluginRef {
                    id: LOWPASS.to_string(),
                    state: vec![1],
                },
            }])
            .expect("the plugin goes on");
        (session, track)
    }

    fn its_knobs_read(session: &mut Session, strip: StripKey, controls: Vec<PluginControl>) {
        session.know_plugin_controls(PluginControls {
            read: vec![ControlsOf {
                held_in: held_in(session, strip, 0),
                plugin: LOWPASS.to_string(),
                name: "Lowpass".to_string(),
                controls,
            }],
        });
    }

    #[test]
    fn a_plugin_moved_to_another_strip_keeps_its_knobs_listed_there() {
        let (mut session, track) = keys_through_a_lowpass();
        its_knobs_read(&mut session, track, lowpass_knobs());
        let names_listed = |session: &Session| names_and_whether_offered(&page_json(effect_knobs_of(session))[0]);
        let on_the_track = names_listed(&session);

        session
            .edit(vec![Command::MoveEffect { strip: track, place: 0, to_strip: StripKey::Master, to_place: 0 }])
            .expect("the plugin moves to the master");

        let listed = page_json(effect_knobs_of(&session));
        assert_eq!(listed[0]["of"], json!({ "strip": "master" }));
        assert_eq!(names_listed(&session), on_the_track);
    }

    #[test]
    fn a_plugin_put_where_another_of_its_kind_stood_lists_no_knobs_until_its_own_are_read() {
        let (mut session, track) = keys_through_a_lowpass();
        its_knobs_read(&mut session, track, lowpass_knobs());
        let another = PluginRef { id: LOWPASS.to_string(), state: vec![1] };

        session
            .edit(vec![Command::RemoveEffect { strip: track, place: 0 }, Command::AddEffect { strip: track, effect: another }])
            .expect("the plugin is removed and another of its kind put there");

        assert_eq!(page_json(effect_knobs_of(&session)), json!([]));
    }

    fn a_point_on(session: &mut Session, strip: StripKey, control: u32) {
        let of = Automated::Control {
            strip,
            effect: session.project().strip(strip).expect("the strip").effect_slots[0].id,
            control: ControlId(control),
        };
        session
            .edit(vec![Command::EditCurve {
                of,
                edit: CurveEdit::Add {
                    tick: 0,
                    value: 0.5,
                },
            }])
            .expect("a point");
    }

    fn names_and_whether_offered(listed: &serde_json::Value) -> Vec<(String, bool)> {
        listed["knobs"]
            .as_array()
            .expect("knobs")
            .iter()
            .map(|knob| {
                (
                    knob["name"].as_str().expect("a name").to_string(),
                    knob["offered"].as_bool().expect("offered or not"),
                )
            })
            .collect()
    }

    fn named(names: &[&str]) -> Vec<(String, bool)> {
        names.iter().map(|name| (name.to_string(), true)).collect()
    }

    #[test]
    fn a_plugin_whose_knobs_are_read_lists_those_saw_can_name_as_plugin_controls_names_them() {
        let (mut session, track) = keys_through_a_lowpass();
        its_knobs_read(&mut session, track, lowpass_knobs());
        session.know_plugin_labels(vec![PluginLabel::of(LOWPASS, "Lowpass", "ACME")]);

        let listed = page_json(effect_knobs_of(&session));

        assert_eq!(listed[0]["effect"], json!("Lowpass (ACME)"));
        assert_eq!(listed[0]["state"], json!("read"));
        assert_eq!(
            names_and_whether_offered(&listed[0]),
            named(&["Cutoff", "Resonance", "Gain 1", "Gain 2", "Bypass"])
        );
        assert_eq!(
            listed[0]["knobs"][0],
            json!({ "id": LOWPASS_CUTOFF, "name": "Cutoff", "unit": "Hz", "least": 10.0, "most": 21800.0, "logarithmic": true, "valueNames": [], "value": 1200.0, "offered": true, "curve": [] })
        );
        let bypass = listed[0]["knobs"]
            .as_array()
            .expect("knobs")
            .iter()
            .find(|knob| knob["id"] == json!(BYPASS))
            .expect("the bypass");
        assert_eq!(bypass["unit"], json!(ON_OR_OFF));
    }

    #[test]
    fn a_plugin_the_scan_does_not_know_is_labelled_by_its_id() {
        let (mut session, track) = keys_through_a_lowpass();
        its_knobs_read(&mut session, track, lowpass_knobs());

        let listed = page_json(effect_knobs_of(&session));

        assert_eq!(listed[0]["effect"], json!(LOWPASS));
    }

    #[test]
    fn a_curve_on_a_knob_the_plugin_reports_but_saw_cannot_name_is_listed_under_the_plugins_own_name() {
        let (mut session, track) = keys_through_a_lowpass();
        its_knobs_read(&mut session, track, lowpass_knobs());
        a_point_on(&mut session, track, SLOT_WITH_NO_NAME);

        let listed = page_json(effect_knobs_of(&session));

        assert_eq!(
            names_and_whether_offered(&listed[0]).last(),
            Some(&("Param 4".to_string(), true))
        );
    }

    #[test]
    fn a_curve_on_a_knob_the_plugin_no_longer_reports_is_listed_as_not_offered_with_its_curve() {
        let (mut session, track) = keys_through_a_lowpass();
        its_knobs_read(&mut session, track, lowpass_knobs());
        a_point_on(&mut session, track, A_KNOB_ACME_TOOK_AWAY);

        let listed = page_json(effect_knobs_of(&session));

        assert_eq!(listed[0]["state"], json!("read"));
        let gone = listed[0]["knobs"]
            .as_array()
            .expect("knobs")
            .last()
            .expect("the knob taken away");
        assert_eq!(
            *gone,
            json!({ "id": A_KNOB_ACME_TOOK_AWAY, "name": "", "unit": "", "least": 0.0, "most": 1.0, "logarithmic": false, "valueNames": [], "value": 0.0, "offered": false, "curve": [{ "tick": 0, "value": 0.5 }] })
        );
    }

    fn not_running(strip: StripKey, state: NotRunning) -> PluginsNotRunning {
        [(PluginAt::Effect(strip, 0), state)].into_iter().collect()
    }

    #[test]
    fn a_missing_plugin_lists_only_its_curves_each_not_offered_and_says_it_is_missing() {
        let (mut session, track) = keys_through_a_lowpass();
        a_point_on(&mut session, track, LOWPASS_CUTOFF);
        a_point_on(&mut session, track, LOWPASS_RESONANCE);
        session.know_plugins_not_running(not_running(track, NotRunning::Missing));

        let listed = page_json(effect_knobs_of(&session));

        assert_eq!(listed[0]["state"], json!("missing"));
        assert_eq!(
            names_and_whether_offered(&listed[0]),
            vec![(String::new(), false), (String::new(), false)]
        );
        assert_eq!(
            listed[0]["knobs"][1]["curve"],
            json!([{ "tick": 0, "value": 0.5 }])
        );
    }

    #[test]
    fn a_plugin_that_did_not_start_or_stopped_lists_its_curves_as_not_running() {
        for state in [NotRunning::Late, NotRunning::Stopped] {
            let (mut session, track) = keys_through_a_lowpass();
            a_point_on(&mut session, track, LOWPASS_CUTOFF);
            session.know_plugins_not_running(not_running(track, state));

            let listed = page_json(effect_knobs_of(&session));

            assert_eq!(listed[0]["state"], json!("notRunning"), "{state:?}");
        }
    }

    #[test]
    fn a_plugin_still_starting_or_not_read_yet_lists_nothing_and_neither_does_a_missing_one_with_no_curves() {
        let (mut starting, track) = keys_through_a_lowpass();
        a_point_on(&mut starting, track, LOWPASS_CUTOFF);
        assert_eq!(page_json(effect_knobs_of(&starting)), json!([]));
        starting.know_plugins_not_running(not_running(track, NotRunning::Starting));
        assert_eq!(page_json(effect_knobs_of(&starting)), json!([]));

        let (mut missing, track) = keys_through_a_lowpass();
        missing.know_plugins_not_running(not_running(track, NotRunning::Missing));
        assert_eq!(page_json(effect_knobs_of(&missing)), json!([]));
    }

    fn a_reverb_above_a_lowpass_with_a_curve_that_is(state: NotRunning) -> (Session, StripKey) {
        let mut session = a_project();
        let track = StripKey::Track(first_track(&session));
        let lowpass = PluginRef { id: LOWPASS.to_string(), state: vec![1] };
        session
            .edit(vec![Command::AddEffect { strip: track, effect: saws_reverb() }, Command::AddEffect { strip: track, effect: lowpass }])
            .expect("the reverb and the plugin go on");
        let slot = saw_core::EffectSlotId(slot_of(&session, track, 1));
        let of = Automated::Control { strip: track, effect: slot, control: ControlId(LOWPASS_CUTOFF) };
        session.edit(vec![Command::EditCurve { of, edit: CurveEdit::Add { tick: 0, value: 0.5 } }]).expect("a point");
        session.know_plugins_not_running(PluginsNotRunning::told_with_slots([(PluginAt::Effect(track, 1), Some(slot), state)]));
        (session, track)
    }

    fn place_and_state_of_the_greyed_lowpass(session: &Session) -> (serde_json::Value, serde_json::Value) {
        let listed = page_json(effect_knobs_of(session));
        let lowpass = listed.as_array().expect("the list").iter().find(|knobs| knobs["state"] != json!("read")).expect("the lowpass is listed greyed").clone();
        (lowpass["place"].clone(), lowpass["state"].clone())
    }

    #[test]
    fn a_missing_or_stopped_plugins_greyed_lane_stays_at_its_new_place_when_the_effect_above_it_is_removed_or_it_is_moved_above_it() {
        for (state, shown) in [(NotRunning::Missing, "missing"), (NotRunning::Stopped, "notRunning")] {
            let (mut removed, track) = a_reverb_above_a_lowpass_with_a_curve_that_is(state);
            assert_eq!(place_and_state_of_the_greyed_lowpass(&removed), (json!(1), json!(shown)));
            removed.edit(vec![Command::RemoveEffect { strip: track, place: 0 }]).expect("the reverb is removed");
            assert_eq!(place_and_state_of_the_greyed_lowpass(&removed), (json!(0), json!(shown)), "{state:?} after the reverb is removed");

            let (mut moved, track) = a_reverb_above_a_lowpass_with_a_curve_that_is(state);
            moved.edit(vec![Command::MoveEffect { strip: track, place: 1, to_strip: track, to_place: 0 }]).expect("the plugin moves above the reverb");
            assert_eq!(place_and_state_of_the_greyed_lowpass(&moved), (json!(0), json!(shown)), "{state:?} after it moves above the reverb");

            let (mut to_the_master, track) = a_reverb_above_a_lowpass_with_a_curve_that_is(state);
            to_the_master.edit(vec![Command::MoveEffect { strip: track, place: 1, to_strip: StripKey::Master, to_place: 0 }]).expect("the plugin moves to the master");
            let listed = page_json(effect_knobs_of(&to_the_master));
            assert_eq!((listed[1]["of"].clone(), listed[1]["place"].clone(), listed[1]["state"].clone()), (json!({ "strip": "master" }), json!(0), json!(shown)), "{state:?} after it moves to the master");
        }
    }

    const TRACKS_OF_A_BIG_PROJECT: usize = 30;

    struct PluginsOnEachTrack {
        plugins: usize,
        knobs_of_each: u32,
    }

    const TWO_ORDINARY_PLUGINS: PluginsOnEachTrack = PluginsOnEachTrack { plugins: 2, knobs_of_each: 40 };
    const ONE_HUGE_PLUGIN: PluginsOnEachTrack = PluginsOnEachTrack { plugins: 1, knobs_of_each: 300 };

    fn a_big_project_through(on_each: &PluginsOnEachTrack) -> Session {
        let mut project = Project::empty_with_track_named("Track 1", TimeSignature::new(4, 4));
        for number in 1..TRACKS_OF_A_BIG_PROJECT {
            project.add_track_playing(&format!("Track {}", number + 1), saw_core::Sound::Synth);
        }
        let mut session = Session::new(project);
        let strips: Vec<StripKey> = session.project().tracks().iter().map(|track| StripKey::Track(track.id)).collect();
        let places: Vec<(StripKey, usize)> = strips.iter().flat_map(|&strip| (0..on_each.plugins).map(move |place| (strip, place))).collect();
        let plugin = || PluginRef { id: LOWPASS.to_string(), state: vec![1] };
        session
            .edit(places.iter().map(|&(strip, _)| Command::AddEffect { strip, effect: plugin() }).collect())
            .expect("the plugins go on every track");
        let knobs = || (0..on_each.knobs_of_each).map(|id| knob(id, &format!("Band {id} Frequency"), (10.0, 20_000.0), "Hz")).collect();
        session.know_plugin_controls(PluginControls {
            read: places
                .iter()
                .map(|&(strip, place)| ControlsOf { held_in: held_in(&session, strip, place), plugin: LOWPASS.to_string(), name: "Lowpass".to_string(), controls: knobs() })
                .collect(),
        });
        session
    }

    #[test]
    #[ignore = "a measurement: run it alone with --run-ignored only and read what it prints"]
    fn what_listing_the_knobs_of_a_big_project_costs() {
        for on_each in [TWO_ORDINARY_PLUGINS, ONE_HUGE_PLUGIN] {
            let session = a_big_project_through(&on_each);

            let began = std::time::Instant::now();
            let listed = serde_json::to_string(&effect_knobs_of(&session)).expect("the list as the page gets it");
            let took = began.elapsed();

            println!(
                "{TRACKS_OF_A_BIG_PROJECT} tracks each through {} plugins of {} knobs: {} kB for the page, built in {took:?}",
                on_each.plugins,
                on_each.knobs_of_each,
                listed.len() / 1000
            );
        }
    }
}
