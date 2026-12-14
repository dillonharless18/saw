use std::collections::BTreeMap;

use saw_core::{Command, Project, Session, Sound, TimeSignature, TrackId, Wave, WaveKind};
use serde_json::{Value, json};

use crate::testing::page_json;
use crate::sound_settings_page::WaveDto;
use crate::{CommandDto, LiveSettingDto, ProjectView, drag_ended, dragged};

struct Band {
    session: Session,
    flute: TrackId,
}

fn a_flute_and_a_kit() -> Band {
    let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    let flute = project.add_track_playing("Flute", Sound::Flute);
    project.add_track_playing("Drums", Sound::DrumKit);
    Band { session: Session::new(project), flute }
}

fn track_view<'a>(view: &'a Value, name: &str) -> &'a Value {
    view["tracks"].as_array().unwrap().iter().find(|t| t["name"] == name).unwrap()
}

fn sound_view<'a>(view: &'a Value, id: &str) -> &'a Value {
    view["sounds"].as_array().unwrap().iter().find(|s| s["id"] == id).unwrap()
}

fn flute_with_breath(breath: f32) -> Value {
    let mut settings = page_json(ProjectView::of(&a_flute_and_a_kit().session))["sounds"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == Sound::Flute.id())
        .unwrap()["defaults"]
        .clone();
    settings["breath"] = json!(breath);
    settings
}

fn edit(band: &mut Band, dto: Value) {
    let command = Command::try_from(serde_json::from_value::<CommandDto>(dto).unwrap()).unwrap();
    band.session.edit(vec![command]).unwrap();
}

fn live(dto: Value) -> LiveSettingDto {
    serde_json::from_value(dto).unwrap()
}

#[test]
fn the_page_sees_each_tracks_sound_settings_and_each_sounds_defaults() {
    let band = a_flute_and_a_kit();

    let view = page_json(ProjectView::of(&band.session));

    let flute = sound_view(&view, Sound::Flute.id());
    assert_eq!(track_view(&view, "Flute")["soundSettings"], flute["defaults"]);
    assert_eq!(flute["defaults"]["wave"], json!({ "type": "fm", "depth": 0.5, "ratio": 1.0 }));
    assert_eq!(flute["defaults"]["attackS"], json!(0.05f32));
    assert_eq!(track_view(&view, "Drums")["soundSettings"], Value::Null);
    assert_eq!(sound_view(&view, Sound::DrumKit.id())["defaults"], Value::Null);
}

#[test]
fn settings_set_by_the_page_are_one_undo_step_and_null_puts_back_the_defaults() {
    let mut band = a_flute_and_a_kit();
    let flute = band.flute.0;

    edit(&mut band, json!({ "type": "setSoundSettings", "trackId": flute, "settings": flute_with_breath(0.25) }));
    let view = page_json(ProjectView::of(&band.session));
    assert_eq!(track_view(&view, "Flute")["soundSettings"]["breath"], json!(0.25f32));

    edit(&mut band, json!({ "type": "setSoundSettings", "trackId": flute, "settings": null }));
    let view = page_json(ProjectView::of(&band.session));
    assert_eq!(track_view(&view, "Flute")["soundSettings"], sound_view(&view, Sound::Flute.id())["defaults"]);
    band.session.undo().unwrap();
    let view = page_json(ProjectView::of(&band.session));
    assert_eq!(track_view(&view, "Flute")["soundSettings"]["breath"], json!(0.25f32));
}

#[test]
fn a_slider_drag_on_the_page_is_heard_as_it_moves_and_is_one_undo_step() {
    let mut band = a_flute_and_a_kit();
    let flute = band.flute.0;

    for breath in [0.1, 0.2, 0.3] {
        let setting = live(json!({ "type": "soundSettings", "trackId": flute, "settings": flute_with_breath(breath) }));
        let mid_drag = page_json(dragged(&mut band.session, setting).unwrap());
        assert_eq!(track_view(&mid_drag, "Flute")["soundSettings"]["breath"], json!(breath));
        assert_eq!(mid_drag["doneSteps"], json!([]), "not yet a step");
    }

    let ended = page_json(drag_ended(&mut band.session));
    assert_eq!(ended["doneSteps"].as_array().map(Vec::len), Some(1), "the drag is one step");
    band.session.undo().unwrap();
    let view = page_json(ProjectView::of(&band.session));
    assert_eq!(track_view(&view, "Flute")["soundSettings"], sound_view(&view, Sound::Flute.id())["defaults"]);
}

