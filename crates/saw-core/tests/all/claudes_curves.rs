use crate::common;

use common::open_proposal_on;
use saw_core::{Automated, PointAsked, CurveSetting, Project, Session, Sound, TimeSignature, TrackChange, TrackId, TrackSetting};

const BAR: u64 = 3840;
const BEAT: u64 = 960;

struct Band {
    session: Session,
    strings: TrackId,
}

fn strings_at_80() -> Band {
    let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    let strings = project.add_track_playing("Strings", Sound::Synth);
    let mut session = Session::new(project);
    session.set_track_setting(strings, TrackSetting::Volume(0.8)).unwrap();
    Band { session, strings }
}

fn at(position: &str, value: i64) -> PointAsked {
    PointAsked { at: position.to_string(), value, bend: 0 }
}

fn set_curve<'a>(track: &'a str, setting: CurveSetting, points: &'a [PointAsked]) -> TrackChange<'a> {
    TrackChange::SetCurve { track, setting, points }
}

fn change_point<'a>(track: &'a str, setting: CurveSetting, points: &'a [PointAsked]) -> TrackChange<'a> {
    TrackChange::ChangePoint { track, setting, points }
}

impl Band {
    fn points(&self, of: Automated) -> Vec<(u64, f32)> {
        self.session.project().curve(of).unwrap().points().iter().map(|p| (p.tick, p.value)).collect()
    }

    fn refusal(&mut self, change: TrackChange) -> String {
        let steps = self.session.done_step_ids();
        let words = self.session.change_track(change).unwrap_err().to_string();
        assert_eq!(self.session.done_step_ids(), steps, "a refusal makes no step");
        words
    }
}

#[test]
fn claudes_fade_in_over_bars_1_to_4_runs_from_0_at_bar_1_to_the_sliders_value_at_bar_5() {
    let mut band = strings_at_80();

    band.session.change_track(set_curve("Strings", CurveSetting::Volume, &[at("1", 0), at("5", 80)])).unwrap();

    assert_eq!(band.points(Automated::Volume(band.strings)), vec![(0, 0.0), (4 * BAR, 0.8)]);
    let curve = band.session.project().curve(Automated::Volume(band.strings)).unwrap();
    assert_eq!(curve.value_at(2 * BAR), Some(0.4));
}

#[test]
fn the_card_says_what_changed_in_words_and_undo_takes_it_back() {
    let mut band = strings_at_80();
    let volume = Automated::Volume(band.strings);

    let made = band.session.change_track(set_curve("Strings", CurveSetting::Volume, &[at("1", 0), at("5", 80)])).unwrap();

    assert_eq!(made.changes, vec!["Volume curve on \"Strings\": 0% at 1.1.000 → 80% at 5.1.000".to_string()]);
    assert_eq!(band.session.done_step_ids(), vec![made.step]);
    band.session.undo().unwrap();
    assert_eq!(band.points(volume), vec![]);
    band.session.redo().unwrap();
    assert_eq!(band.points(volume), vec![(0, 0.0), (4 * BAR, 0.8)]);
}

#[test]
fn each_setting_has_its_own_words_on_the_card() {
    let mut band = strings_at_80();
    let card = |s: &mut Session, track, setting, points: &[PointAsked]| s.change_track(set_curve(track, setting, points)).unwrap().changes;

    assert_eq!(card(&mut band.session, "Strings", CurveSetting::Pan, &[at("1", -50), at("9", 50)]), vec!["Pan curve on \"Strings\": L50 at 1.1.000 → R50 at 9.1.000"]);
    assert_eq!(card(&mut band.session, "Strings", CurveSetting::Send, &[at("3", 40)]), vec!["Reverb send curve on \"Strings\": 40 at 3.1.000"]);
    assert_eq!(card(&mut band.session, "", CurveSetting::MasterVolume, &[at("1", 100), at("9", 0)]), vec!["Master volume curve: 100% at 1.1.000 → 0% at 9.1.000"]);
    assert_eq!(band.points(Automated::Pan(band.strings)), vec![(0, -50.0), (8 * BAR, 50.0)]);
    assert_eq!(band.points(Automated::ReverbSend(band.strings)), vec![(2 * BAR, 40.0)]);
    assert_eq!(band.points(Automated::MasterVolume), vec![(0, 100.0), (8 * BAR, 0.0)]);
}

