use crate::common;

use common::{open_proposal_on, refused_changing_nothing};
use saw_core::{Automated, AutomationPoint, Command, Curve, CurveEdit, CurveRefusal, HandStep, MAX_AUTOMATION_POINTS, MAX_AUTOMATION_TICK, Project, Session, Sound, TimeSignature, TrackId, TrackSetting, level_of_the_fader};

const BAR: u64 = 3840;
const ANY_VOLUME: Automated = Automated::Volume(TrackId(1));

fn point(tick: u64, value: f32) -> AutomationPoint {
    AutomationPoint { tick, value }
}

fn curve(points: &[(u64, f32)]) -> Curve {
    Curve::checked(points.iter().map(|&(tick, value)| point(tick, value)).collect(), ANY_VOLUME).unwrap()
}

struct Song {
    session: Session,
    synth: TrackId,
}

fn a_song() -> Song {
    let project = Project::empty(TimeSignature::new(4, 4));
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
}

fn add(of: Automated, tick: u64, value: f32) -> Command {
    Command::EditCurve { of, edit: CurveEdit::Add { tick, value } }
}

fn moved(of: Automated, from_tick: u64, tick: u64, value: f32) -> Command {
    Command::EditCurve { of, edit: CurveEdit::Move { from_tick, tick, value } }
}

fn delete(of: Automated, tick: u64) -> Command {
    Command::EditCurve { of, edit: CurveEdit::Delete { tick } }
}

fn clear(of: Automated) -> Command {
    Command::EditCurve { of, edit: CurveEdit::Clear }
}

#[test]
fn a_curve_with_no_points_gives_no_value_so_the_setting_itself_applies() {
    assert_eq!(Curve::EMPTY.value_at(0), None);
    assert_eq!(Curve::EMPTY.value_at(BAR), None);
}

#[test]
fn a_curve_with_one_point_holds_that_value_at_every_tick() {
    let one = curve(&[(BAR, 0.5)]);

    assert_eq!(one.value_at(0), Some(0.5));
    assert_eq!(one.value_at(BAR), Some(0.5));
    assert_eq!(one.value_at(10 * BAR), Some(0.5));
}

#[test]
fn a_curve_is_flat_before_its_first_point_and_after_its_last() {
    let fade = curve(&[(BAR, 0.0), (2 * BAR, 1.0)]);

    assert_eq!(fade.value_at(0), Some(0.0));
    assert_eq!(fade.value_at(BAR - 1), Some(0.0));
    assert_eq!(fade.value_at(2 * BAR), Some(1.0));
    assert_eq!(fade.value_at(9 * BAR), Some(1.0));
}

#[test]
fn between_two_points_a_curve_ramps_in_a_straight_line() {
    let fade = curve(&[(BAR, 0.0), (2 * BAR, 1.0), (3 * BAR, 0.5)]);

    assert_eq!(fade.value_at(BAR), Some(0.0));
    assert_eq!(fade.value_at(BAR + BAR / 4), Some(0.25));
    assert_eq!(fade.value_at(BAR + BAR / 2), Some(0.5));
    assert_eq!(fade.value_at(2 * BAR + BAR / 2), Some(0.75));
    assert_eq!(fade.value_at(3 * BAR), Some(0.5));
}

#[test]
fn a_new_project_and_a_new_track_have_no_curves() {
    let song = a_song();

    for of in [Automated::Volume(song.synth), Automated::Pan(song.synth), Automated::ReverbSend(song.synth), Automated::MasterVolume] {
        assert_eq!(song.session.project().curve(of), Some(&Curve::EMPTY), "{of:?}");
    }
}

#[test]
fn each_setting_has_its_own_range() {
    let track = TrackId(1);

    assert_eq!(Automated::Volume(track).range(), 0.0..=1.0);
    assert_eq!(Automated::Pan(track).range(), -100.0..=100.0);
    assert_eq!(Automated::ReverbSend(track).range(), 0.0..=100.0);
    assert_eq!(Automated::MasterVolume.range(), 0.0..=100.0);
}

#[test]
fn adding_a_point_is_one_undo_step_that_redo_puts_back() {
    let mut song = a_song();
    let volume = Automated::Volume(song.synth);

    song.edit(add(volume, BAR, 0.5));

    assert_eq!(song.points(volume), [(BAR, 0.5)]);
    assert_eq!(song.session.done_step_ids().len(), 1);
    song.session.undo().unwrap();
    assert_eq!(song.points(volume), []);
    song.session.redo().unwrap();
    assert_eq!(song.points(volume), [(BAR, 0.5)]);
}

