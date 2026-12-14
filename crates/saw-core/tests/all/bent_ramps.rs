use crate::common;

use common::refused_changing_nothing;
use saw_core::{Automated, AutomationPoint, Command, Curve, CurveEdit, Project, Session, TimeSignature, Which};
use serde_json::{Value, json};

const BAR: u64 = 3840;
const MASTER: Automated = Automated::MasterVolume;
const NEAR: f32 = 0.01;

fn add(tick: u64, value: f32) -> Command {
    Command::EditCurve { of: MASTER, edit: CurveEdit::Add { tick, value } }
}

fn bend(tick: u64, which: Which, bend: f32) -> Command {
    Command::EditCurve { of: MASTER, edit: CurveEdit::Bend { tick, which, bend } }
}

fn moved(from_tick: u64, tick: u64, value: f32) -> Command {
    Command::EditCurve { of: MASTER, edit: CurveEdit::Move { from_tick, from_which: Which::First, tick, value } }
}

fn a_session(commands: Vec<Command>) -> Session {
    let mut session = Session::new(Project::empty_with_track_named("Synth", TimeSignature::new(4, 4)));
    for command in commands {
        session.edit(vec![command]).unwrap();
    }
    session
}

fn a_ramp_bent(from: f32, to: f32, bent: f32) -> Session {
    a_session(vec![add(0, from), add(BAR, to), bend(0, Which::First, bent)])
}

fn curve(session: &Session) -> &Curve {
    session.project().curve(MASTER).unwrap()
}

fn values_along(session: &Session) -> [f32; 3] {
    [BAR / 4, BAR / 2, 3 * BAR / 4].map(|tick| curve(session).value_at(tick).unwrap())
}

fn bends(session: &Session) -> Vec<(u64, f32)> {
    curve(session).points().iter().map(|point| (point.tick, point.bend)).collect()
}

fn assert_near(found: [f32; 3], wanted: [f32; 3]) {
    assert!(found.iter().zip(wanted).all(|(found, wanted)| (found - wanted).abs() < NEAR), "{found:?} is not near {wanted:?}");
}

#[test]
fn a_straight_ramp_is_the_same_line_as_before() {
    assert_eq!(values_along(&a_ramp_bent(0.0, 100.0, 0.0)), [25.0, 50.0, 75.0]);
}

#[test]
fn bent_up_a_ramp_bows_above_its_line_whichever_way_it_goes() {
    assert_near(values_along(&a_ramp_bent(0.0, 100.0, 1.0)), [89.99, 99.61, 99.99]);
    assert_near(values_along(&a_ramp_bent(100.0, 0.0, 1.0)), [100.0, 99.61, 89.99]);
    assert_near(values_along(&a_ramp_bent(0.0, 100.0, 0.5)), [55.68, 85.92, 98.02]);
}

#[test]
fn bent_down_a_ramp_bows_below_its_line() {
    assert_near(values_along(&a_ramp_bent(0.0, 100.0, -1.0)), [0.0, 0.39, 10.01]);
    assert_near(values_along(&a_ramp_bent(100.0, 0.0, -1.0)), [10.01, 0.39, 0.0]);
}

#[test]
fn a_bent_ramp_still_starts_and_ends_at_its_points() {
    let session = a_ramp_bent(20.0, 80.0, 0.7);
    assert_eq!((curve(&session).value_at(0), curve(&session).value_at(BAR)), (Some(20.0), Some(80.0)));
}

#[test]
fn bending_and_straightening_are_one_undo_step_each() {
    let mut session = a_session(vec![add(0, 0.0), add(BAR, 100.0)]);
    let steps = session.done_step_ids().len();

    session.edit(vec![bend(0, Which::First, 0.6)]).unwrap();
    session.edit(vec![bend(0, Which::First, 0.0)]).unwrap();

    assert_eq!(session.done_step_ids().len(), steps + 2);
    assert_eq!(bends(&session), [(0, 0.0), (BAR, 0.0)]);
    session.undo().unwrap();
    assert_eq!(bends(&session), [(0, 0.6), (BAR, 0.0)]);
    session.undo().unwrap();
    assert_eq!(bends(&session), [(0, 0.0), (BAR, 0.0)]);
}

#[test]
fn a_bend_is_held_from_minus_one_to_one() {
    let session = a_ramp_bent(0.0, 100.0, 3.0);
    assert_eq!(bends(&session), [(0, 1.0), (BAR, 0.0)]);
}

#[test]
fn a_ramp_into_a_jumps_first_point_bends_like_any_other() {
    let session = a_session(vec![add(0, 0.0), add(BAR, 100.0), add(BAR, 20.0), bend(0, Which::First, 1.0)]);
    assert_near(values_along(&session), [89.99, 99.61, 99.99]);
    assert_eq!(curve(&session).value_at(BAR), Some(20.0));
}

