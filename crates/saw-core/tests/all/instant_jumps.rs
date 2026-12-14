use crate::common;

use common::refused_changing_nothing;
use saw_core::{Automated, AutomationPoint, Command, Curve, CurveEdit, CurveRefusal, Project, Session, TimeSignature, TrackId, Which};

const BAR: u64 = 3840;
const BAR_5: u64 = 4 * BAR;
const MASTER: Automated = Automated::MasterVolume;

fn checked(points: &[(u64, f32)]) -> Result<Curve, CurveRefusal> {
    Curve::checked(points.iter().map(|&(tick, value)| AutomationPoint::straight(tick, value)).collect(), MASTER)
}

fn a_jump_from_0_to_100_at_bar_5() -> Curve {
    checked(&[(BAR_5, 0.0), (BAR_5, 100.0)]).unwrap()
}

struct Song {
    session: Session,
    synth: TrackId,
}

fn a_song() -> Song {
    let project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    let synth = project.tracks()[0].id;
    Song { session: Session::new(project), synth }
}

impl Song {
    fn points(&self, of: Automated) -> Vec<(u64, f32)> {
        self.session.project().curve(of).unwrap().points().iter().map(|p| (p.tick, p.value)).collect()
    }

    fn edit(&mut self, command: Command) {
        self.session.edit(vec![command]).unwrap();
    }

    fn steps(&self) -> usize {
        self.session.done_step_ids().len()
    }

    fn one_undo_step(&mut self, command: Command, of: Automated) -> Vec<(u64, f32)> {
        let (before, steps) = (self.points(of), self.steps());
        self.edit(command);
        let after = self.points(of);
        assert_eq!(self.steps(), steps + 1, "one step");
        self.session.undo().unwrap();
        assert_eq!(self.points(of), before, "undo brings the curve back");
        self.session.redo().unwrap();
        assert_eq!(self.points(of), after, "redo makes it again");
        after
    }
}

fn add(of: Automated, tick: u64, value: f32) -> Command {
    Command::EditCurve { of, edit: CurveEdit::Add { tick, value } }
}

fn moved(of: Automated, from_tick: u64, from_which: Which, tick: u64, value: f32) -> Command {
    Command::EditCurve { of, edit: CurveEdit::Move { from_tick, from_which, tick, value } }
}

fn moved_onto(of: Automated, from: (u64, Which), onto: (u64, Which), value: f32) -> Command {
    let edit = CurveEdit::MoveOnto { from_tick: from.0, from_which: from.1, onto_tick: onto.0, onto_which: onto.1, value };
    Command::EditCurve { of, edit }
}

fn delete(of: Automated, tick: u64, which: Which) -> Command {
    Command::EditCurve { of, edit: CurveEdit::Delete { tick, which } }
}

#[test]
fn a_jump_holds_the_first_points_value_up_to_its_moment_and_the_seconds_from_it() {
    let jump = a_jump_from_0_to_100_at_bar_5();

    assert_eq!(jump.value_at(0), Some(0.0));
    assert_eq!(jump.value_at(BAR_5 - 1), Some(0.0));
    assert_eq!(jump.value_at(BAR_5), Some(100.0));
    assert_eq!(jump.value_at(BAR_5 + 1), Some(100.0));
}

#[test]
fn a_ramp_into_a_jump_reaches_the_first_value_and_a_ramp_out_of_it_starts_from_the_second() {
    let curve = checked(&[(0, 50.0), (BAR, 0.0), (BAR, 100.0), (2 * BAR, 50.0)]).unwrap();

    assert_eq!(curve.value_at(BAR / 2), Some(25.0));
    assert_eq!(curve.value_at(BAR - 1).map(f32::round), Some(0.0));
    assert_eq!(curve.value_at(BAR), Some(100.0));
    assert_eq!(curve.value_at(BAR + BAR / 2), Some(75.0));
}

#[test]
fn a_moment_holds_at_most_two_points_and_points_never_go_back_in_time() {
    assert_eq!(checked(&[(BAR, 0.0), (BAR, 50.0), (BAR, 100.0)]), Err(CurveRefusal::ThreeAtOnce { tick: BAR }));
    assert_eq!(checked(&[(BAR, 0.0), (0, 50.0)]), Err(CurveRefusal::OutOfOrder { tick: 0 }));
    assert_eq!(CurveRefusal::ThreeAtOnce { tick: BAR }.to_string(), "tick 3840 already holds two points, the most one moment can hold");
    assert_eq!(CurveRefusal::OutOfOrder { tick: 0 }.to_string(), "the point at tick 0 is before the one before it");
}

#[test]
fn adding_a_point_where_one_stands_makes_the_second_point_of_a_jump_in_one_undo_step() {
    let mut song = a_song();
    song.edit(add(MASTER, BAR_5, 0.0));

    let after = song.one_undo_step(add(MASTER, BAR_5, 100.0), MASTER);

    assert_eq!(after, [(BAR_5, 0.0), (BAR_5, 100.0)]);
}

#[test]
fn a_third_point_at_a_jump_is_refused_in_words_and_changes_nothing() {
    let mut song = a_song();
    song.edit(add(MASTER, BAR_5, 0.0));
    song.edit(add(MASTER, BAR_5, 100.0));
    song.edit(add(MASTER, BAR, 50.0));

    let refused = |song: &mut Song, command| refused_changing_nothing(&mut song.session, vec![command]);

    let two_already = "tick 15360 already holds two points, the most one moment can hold";
    assert_eq!(refused(&mut song, add(MASTER, BAR_5, 30.0)), two_already);
    assert_eq!(refused(&mut song, moved(MASTER, BAR, Which::First, BAR_5, 30.0)), two_already);
    assert_eq!(refused(&mut song, delete(MASTER, BAR, Which::Second)), "there is no second point at tick 3840");
}