#[test]
fn moving_a_point_is_one_undo_step_that_redo_puts_back() {
    let mut song = a_song();
    let pan = Automated::Pan(song.synth);
    song.edit(add(pan, 0, -100.0));
    song.edit(add(pan, BAR, 100.0));

    song.edit(moved(pan, BAR, 2 * BAR, 50.0));

    assert_eq!(song.points(pan), [(0, -100.0), (2 * BAR, 50.0)]);
    assert_eq!(song.session.done_step_ids().len(), 3);
    song.session.undo().unwrap();
    assert_eq!(song.points(pan), [(0, -100.0), (BAR, 100.0)]);
    song.session.redo().unwrap();
    assert_eq!(song.points(pan), [(0, -100.0), (2 * BAR, 50.0)]);
}

#[test]
fn deleting_a_point_is_one_undo_step_that_redo_puts_back() {
    let mut song = a_song();
    let send = Automated::ReverbSend(song.synth);
    song.edit(add(send, 0, 10.0));
    song.edit(add(send, BAR, 80.0));

    song.edit(delete(send, 0));

    assert_eq!(song.points(send), [(BAR, 80.0)]);
    song.session.undo().unwrap();
    assert_eq!(song.points(send), [(0, 10.0), (BAR, 80.0)]);
    song.session.redo().unwrap();
    assert_eq!(song.points(send), [(BAR, 80.0)]);
}

#[test]
fn clearing_a_curve_is_one_undo_step_that_brings_every_point_back() {
    let mut song = a_song();
    let master = Automated::MasterVolume;
    for (tick, value) in [(0, 0.0), (BAR, 100.0), (2 * BAR, 40.0)] {
        song.edit(add(master, tick, value));
    }

    song.edit(clear(master));

    assert_eq!(song.points(master), []);
    assert_eq!(song.session.done_step_ids().len(), 4);
    song.session.undo().unwrap();
    assert_eq!(song.points(master), [(0, 0.0), (BAR, 100.0), (2 * BAR, 40.0)]);
    song.session.redo().unwrap();
    assert_eq!(song.points(master), []);
}

#[test]
fn clearing_a_curve_with_no_points_or_moving_a_point_to_where_it_is_makes_no_step() {
    let mut song = a_song();
    let volume = Automated::Volume(song.synth);
    song.edit(clear(volume));
    assert!(song.session.done_step_ids().is_empty());
    song.edit(add(volume, BAR, 0.5));

    song.edit(moved(volume, BAR, BAR, 0.5));

    assert_eq!(song.session.done_step_ids().len(), 1);
}

#[test]
fn every_curve_edit_keeps_an_open_proposal_as_other_mix_edits_do() {
    let mut song = a_song();
    let open = open_proposal_on(&mut song.session, "Synth", 1);
    let volume = Automated::Volume(song.synth);
    let edits = [
        add(volume, 0, 0.2),
        add(volume, BAR, 0.9),
        moved(volume, BAR, 2 * BAR, 0.7),
        delete(volume, 0),
        clear(volume),
    ];

    for edit in edits {
        assert!(!song.session.would_set_aside(&HandStep::Edit(vec![edit.clone()])), "{edit:?}");
        song.edit(edit);
    }
    song.session.undo().unwrap();
    song.session.redo().unwrap();

    assert_eq!(song.session.proposal(), Some(&open));
    assert!(song.session.set_aside().is_empty());
}

#[test]
fn a_value_past_the_settings_range_is_held_at_its_edge() {
    let mut song = a_song();
    let (volume, pan) = (Automated::Volume(song.synth), Automated::Pan(song.synth));

    song.edit(add(volume, 0, 1.5));
    song.edit(add(volume, BAR, -0.25));
    song.edit(add(pan, 0, -250.0));
    song.edit(moved(pan, 0, BAR, 101.0));

    assert_eq!(song.points(volume), [(0, 1.0), (BAR, 0.0)]);
    assert_eq!(song.points(pan), [(BAR, 100.0)]);
}

#[test]
fn points_stay_in_tick_order_however_they_are_added_or_moved() {
    let mut song = a_song();
    let volume = Automated::Volume(song.synth);
    for tick in [3 * BAR, 0, 2 * BAR, BAR] {
        song.edit(add(volume, tick, 0.5));
    }

    song.edit(moved(volume, 0, 4 * BAR, 0.1));
    song.edit(moved(volume, 3 * BAR, BAR / 2, 0.9));

    assert_eq!(song.points(volume), [(BAR / 2, 0.9), (BAR, 0.5), (2 * BAR, 0.5), (4 * BAR, 0.1)]);
}