#[test]
fn the_ui_tests_stand_in_engine_knows_each_sounds_defaults_as_the_core_has_them() {
    let as_the_page_reads_it = serde_json::to_string(&ProjectView::of(&a_flute_and_a_kit().session)).unwrap();
    let view: Value = serde_json::from_str(&as_the_page_reads_it).unwrap();
    let core = Value::Object(
        view["sounds"].as_array().unwrap().iter().map(|s| (s["id"].as_str().unwrap().to_string(), s["defaults"].clone())).collect(),
    );

    let stand_in: Value = serde_json::from_str(include_str!("../../ui/testing/soundDefaults.json")).unwrap();

    assert_eq!(stand_in, core, "{}", serde_json::to_string_pretty(&core).unwrap());
}

struct RangeEdge {
    sound: Sound,
    path: &'static [&'static str],
}

const fn edge(sound: Sound, path: &'static [&'static str]) -> RangeEdge {
    RangeEdge { sound, path }
}

fn step_into<'a>(value: &'a mut Value, step: &str) -> &'a mut Value {
    match step.parse::<usize>() {
        Ok(place) => &mut value[place],
        Err(_) => &mut value[step],
    }
}

fn settings_of_sound_with(sound: Sound, path: &[&str], value: f64) -> Value {
    let mut settings = sound_view(&page_json(ProjectView::of(&a_flute_and_a_kit().session)), sound.id())["defaults"].clone();
    let at = path.iter().fold(&mut settings, |at, step| step_into(at, step));
    *at = json!(value);
    settings
}

fn takes(edge: &RangeEdge, value: f64) -> bool {
    let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    let track = project.add_track_playing("Track", edge.sound);
    let mut session = Session::new(project);
    let dto = json!({ "type": "setSoundSettings", "trackId": track.0, "settings": settings_of_sound_with(edge.sound, edge.path, value) });
    let command = Command::try_from(serde_json::from_value::<CommandDto>(dto).unwrap()).unwrap();
    session.edit(vec![command]).is_ok()
}

const EDGES: [(&str, &[RangeEdge]); 8] = [
    (
        "share",
        &[
            edge(Sound::Flute, &["gain"]),
            edge(Sound::Flute, &["sustainLevel"]),
            edge(Sound::Flute, &["sineUnder"]),
            edge(Sound::Flute, &["breath"]),
            edge(Sound::Organ, &["wave", "levels", "2"]),
        ],
    ),
    (
        "seconds",
        &[
            edge(Sound::Flute, &["attackS"]),
            edge(Sound::Flute, &["decayS"]),
            edge(Sound::Flute, &["releaseS"]),
            edge(Sound::Flute, &["openingFadesS"]),
        ],
    ),
    ("hertz", &[edge(Sound::Flute, &["settledCutoffHz"]), edge(Sound::Flute, &["openingCutoffHz"])]),
    ("apart", &[edge(Sound::WarmPad, &["wave", "apart"])]),
    ("vibrato", &[edge(Sound::Flute, &["vibratoDepth"])]),
    ("width", &[edge(Sound::Lead, &["wave", "width"])]),
    ("depth", &[edge(Sound::Flute, &["wave", "depth"])]),
    ("ratio", &[edge(Sound::Flute, &["wave", "ratio"])]),
];

#[test]
fn the_windows_slider_ranges_reach_every_value_the_core_takes_and_none_it_refuses() {
    let ranges: Value = serde_json::from_str(include_str!("../../ui/soundSettingRanges.json")).unwrap();
    assert_eq!(ranges.as_object().map(|all| all.len()), Some(EDGES.len()));

    for (range, edges) in EDGES {
        let [low, high] = [0, 1].map(|end| ranges[range][end].as_f64().unwrap());
        for edge in edges {
            assert!(takes(edge, low) && takes(edge, high), "{range} {:?}: the core takes both ends", edge.path);
            assert!(!takes(edge, low - low.abs().max(0.001) * 0.5), "{range} {:?}: below the low end is refused", edge.path);
            assert!(!takes(edge, high * 1.1 + 0.001), "{range} {:?}: above the high end is refused", edge.path);
        }
    }
}

#[test]
fn the_window_starts_a_picked_wave_as_the_core_starts_one_claude_picks() {
    let page: BTreeMap<String, WaveDto> = serde_json::from_str(include_str!("../../ui/soundStartingWaves.json")).unwrap();
    let page_waves: Vec<Wave> = page.into_values().map(Wave::from).collect();

    assert_eq!(page_waves.len(), WaveKind::ALL.len());
    for kind in WaveKind::ALL {
        assert!(page_waves.contains(&kind.starting()), "{} starts as {:?}", kind.word(), kind.starting());
    }
}