#[test]
fn a_write_replaces_the_curve_from_its_first_moment_to_its_last_keeps_the_rest_and_its_card_names_the_points_it_replaced() {
    let mut band = strings_at_80();
    let volume = Automated::Volume(band.strings);
    band.session.change_track(set_curve("Strings", CurveSetting::Volume, &[at("1", 50), at("3", 60), at("9.3", 70), at("17", 80)])).unwrap();

    let made = band.session.change_track(set_curve("Strings", CurveSetting::Volume, &[at("2", 0), at("9.3", 100)])).unwrap();

    assert_eq!(made.changes, vec!["Volume curve on \"Strings\": 0% at 2.1.000 → 100% at 9.3.000, in place of 60% at 3.1.000 and 70% at 9.3.000".to_string()]);
    assert_eq!(band.points(volume), vec![(0, 0.5), (BAR, 0.0), (8 * BAR + 2 * BEAT, 1.0), (16 * BAR, 0.8)]);
    band.session.undo().unwrap();
    assert_eq!(band.points(volume), vec![(0, 0.5), (2 * BAR, 0.6), (8 * BAR + 2 * BEAT, 0.7), (16 * BAR, 0.8)]);
}

#[test]
fn a_write_over_many_points_counts_them_on_its_card() {
    let mut band = strings_at_80();
    let many: Vec<PointAsked> = (1..=10).map(|bar| at(&bar.to_string(), 50)).collect();
    band.session.change_track(set_curve("Strings", CurveSetting::Volume, &many)).unwrap();

    let made = band.session.change_track(set_curve("Strings", CurveSetting::Volume, &[at("1", 0), at("12", 100)])).unwrap();

    assert_eq!(made.changes, vec!["Volume curve on \"Strings\": 0% at 1.1.000 → 100% at 12.1.000, in place of the 10 points it had from 1.1.000 to 10.1.000".to_string()]);
}

#[test]
fn claude_writes_a_point_at_a_beat_and_a_jump_from_0_to_100_at_one_moment() {
    let mut band = strings_at_80();
    let volume = Automated::Volume(band.strings);

    let point = band.session.change_track(set_curve("Strings", CurveSetting::Volume, &[at("3.2", 50)])).unwrap();
    let jump = band.session.change_track(set_curve("Strings", CurveSetting::Volume, &[at("5", 0), at("5.1.000", 100)])).unwrap();

    assert_eq!(point.changes, vec!["Volume curve on \"Strings\": 50% at 3.2.000".to_string()]);
    assert_eq!(jump.changes, vec!["Volume curve on \"Strings\": 0% at 5.1.000 → 100% at 5.1.000".to_string()]);
    assert_eq!(band.points(volume), vec![(2 * BAR + BEAT, 0.5), (4 * BAR, 0.0), (4 * BAR, 1.0)]);
    let curve = band.session.project().curve(volume).unwrap();
    assert!(curve.value_at(4 * BAR - 1).unwrap() < 0.001);
    assert_eq!(curve.value_at(4 * BAR), Some(1.0));
    assert_eq!(band.session.done_step_ids().len(), 2);
}

#[test]
fn a_point_between_beats_is_written_at_its_tick() {
    let mut band = strings_at_80();

    band.session.change_track(set_curve("Strings", CurveSetting::Volume, &[at("2.4.480", 25)])).unwrap();

    assert_eq!(band.points(Automated::Volume(band.strings)), vec![(BAR + 3 * BEAT + 480, 0.25)]);
}

#[test]
fn claude_adds_one_point_and_the_others_stay() {
    let mut band = strings_at_80();
    let volume = Automated::Volume(band.strings);
    band.session.change_track(set_curve("Strings", CurveSetting::Volume, &[at("1", 0), at("5", 80)])).unwrap();

    band.session.change_track(set_curve("Strings", CurveSetting::Volume, &[at("3.2", 20)])).unwrap();

    assert_eq!(band.points(volume), vec![(0, 0.0), (2 * BAR + BEAT, 0.2), (4 * BAR, 0.8)]);
}