#[test]
fn a_point_where_one_is_already_or_where_none_is_or_without_a_number_is_refused_and_changes_nothing() {
    let mut song = a_song();
    let volume = Automated::Volume(song.synth);
    song.edit(add(volume, 0, 0.2));
    song.edit(add(volume, BAR, 0.4));

    let refused = |song: &mut Song, command| refused_changing_nothing(&mut song.session, vec![command]);

    assert_eq!(refused(&mut song, add(volume, BAR, 0.9)), "there is already a point at tick 3840");
    assert_eq!(
        refused(&mut song, moved(volume, 0, BAR, 0.9)),
        "there is already a point at tick 3840"
    );
    assert_eq!(refused(&mut song, delete(volume, 5)), "there is no point at tick 5");
    assert_eq!(
        refused(&mut song, moved(volume, 5, 9, 0.9)),
        "there is no point at tick 5"
    );
    assert_eq!(refused(&mut song, add(volume, 2 * BAR, f32::NAN)), "a point's value must be a number");
    assert_eq!(
        refused(&mut song, add(volume, MAX_AUTOMATION_TICK + 1, 0.5)),
        format!("tick {} is past the last tick a point can be at, {MAX_AUTOMATION_TICK}", MAX_AUTOMATION_TICK + 1)
    );
    assert_eq!(refused(&mut song, add(Automated::Pan(TrackId(999)), 0, 0.0)), "there is no track 999");
}

#[test]
fn a_curve_holds_at_most_its_most_points() {
    let full = Curve::checked((0..MAX_AUTOMATION_POINTS as u64).map(|tick| point(tick, 0.5)).collect(), ANY_VOLUME).unwrap();
    let one_more = CurveEdit::Add { tick: MAX_AUTOMATION_POINTS as u64, value: 0.5 };

    assert_eq!(full.edited(one_more, ANY_VOLUME), Err(CurveRefusal::TooManyPoints));
    assert_eq!(CurveRefusal::TooManyPoints.to_string(), format!("a curve holds at most {MAX_AUTOMATION_POINTS} points"));
}

#[test]
fn a_duplicate_track_takes_its_originals_curves_and_a_deleted_track_brings_them_back_on_undo() {
    let mut song = a_song();
    song.edit(add(Automated::Volume(song.synth), BAR, 0.3));
    song.edit(add(Automated::Pan(song.synth), 0, -40.0));

    song.edit(Command::DuplicateTrack { track: song.synth, name: "Synth copy".to_string() });
    let copy = song.session.project().tracks().iter().find(|t| t.name == "Synth copy").unwrap().id;

    assert_eq!(song.points(Automated::Volume(copy)), [(BAR, 0.3)]);
    assert_eq!(song.points(Automated::Pan(copy)), [(0, -40.0)]);
    song.edit(Command::RemoveTrack { track: song.synth });
    assert_eq!(song.session.project().curve(Automated::Volume(song.synth)), None);
    song.session.undo().unwrap();
    assert_eq!(song.points(Automated::Volume(song.synth)), [(BAR, 0.3)]);
}

#[test]
fn a_tracks_volume_curve_is_heard_only_while_it_has_points_and_the_track_is_heard() {
    let mut song = a_song();
    let synth = song.synth;
    assert_eq!(song.session.project().volume_curve_heard(synth), None);

    song.edit(add(Automated::Volume(synth), 0, 0.5));
    let mut project = song.session.project().clone();
    assert_eq!(project.volume_curve_heard(synth), Some(&curve(&[(0, 0.5)])));

    project.set_track_setting(synth, TrackSetting::Muted(true)).unwrap();
    assert_eq!(project.volume_curve_heard(synth), None);

    project.set_track_setting(synth, TrackSetting::Muted(false)).unwrap();
    let bass = project.add_track_playing("Bass", Sound::Bass);
    project.set_track_setting(bass, TrackSetting::Soloed(true)).unwrap();
    assert_eq!(project.volume_curve_heard(synth), None);
    assert_eq!(project.track_alone(synth).volume_curve_heard(synth), Some(&curve(&[(0, 0.5)])));
}

#[test]
fn a_curves_value_is_heard_at_the_level_the_fader_at_that_value_gives() {
    assert_eq!(level_of_the_fader(0.0), 0.0);
    assert_eq!(level_of_the_fader(0.5), 0.25);
    assert_eq!(level_of_the_fader(1.0), 1.0);
}