#[test]
fn either_point_of_a_jump_moves_on_its_own_in_one_undo_step() {
    let mut song = a_song();
    let pan = Automated::Pan(song.synth);
    song.edit(add(pan, BAR_5, -100.0));
    song.edit(add(pan, BAR_5, 100.0));

    assert_eq!(song.one_undo_step(moved(pan, BAR_5, Which::Second, BAR_5, 40.0), pan), [(BAR_5, -100.0), (BAR_5, 40.0)]);
    assert_eq!(song.one_undo_step(moved(pan, BAR_5, Which::First, BAR_5, -20.0), pan), [(BAR_5, -20.0), (BAR_5, 40.0)]);
    assert_eq!(song.one_undo_step(moved(pan, BAR_5, Which::Second, 2 * BAR_5, 40.0), pan), [(BAR_5, -20.0), (2 * BAR_5, 40.0)]);
}

#[test]
fn either_point_of_a_jump_is_deleted_on_its_own_in_one_undo_step() {
    let mut song = a_song();
    let send = Automated::ReverbSend(song.synth);
    song.edit(add(send, BAR_5, 0.0));
    song.edit(add(send, BAR_5, 100.0));

    assert_eq!(song.one_undo_step(delete(send, BAR_5, Which::First), send), [(BAR_5, 100.0)]);
    song.session.undo().unwrap();
    assert_eq!(song.one_undo_step(delete(send, BAR_5, Which::Second), send), [(BAR_5, 0.0)]);
}

#[test]
fn a_point_moved_onto_a_lone_point_makes_a_jump_on_the_side_it_came_from() {
    let mut song = a_song();
    song.edit(add(MASTER, 0, 10.0));
    song.edit(add(MASTER, BAR, 50.0));
    song.edit(add(MASTER, 2 * BAR, 90.0));

    song.edit(moved(MASTER, 0, Which::First, BAR, 10.0));
    assert_eq!(song.points(MASTER), [(BAR, 10.0), (BAR, 50.0), (2 * BAR, 90.0)]);

    song.session.undo().unwrap();
    song.edit(moved(MASTER, 2 * BAR, Which::First, BAR, 90.0));
    assert_eq!(song.points(MASTER), [(0, 10.0), (BAR, 50.0), (BAR, 90.0)]);
}

#[test]
fn a_point_dropped_onto_its_neighbour_replaces_it_in_one_undo_step() {
    let mut song = a_song();
    song.edit(add(MASTER, 0, 10.0));
    song.edit(add(MASTER, BAR, 50.0));
    song.edit(add(MASTER, 2 * BAR, 90.0));

    let replaced = song.one_undo_step(moved_onto(MASTER, (0, Which::First), (BAR, Which::First), 30.0), MASTER);

    assert_eq!(replaced, [(BAR, 30.0), (2 * BAR, 90.0)]);
}

#[test]
fn a_point_dropped_onto_one_side_of_a_jump_takes_that_side() {
    let mut song = a_song();
    song.edit(add(MASTER, 0, 10.0));
    song.edit(add(MASTER, BAR, 0.0));
    song.edit(add(MASTER, BAR, 100.0));
    song.edit(add(MASTER, 2 * BAR, 90.0));

    let from_before = song.one_undo_step(moved_onto(MASTER, (0, Which::First), (BAR, Which::First), 20.0), MASTER);
    assert_eq!(from_before, [(BAR, 20.0), (BAR, 100.0), (2 * BAR, 90.0)]);
    song.session.undo().unwrap();

    let from_after = song.one_undo_step(moved_onto(MASTER, (2 * BAR, Which::First), (BAR, Which::Second), 80.0), MASTER);
    assert_eq!(from_after, [(0, 10.0), (BAR, 0.0), (BAR, 80.0)]);
}

#[test]
fn one_side_of_a_jump_dropped_onto_the_other_leaves_one_point() {
    let mut song = a_song();
    song.edit(add(MASTER, BAR, 0.0));
    song.edit(add(MASTER, BAR, 100.0));

    let replaced = song.one_undo_step(moved_onto(MASTER, (BAR, Which::Second), (BAR, Which::First), 5.0), MASTER);

    assert_eq!(replaced, [(BAR, 5.0)]);
}

#[test]
fn a_drop_onto_a_point_that_isnt_there_is_refused_and_changes_nothing() {
    let mut song = a_song();
    song.edit(add(MASTER, 0, 10.0));
    song.edit(add(MASTER, BAR, 50.0));

    let refused = refused_changing_nothing(&mut song.session, vec![moved_onto(MASTER, (0, Which::First), (BAR, Which::Second), 30.0)]);

    assert_eq!(refused, "there is no second point at tick 3840");
}

#[test]
fn a_jump_is_saved_as_two_points_at_one_tick_and_reopens_the_same() {
    let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    project.apply(add(MASTER, BAR_5, 0.0)).unwrap();
    project.apply(add(MASTER, BAR_5, 100.0)).unwrap();

    let reopened = Project::from_file_text(&project.to_file_text()).unwrap();

    assert_eq!(reopened, project);
    let curve = reopened.curve(MASTER).unwrap();
    assert_eq!((curve.value_at(BAR_5 - 1), curve.value_at(BAR_5)), (Some(0.0), Some(100.0)));
}
