use saw_core::{Automated, Command, Curve, CurveEdit, Project, TimeSignature, TrackId};
use serde_json::{Value, json};

const SYNTH: usize = 0;
const BAR: u64 = 3840;

fn a_project() -> (Project, TrackId) {
    let project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    let synth = project.tracks()[SYNTH].id;
    (project, synth)
}

fn with_points(mut project: Project, of: Automated, points: &[(u64, f32)]) -> Project {
    for &(tick, value) in points {
        project.apply(Command::EditCurve { of, edit: CurveEdit::Add { tick, value } }).unwrap();
    }
    project
}

fn saved(project: &Project) -> Value {
    serde_json::from_str(&project.to_file_text()).unwrap()
}

fn reopened(project: &Project) -> Project {
    Project::from_file_text(&project.to_file_text()).unwrap()
}

fn refusal(file: &Value) -> String {
    Project::from_file_text(&file.to_string()).unwrap_err().to_string()
}

#[test]
fn every_curve_is_saved_as_its_points_and_comes_back_the_same() {
    let (project, synth) = a_project();
    let project = with_points(project, Automated::Volume(synth), &[(0, 0.0), (BAR, 0.8)]);
    let project = with_points(project, Automated::Pan(synth), &[(BAR, -30.0)]);
    let project = with_points(project, Automated::ReverbSend(synth), &[(2 * BAR, 55.5)]);
    let project = with_points(project, Automated::MasterVolume, &[(0, 100.0), (4 * BAR, 0.0)]);

    let file = saved(&project);

    assert_eq!(file["tracks"][SYNTH]["volume_curve"], json!([{ "tick": 0, "value": 0.0 }, { "tick": BAR, "value": 0.8 }]));
    assert_eq!(file["tracks"][SYNTH]["pan_curve"], json!([{ "tick": BAR, "value": -30.0 }]));
    assert_eq!(file["tracks"][SYNTH]["reverb_send_curve"], json!([{ "tick": 2 * BAR, "value": 55.5 }]));
    assert_eq!(file["master_volume_curve"], json!([{ "tick": 0, "value": 100.0 }, { "tick": 4 * BAR, "value": 0.0 }]));
    assert_eq!(reopened(&project), project);
}

#[test]
fn a_curve_with_no_points_is_left_out_of_the_file() {
    let (project, _) = a_project();

    let file = saved(&project);

    assert!(file.get("master_volume_curve").is_none(), "{file}");
    for curve in ["volume_curve", "pan_curve", "reverb_send_curve"] {
        assert!(file["tracks"][SYNTH].get(curve).is_none(), "{curve}");
    }
}

#[test]
fn a_file_from_before_automation_opens_with_no_curves() {
    let opened = Project::from_file_text(include_str!("../fixtures/project-version-5.json")).unwrap();

    assert_eq!(opened.curve(Automated::MasterVolume), Some(&Curve::EMPTY));
    for track in opened.tracks() {
        for of in [Automated::Volume(track.id), Automated::Pan(track.id), Automated::ReverbSend(track.id)] {
            assert_eq!(opened.curve(of), Some(&Curve::EMPTY), "{} {of:?}", track.name);
        }
    }
}

#[test]
fn a_damaged_curve_is_refused_saying_which_curve_and_what_is_wrong() {
    type Damage = fn(&mut Value);
    let cases: Vec<(&str, Damage, &str)> = vec![
        (
            "out of order",
            |f| f["tracks"][SYNTH]["volume_curve"] = json!([{ "tick": 960, "value": 0.5 }, { "tick": 0, "value": 0.5 }]),
            "the volume curve of track \"Synth\": the point at tick 0 is before the one before it",
        ),
        (
            "three at one tick",
            |f| f["tracks"][SYNTH]["pan_curve"] = json!([{ "tick": 960, "value": 0.0 }, { "tick": 960, "value": 10.0 }, { "tick": 960, "value": 20.0 }]),
            "the pan curve of track \"Synth\": tick 960 already holds two points, the most one moment can hold",
        ),
        (
            "out of range",
            |f| f["tracks"][SYNTH]["reverb_send_curve"] = json!([{ "tick": 0, "value": 101.0 }]),
            "the reverb send curve of track \"Synth\": the point at tick 0 is not from 0 to 100",
        ),
        (
            "master out of range",
            |f| f["master_volume_curve"] = json!([{ "tick": 0, "value": -1.0 }]),
            "the master volume curve: the point at tick 0 is not from 0 to 100",
        ),
        (
            "past reach",
            |f| f["master_volume_curve"] = json!([{ "tick": 1u64 << 41, "value": 1.0 }]),
            "the master volume curve: tick 2199023255552 is past the last tick a point can be at, 1099511627776",
        ),
    ];
    let (project, _) = a_project();
    for (name, damage, expected) in cases {
        let mut file = saved(&project);
        damage(&mut file);
        assert_eq!(refusal(&file), format!("it is damaged: {expected}"), "{name}");
    }
}
