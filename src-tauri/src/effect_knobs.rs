use saw_core::{ControlId, EffectSlot, PluginRef, Project, StripKey};
use saw_plugin_host::Parameter;
use serde::Serialize;

use crate::built_in_effects::{built_in_controls, built_in_effects};
use crate::view::{CurvePointView, StripDto};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EffectKnobsView {
    of: StripDto,
    place: usize,
    slot: u32,
    effect: String,
    knobs: Vec<KnobView>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct KnobView {
    id: u32,
    name: String,
    unit: String,
    least: f32,
    most: f32,
    logarithmic: bool,
    value_names: Vec<String>,
    value: f32,
    curve: Vec<CurvePointView>,
}

fn knob_of(control: Parameter, slot: &EffectSlot) -> KnobView {
    KnobView {
        curve: CurvePointView::all_of(slot.curve_of(ControlId(control.id))),
        id: control.id,
        name: control.name,
        unit: control.unit,
        least: control.least,
        most: control.most,
        logarithmic: control.logarithmic,
        value_names: control.value_names,
        value: control.value,
    }
}

fn label_of(effect: &PluginRef) -> String {
    built_in_effects()
        .into_iter()
        .find(|found| found.id == effect.id)
        .map_or_else(
            || effect.id.clone(),
            |found| format!("{} ({})", found.name, found.maker),
        )
}

fn labels_on_a_strip(effects: &[PluginRef]) -> Vec<String> {
    let labels: Vec<String> = effects.iter().map(label_of).collect();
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

fn knobs_on(project: &Project, strip: StripKey) -> Vec<EffectKnobsView> {
    let Some(on) = project.strip(strip) else {
        return Vec::new();
    };
    let labels = labels_on_a_strip(&on.effects);
    on.effects
        .iter()
        .zip(&on.effect_slots)
        .zip(labels)
        .enumerate()
        .filter_map(|(place, ((effect, slot), effect_label))| {
            let controls = built_in_controls(effect)?;
            Some(EffectKnobsView {
                of: StripDto::of(strip),
                place,
                slot: slot.id.0,
                effect: effect_label,
                knobs: controls
                    .into_iter()
                    .map(|control| knob_of(control, slot))
                    .collect(),
            })
        })
        .collect()
}

fn strip_keys(project: &Project) -> impl Iterator<Item = StripKey> + '_ {
    let tracks = project
        .tracks()
        .iter()
        .map(|track| StripKey::Track(track.id));
    let buses = project.buses().iter().map(|bus| StripKey::Bus(bus.id));
    tracks.chain(buses).chain([StripKey::Master])
}

pub(crate) fn effect_knobs_of(project: &Project) -> Vec<EffectKnobsView> {
    strip_keys(project)
        .flat_map(|strip| knobs_on(project, strip))
        .collect()
}

#[cfg(test)]
mod tests {
    use saw_core::{
        Automated, AutomationPoint, Command, ControlId, CurveEdit, PluginRef, Project, Session,
        StripKey, TimeSignature, TrackId,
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

        let listed = page_json(effect_knobs_of(session.project()));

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
            json!({ "id": CUTOFF, "name": "Cutoff", "unit": "Hz", "least": 20.0, "most": 20000.0, "logarithmic": true, "valueNames": [], "value": 400.0, "curve": [] })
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

        let listed = page_json(effect_knobs_of(session.project()));

        assert_eq!(
            listed[0]["knobs"][1]["curve"],
            json!([{ "tick": 0, "value": 0.25, "bend": 0.5 }, { "tick": 3840, "value": 1.0 }])
        );
        assert_eq!(listed[0]["knobs"][0]["curve"], json!([]));
    }

    #[test]
    fn effects_on_buses_and_the_master_are_listed_after_the_tracks_and_a_plugin_lists_nothing_yet()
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

        let listed = page_json(effect_knobs_of(session.project()));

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

        let listed = page_json(effect_knobs_of(session.project()));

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
        let before = page_json(effect_knobs_of(session.project()));

        session
            .edit(vec![Command::RemoveEffect {
                strip: track,
                place: 0,
            }])
            .expect("it comes off");
        assert_eq!(page_json(effect_knobs_of(session.project())), json!([]));

        session.undo().expect("it undoes");
        assert_eq!(page_json(effect_knobs_of(session.project())), before);
        assert_eq!(before[0]["slot"], json!(slot.0));
    }
}