#[test]
fn where_no_ramp_leaves_a_point_a_bend_is_refused_and_changes_nothing() {
    let mut session = a_session(vec![add(0, 0.0), add(BAR, 100.0), add(BAR, 20.0)]);

    assert_eq!(refused_changing_nothing(&mut session, vec![bend(BAR, Which::Second, 0.5)]), "no ramp leaves the point at tick 3840");
    assert_eq!(refused_changing_nothing(&mut session, vec![bend(BAR, Which::First, 0.5)]), "no ramp leaves the point at tick 3840");
    assert_eq!(refused_changing_nothing(&mut session, vec![bend(5, Which::First, 0.5)]), "there is no point at tick 5");
    assert_eq!(refused_changing_nothing(&mut session, vec![bend(0, Which::First, f32::NAN)]), "a ramp's bend must be a number");
}

#[test]
fn a_moved_point_keeps_its_bend_and_an_added_one_is_straight() {
    let mut session = a_ramp_bent(0.0, 100.0, 0.5);

    session.edit(vec![moved(0, 10, 30.0)]).unwrap();
    session.edit(vec![add(BAR / 2, 50.0)]).unwrap();

    assert_eq!(bends(&session), [(10, 0.5), (BAR / 2, 0.0), (BAR, 0.0)]);
}

fn delete(tick: u64) -> Command {
    Command::EditCurve { of: MASTER, edit: CurveEdit::Delete { tick, which: Which::First } }
}

#[test]
fn a_bend_left_with_no_ramp_to_shape_is_straightened_so_a_later_ramp_starts_straight() {
    let mut session = a_ramp_bent(0.0, 100.0, 0.5);

    session.edit(vec![delete(BAR)]).unwrap();
    assert_eq!(bends(&session), [(0, 0.0)]);
    session.edit(vec![add(BAR, 100.0)]).unwrap();

    assert_eq!(curve(&session).value_at(BAR / 2), Some(50.0));
}

#[test]
fn a_bent_point_that_becomes_the_first_of_a_jump_is_straightened_and_undo_brings_its_bend_back() {
    let mut session = a_session(vec![add(0, 0.0), add(BAR, 100.0), add(2 * BAR, 50.0), bend(BAR, Which::First, 0.5)]);

    session.edit(vec![Command::EditCurve { of: MASTER, edit: CurveEdit::Add { tick: BAR, value: 10.0 } }]).unwrap();
    assert_eq!(bends(&session), [(0, 0.0), (BAR, 0.0), (BAR, 0.0), (2 * BAR, 0.0)]);
    session.undo().unwrap();

    assert_eq!(bends(&session), [(0, 0.0), (BAR, 0.5), (2 * BAR, 0.0)]);
}

#[test]
fn points_moved_together_keep_their_bends() {
    let mut session = a_ramp_bent(0.0, 100.0, -0.5);
    let edit = CurveEdit::MoveSeveral { points: vec![(0, Which::First), (BAR, Which::First)], by_ticks: 10, by_value: 0.0 };

    session.edit(vec![Command::EditCurve { of: MASTER, edit }]).unwrap();

    assert_eq!(bends(&session), [(10, -0.5), (BAR + 10, 0.0)]);
}

#[test]
fn written_points_carry_their_bends() {
    let mut session = a_session(vec![]);
    let points = vec![AutomationPoint { bend: 0.25, ..AutomationPoint::straight(0, 10.0) }, AutomationPoint::straight(BAR, 90.0)];

    session.edit(vec![Command::EditCurve { of: MASTER, edit: CurveEdit::Write { points } }]).unwrap();

    assert_eq!(bends(&session), [(0, 0.25), (BAR, 0.0)]);
}

fn saved(session: &Session) -> Value {
    serde_json::from_str(&session.project().to_file_text()).unwrap()
}

#[test]
fn a_bent_curve_is_saved_with_its_bends_and_reopens_the_same() {
    let session = a_ramp_bent(0.0, 100.0, 0.5);

    let file = saved(&session);

    assert_eq!(file["master_volume_curve"], json!([{ "tick": 0, "value": 0.0, "bend": 0.5 }, { "tick": BAR, "value": 100.0 }]));
    assert_eq!(Project::from_file_text(&file.to_string()).unwrap(), *session.project());
}

#[test]
fn a_file_saved_before_bends_opens_with_straight_ramps() {
    let mut file = saved(&a_session(vec![]));
    file["master_volume_curve"] = json!([{ "tick": 0, "value": 0.0 }, { "tick": BAR, "value": 100.0 }]);

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    let curve = opened.curve(MASTER).unwrap();
    assert!(curve.points().iter().all(|point| point.bend == 0.0));
    assert_eq!(curve.value_at(BAR / 4), Some(25.0));
}

#[test]
fn a_damaged_bend_is_refused_saying_which_curve() {
    let mut file = saved(&a_session(vec![]));
    file["master_volume_curve"] = json!([{ "tick": 0, "value": 0.0, "bend": 2.0 }, { "tick": BAR, "value": 100.0 }]);

    let refusal = Project::from_file_text(&file.to_string()).unwrap_err().to_string();

    assert!(refusal.contains("the ramp leaving tick 0 bends past -1 to 1"), "{refusal}");
}