#[test]
fn claude_moves_one_point_and_deletes_another_and_the_others_stay_each_one_step() {
    let mut band = strings_at_80();
    let volume = Automated::Volume(band.strings);
    band.session.change_track(set_curve("Strings", CurveSetting::Volume, &[at("1", 0), at("3", 50), at("5", 80), at("7", 100)])).unwrap();

    let moved = band.session.change_track(change_point("Strings", CurveSetting::Volume, &[at("3", 50), at("3.3", 60)])).unwrap();
    let deleted = band.session.change_track(change_point("Strings", CurveSetting::Volume, &[at("5.1.000", 80)])).unwrap();

    assert_eq!(moved.changes, vec!["Volume curve on \"Strings\": moved 50% at 3.1.000 to 60% at 3.3.000".to_string()]);
    assert_eq!(deleted.changes, vec!["Volume curve on \"Strings\": deleted 80% at 5.1.000".to_string()]);
    assert_eq!(band.points(volume), vec![(0, 0.0), (2 * BAR + 2 * BEAT, 0.6), (6 * BAR, 1.0)]);
    band.session.undo().unwrap();
    assert_eq!(band.points(volume), vec![(0, 0.0), (2 * BAR + 2 * BEAT, 0.6), (4 * BAR, 0.8), (6 * BAR, 1.0)]);
}

#[test]
fn claude_tells_a_jumps_two_points_apart_by_their_values() {
    let mut band = strings_at_80();
    let volume = Automated::Volume(band.strings);
    band.session.change_track(set_curve("Strings", CurveSetting::Volume, &[at("5", 0), at("5", 100)])).unwrap();

    band.session.change_track(change_point("Strings", CurveSetting::Volume, &[at("5", 100), at("5", 70)])).unwrap();
    band.session.change_track(change_point("Strings", CurveSetting::Volume, &[at("5", 0)])).unwrap();

    assert_eq!(band.points(volume), vec![(4 * BAR, 0.7)]);
}

#[test]
fn a_point_moved_onto_a_moment_with_one_point_makes_a_jump() {
    let mut band = strings_at_80();
    let volume = Automated::Volume(band.strings);
    band.session.change_track(set_curve("Strings", CurveSetting::Volume, &[at("1", 0), at("5", 100)])).unwrap();

    band.session.change_track(change_point("Strings", CurveSetting::Volume, &[at("1", 0), at("5", 0)])).unwrap();

    assert_eq!(band.points(volume), vec![(4 * BAR, 0.0), (4 * BAR, 1.0)]);
}

#[test]
fn no_points_clears_the_curve_as_one_step_with_a_card() {
    let mut band = strings_at_80();
    let volume = Automated::Volume(band.strings);
    band.session.change_track(set_curve("Strings", CurveSetting::Volume, &[at("1", 0), at("5", 80)])).unwrap();

    let cleared = band.session.change_track(set_curve("Strings", CurveSetting::Volume, &[])).unwrap();

    assert_eq!(cleared.changes, vec!["Cleared the volume curve on \"Strings\"".to_string()]);
    assert_eq!(band.points(volume), vec![]);
    band.session.undo().unwrap();
    assert_eq!(band.points(volume), vec![(0, 0.0), (4 * BAR, 0.8)]);
    let master = band.session.change_track(set_curve("", CurveSetting::MasterVolume, &[at("1", 50)])).unwrap();
    assert_eq!(master.changes, vec!["Master volume curve: 50% at 1.1.000".to_string()]);
    let master_cleared = band.session.change_track(set_curve("", CurveSetting::MasterVolume, &[])).unwrap();
    assert_eq!(master_cleared.changes, vec!["Cleared the master volume curve".to_string()]);
}

