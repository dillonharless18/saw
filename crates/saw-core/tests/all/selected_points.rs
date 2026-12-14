use crate::common;

use common::refused_changing_nothing;
use saw_core::{Automated, AutomationPoint, Command, CurveEdit, Project, Session, TimeSignature, Which};

const BAR: u64 = 3840;
const MASTER: Automated = Automated::MasterVolume;
const FIRST: Which = Which::First;
const SECOND: Which = Which::Second;

struct Song {
    session: Session,
}

fn a_song_with(points: &[(u64, f32)]) -> Song {
    let mut song = Song { session: Session::new(Project::empty_with_track_named("Synth", TimeSignature::new(4, 4))) };
    let points = points.iter().map(|&(tick, value)| AutomationPoint::straight(tick, value)).collect();
    song.session.edit(vec![Command::EditCurve { of: MASTER, edit: CurveEdit::Restore { points } }]).unwrap();
    song
}

impl Song {
    fn points(&self) -> Vec<(u64, f32)> {
        self.session.project().curve(MASTER).unwrap().points().iter().map(|p| (p.tick, p.value)).collect()
    }

    fn one_undo_step(&mut self, edit: CurveEdit) -> Vec<(u64, f32)> {
        let (before, steps) = (self.points(), self.session.done_step_ids().len());
        self.session.edit(vec![Command::EditCurve { of: MASTER, edit }]).unwrap();
        let after = self.points();
        assert_eq!(self.session.done_step_ids().len(), steps + 1, "one step");
        self.session.undo().unwrap();
        assert_eq!(self.points(), before, "undo brings the curve back");
        self.session.redo().unwrap();
        assert_eq!(self.points(), after, "redo makes it again");
        after
    }

    fn refused(&mut self, edit: CurveEdit) -> String {
        refused_changing_nothing(&mut self.session, vec![Command::EditCurve { of: MASTER, edit }])
    }
}

fn moved(points: &[(u64, Which)], by_ticks: i64, by_value: f32) -> CurveEdit {
    CurveEdit::MoveSeveral { points: points.to_vec(), by_ticks, by_value }
}

#[test]
fn the_named_points_move_together_by_the_same_ticks_and_value_as_one_undo_step() {
    let mut song = a_song_with(&[(0, 10.0), (BAR, 20.0), (2 * BAR, 30.0), (3 * BAR, 40.0)]);

    let after = song.one_undo_step(moved(&[(BAR, FIRST), (2 * BAR, FIRST)], 480, 5.0));

    assert_eq!(after, [(0, 10.0), (BAR + 480, 25.0), (2 * BAR + 480, 35.0), (3 * BAR, 40.0)]);
}

#[test]
fn points_moved_up_to_a_still_point_arrive_on_the_side_they_came_from() {
    let three = [(0, 10.0), (BAR, 50.0), (2 * BAR, 90.0)];

    let from_the_left = a_song_with(&three).one_undo_step(moved(&[(0, FIRST)], BAR as i64, 0.0));
    let from_the_right = a_song_with(&three).one_undo_step(moved(&[(2 * BAR, FIRST)], -(BAR as i64), 0.0));

    assert_eq!(from_the_left, [(BAR, 10.0), (BAR, 50.0), (2 * BAR, 90.0)]);
    assert_eq!(from_the_right, [(0, 10.0), (BAR, 50.0), (BAR, 90.0)]);
}

#[test]
fn a_jump_moved_whole_stays_a_jump_in_its_order() {
    let mut song = a_song_with(&[(BAR, 0.0), (BAR, 100.0), (3 * BAR, 50.0)]);

    let after = song.one_undo_step(moved(&[(BAR, FIRST), (BAR, SECOND)], BAR as i64, -10.0));

    assert_eq!(after, [(2 * BAR, 0.0), (2 * BAR, 90.0), (3 * BAR, 50.0)]);
}

#[test]
fn values_moved_past_the_range_are_held_at_its_edge() {
    let mut song = a_song_with(&[(0, 90.0), (BAR, 50.0)]);

    let after = song.one_undo_step(moved(&[(0, FIRST), (BAR, FIRST)], 0, 20.0));

    assert_eq!(after, [(0, 100.0), (BAR, 70.0)]);
}

#[test]
fn a_move_that_would_put_three_points_at_a_moment_or_go_before_the_start_or_name_a_missing_point_is_refused() {
    let mut song = a_song_with(&[(0, 10.0), (BAR, 0.0), (BAR, 100.0), (2 * BAR, 50.0)]);

    assert_eq!(song.refused(moved(&[(2 * BAR, FIRST)], -(BAR as i64), 0.0)), "tick 3840 already holds two points, the most one moment can hold");
    assert_eq!(song.refused(moved(&[(0, FIRST), (BAR, FIRST)], -1, 0.0)), "a point can't move before the start of the song");
    assert_eq!(song.refused(moved(&[(0, SECOND)], 1, 0.0)), "there is no second point at tick 0");
}

#[test]
fn the_named_points_are_deleted_together_as_one_undo_step() {
    let mut song = a_song_with(&[(0, 10.0), (BAR, 0.0), (BAR, 100.0), (2 * BAR, 50.0)]);

    let after = song.one_undo_step(CurveEdit::DeleteSeveral { points: vec![(0, FIRST), (BAR, SECOND), (2 * BAR, FIRST)] });

    assert_eq!(after, [(BAR, 0.0)]);
    assert_eq!(song.refused(CurveEdit::DeleteSeveral { points: vec![(BAR, FIRST), (3 * BAR, FIRST)] }), "there is no point at tick 11520");
}

#[test]
fn a_written_range_replaces_the_points_under_it_as_one_undo_step() {
    let mut song = a_song_with(&[(0, 10.0), (BAR, 20.0), (2 * BAR, 30.0), (4 * BAR, 40.0)]);
    let pasted = vec![AutomationPoint::straight(BAR, 80.0), AutomationPoint::straight(3 * BAR, 60.0)];

    let after = song.one_undo_step(CurveEdit::Write { points: pasted });

    assert_eq!(after, [(0, 10.0), (BAR, 80.0), (3 * BAR, 60.0), (4 * BAR, 40.0)]);
}