#[test]
fn a_value_out_of_range_an_unknown_track_a_moment_there_is_not_or_a_third_point_at_one_moment_are_refused_in_words() {
    let mut band = strings_at_80();

    assert_eq!(
        band.refusal(set_curve("Strings", CurveSetting::Volume, &[at("1", 0), at("5", 120)])),
        "nothing was changed: a volume curve's values are whole numbers from 0 to 100 (got 120 at 5.1.000)"
    );
    assert_eq!(
        band.refusal(set_curve("Strings", CurveSetting::Pan, &[at("1", -101)])),
        "nothing was changed: a pan curve's values are whole numbers from -100 to 100 (got -101 at 1.1.000)"
    );
    assert_eq!(
        band.refusal(set_curve("Strings", CurveSetting::Send, &[at("1", 101)])),
        "nothing was changed: a reverb send curve's values are whole numbers from 0 to 100 (got 101 at 1.1.000)"
    );
    assert_eq!(
        band.refusal(set_curve("", CurveSetting::MasterVolume, &[at("1", 101)])),
        "nothing was changed: a master volume curve's values are whole numbers from 0 to 100 (got 101 at 1.1.000)"
    );
    assert_eq!(
        band.refusal(set_curve("Choir", CurveSetting::Volume, &[at("1", 0)])),
        "nothing was changed: there is no track named \"Choir\". The tracks are: \"Synth\", \"Strings\"."
    );
    assert_eq!(
        band.refusal(set_curve("Strings", CurveSetting::Volume, &[at("5", 80), at("1", 0)])),
        "nothing was changed: a curve's points go in the order they are heard (1.1.000 comes after 5.1.000)"
    );
    assert_eq!(
        band.refusal(set_curve("Strings", CurveSetting::Volume, &[at("1001", 80)])),
        "nothing was changed: a curve's points are from 1.1.000 to 1000.1.000 (got 1001.1.000)"
    );
    assert_eq!(
        band.refusal(set_curve("Strings", CurveSetting::Volume, &[at("5", 0), at("5", 50), at("5", 100)])),
        "nothing was changed: at most two points share a moment, for a jump (got three at 5.1.000)"
    );
    for not_a_moment in ["bar 3", "3.5", "3.1.960", "0.1", ""] {
        assert_eq!(
            band.refusal(set_curve("Strings", CurveSetting::Volume, &[at(not_a_moment, 50)])),
            format!(
                "nothing was changed: a point's at is a moment written bar.beat.tick, such as 3.2.000 (3.2 and 3 are read too), \
                 bars from 1, beats 1 to 4 and ticks 0 to 959 (got \"{not_a_moment}\")"
            )
        );
    }
    assert_eq!(
        band.refusal(set_curve("Strings", CurveSetting::MasterVolume, &[at("1", 80)])),
        "nothing was changed: the master volume's curve belongs to no track: give track as \"\""
    );
    assert_eq!(band.refusal(set_curve("Strings", CurveSetting::Volume, &[])), "nothing was changed: the track is already as asked");
}

#[test]
fn a_curve_from_claude_keeps_an_open_proposal_open() {
    let mut band = strings_at_80();
    let open = open_proposal_on(&mut band.session, "Synth", 1);

    let made = band.session.change_track(set_curve("Strings", CurveSetting::Volume, &[at("1", 0), at("5", 80)])).unwrap();

    assert_eq!(made.proposal_set_aside, None);
    assert_eq!(band.session.proposal(), Some(&open));
}

#[test]
fn claude_is_told_each_curve_a_track_or_the_master_has_and_only_a_curves_ends_when_it_has_many_points() {
    let mut band = strings_at_80();
    band.session.change_track(set_curve("Strings", CurveSetting::Volume, &[at("1", 0), at("5", 80)])).unwrap();
    band.session.change_track(set_curve("Strings", CurveSetting::Pan, &[at("1", -50)])).unwrap();
    band.session.change_track(set_curve("", CurveSetting::MasterVolume, &[at("9", 100), at("10", 0)])).unwrap();
    let many: Vec<PointAsked> = (1..=9).map(|bar| at(&bar.to_string(), 10 * i64::from(bar))).collect();
    band.session.change_track(set_curve("Synth", CurveSetting::Send, &many)).unwrap();

    let overview = band.session.project().overview();

    assert!(overview.contains("volume 80%, volume curve 0% at 1.1.000 → 80% at 5.1.000, pan curve L50 at 1.1.000)"), "{overview}");
    assert!(overview.contains("reverb send curve of 9 points, 10 at 1.1.000 to 90 at 9.1.000"), "{overview}");
    assert!(overview.contains(" Master volume curve 100% at 9.1.000 → 0% at 10.1.000."), "{overview}");
}

#[test]
fn a_point_to_change_that_the_curve_has_not_or_a_move_onto_a_jump_is_refused_in_words() {
    let mut band = strings_at_80();
    band.session.change_track(set_curve("Strings", CurveSetting::Volume, &[at("1", 0), at("5", 0), at("5", 100)])).unwrap();

    assert_eq!(
        band.refusal(change_point("Strings", CurveSetting::Volume, &[at("1", 40)])),
        "nothing was changed: the volume curve on \"Strings\" has no point of 40% at 1.1.000 (it has 0% there)"
    );
    assert_eq!(
        band.refusal(change_point("Strings", CurveSetting::Volume, &[at("5", 50)])),
        "nothing was changed: the volume curve on \"Strings\" has no point of 50% at 5.1.000 (it has 0% and 100% there)"
    );
    assert_eq!(
        band.refusal(change_point("Strings", CurveSetting::Volume, &[at("3", 50)])),
        "nothing was changed: the volume curve on \"Strings\" has no point of 50% at 3.1.000 (it has none there)"
    );
    assert_eq!(
        band.refusal(change_point("Strings", CurveSetting::Volume, &[at("1", 0), at("5", 50)])),
        "nothing was changed: at most two points share a moment, for a jump (got three at 5.1.000)"
    );
    assert_eq!(
        band.refusal(change_point("Strings", CurveSetting::Volume, &[at("1", 0), at("2", 10), at("3", 20)])),
        "nothing was changed: change_point takes the point as it is, then, to move it, what it becomes; alone, it is deleted (got 3 points)"
    );
    assert_eq!(
        band.refusal(change_point("Strings", CurveSetting::Volume, &[at("1", 0), at("2", 120)])),
        "nothing was changed: a volume curve's values are whole numbers from 0 to 100 (got 120 at 2.1.000)"
    );
    assert_eq!(
        band.refusal(change_point("Choir", CurveSetting::Volume, &[at("1", 0)])),
        "nothing was changed: there is no track named \"Choir\". The tracks are: \"Synth\", \"Strings\"."
    );
}

#[test]
fn the_master_volumes_point_is_changed_with_track_given_as_empty() {
    let mut band = strings_at_80();
    band.session.change_track(set_curve("", CurveSetting::MasterVolume, &[at("1", 100), at("9", 0)])).unwrap();

    let moved = band.session.change_track(change_point("", CurveSetting::MasterVolume, &[at("9", 0), at("9.3", 0)])).unwrap();

    assert_eq!(moved.changes, vec!["Master volume curve: moved 0% at 9.1.000 to 0% at 9.3.000".to_string()]);
    assert_eq!(band.points(Automated::MasterVolume), vec![(0, 100.0), (8 * BAR + 2 * BEAT, 0.0)]);
}

#[test]
fn in_6_8_a_point_is_at_one_of_six_eighth_note_beats() {
    let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(6, 8));
    project.add_track_playing("Strings", Sound::Synth);
    let mut session = Session::new(project);

    session.change_track(set_curve("Strings", CurveSetting::Pan, &[at("2.6.479", 30)])).unwrap();
    let words = session.change_track(set_curve("Strings", CurveSetting::Pan, &[at("2.7", 30)])).unwrap_err().to_string();

    let strings = session.project().tracks()[1].id;
    assert_eq!(session.project().curve(Automated::Pan(strings)).unwrap().points()[0].tick, 6 * 480 + 5 * 480 + 479);
    assert_eq!(
        words,
        "nothing was changed: a point's at is a moment written bar.beat.tick, such as 3.2.000 (3.2 and 3 are read too), \
         bars from 1, beats 1 to 6 and ticks 0 to 479 (got \"2.7\")"
    );
}
