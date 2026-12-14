use crate::common;

use common::open_proposal_on;
use saw_core::{Automated, PointAsked, CurveSetting, Project, Session, Sound, TimeSignature, TrackChange, TrackId, TrackSetting};

const BAR: u64 = 3840;

struct Band {
    session: Session,
    strings: TrackId,
}

fn strings_at_80() -> Band {
    let mut project = Project::empty(TimeSignature::new(4, 4));
    let strings = project.add_track_playing("Strings", Sound::Synth);
    let mut session = Session::new(project);
    session.set_track_setting(strings, TrackSetting::Volume(0.8)).unwrap();
    Band { session, strings }
}

fn at(bar: u32, value: i64) -> PointAsked {
    PointAsked { bar, value }
}

fn set_curve<'a>(track: &'a str, setting: CurveSetting, points: &'a [PointAsked]) -> TrackChange<'a> {
    TrackChange::SetCurve { track, setting, points }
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

    band.session.change_track(set_curve("Strings", CurveSetting::Volume, &[at(1, 0), at(5, 80)])).unwrap();

    assert_eq!(band.points(Automated::Volume(band.strings)), vec![(0, 0.0), (4 * BAR, 0.8)]);
    let curve = band.session.project().curve(Automated::Volume(band.strings)).unwrap();
    assert_eq!(curve.value_at(2 * BAR), Some(0.4));
}

#[test]
fn the_card_says_what_changed_in_words_and_undo_takes_it_back() {
    let mut band = strings_at_80();
    let volume = Automated::Volume(band.strings);

    let made = band.session.change_track(set_curve("Strings", CurveSetting::Volume, &[at(1, 0), at(5, 80)])).unwrap();

    assert_eq!(made.changes, vec!["Volume curve on \"Strings\": 0% at bar 1 → 80% at bar 5".to_string()]);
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

    assert_eq!(card(&mut band.session, "Strings", CurveSetting::Pan, &[at(1, -50), at(9, 50)]), vec!["Pan curve on \"Strings\": L50 at bar 1 → R50 at bar 9"]);
    assert_eq!(card(&mut band.session, "Strings", CurveSetting::Send, &[at(3, 40)]), vec!["Reverb send curve on \"Strings\": 40 at bar 3"]);
    assert_eq!(card(&mut band.session, "", CurveSetting::MasterVolume, &[at(1, 100), at(9, 0)]), vec!["Master volume curve: 100% at bar 1 → 0% at bar 9"]);
    assert_eq!(band.points(Automated::Pan(band.strings)), vec![(0, -50.0), (8 * BAR, 50.0)]);
    assert_eq!(band.points(Automated::ReverbSend(band.strings)), vec![(2 * BAR, 40.0)]);
    assert_eq!(band.points(Automated::MasterVolume), vec![(0, 100.0), (8 * BAR, 0.0)]);
}

#[test]
fn a_write_replaces_the_curve_from_its_first_bar_to_its_last_and_keeps_the_rest() {
    let mut band = strings_at_80();
    let volume = Automated::Volume(band.strings);
    band.session.change_track(set_curve("Strings", CurveSetting::Volume, &[at(1, 50), at(3, 60), at(9, 70), at(17, 80)])).unwrap();

    let made = band.session.change_track(set_curve("Strings", CurveSetting::Volume, &[at(2, 0), at(9, 100)])).unwrap();

    assert_eq!(made.changes, vec!["Volume curve on \"Strings\": 0% at bar 2 → 100% at bar 9 (in place of the 2 points it had in those bars)".to_string()]);
    assert_eq!(band.points(volume), vec![(0, 0.5), (BAR, 0.0), (8 * BAR, 1.0), (16 * BAR, 0.8)]);
}

#[test]
fn no_points_clears_the_curve_as_one_step_with_a_card() {
    let mut band = strings_at_80();
    let volume = Automated::Volume(band.strings);
    band.session.change_track(set_curve("Strings", CurveSetting::Volume, &[at(1, 0), at(5, 80)])).unwrap();

    let cleared = band.session.change_track(set_curve("Strings", CurveSetting::Volume, &[])).unwrap();

    assert_eq!(cleared.changes, vec!["Cleared the volume curve on \"Strings\"".to_string()]);
    assert_eq!(band.points(volume), vec![]);
    band.session.undo().unwrap();
    assert_eq!(band.points(volume), vec![(0, 0.0), (4 * BAR, 0.8)]);
    let master = band.session.change_track(set_curve("", CurveSetting::MasterVolume, &[at(1, 50)])).unwrap();
    assert_eq!(master.changes, vec!["Master volume curve: 50% at bar 1".to_string()]);
    let master_cleared = band.session.change_track(set_curve("", CurveSetting::MasterVolume, &[])).unwrap();
    assert_eq!(master_cleared.changes, vec!["Cleared the master volume curve".to_string()]);
}

#[test]
fn a_value_out_of_range_an_unknown_track_or_bars_out_of_order_are_refused_in_words() {
    let mut band = strings_at_80();

    assert_eq!(
        band.refusal(set_curve("Strings", CurveSetting::Volume, &[at(1, 0), at(5, 120)])),
        "nothing was changed: a volume curve's values are whole numbers from 0 to 100 (got 120 at bar 5)"
    );
    assert_eq!(
        band.refusal(set_curve("Strings", CurveSetting::Pan, &[at(1, -101)])),
        "nothing was changed: a pan curve's values are whole numbers from -100 to 100 (got -101 at bar 1)"
    );
    assert_eq!(
        band.refusal(set_curve("Strings", CurveSetting::Send, &[at(1, 101)])),
        "nothing was changed: a reverb send curve's values are whole numbers from 0 to 100 (got 101 at bar 1)"
    );
    assert_eq!(
        band.refusal(set_curve("", CurveSetting::MasterVolume, &[at(1, 101)])),
        "nothing was changed: a master volume curve's values are whole numbers from 0 to 100 (got 101 at bar 1)"
    );
    assert_eq!(
        band.refusal(set_curve("Choir", CurveSetting::Volume, &[at(1, 0)])),
        "nothing was changed: there is no track named \"Choir\". The tracks are: \"Synth\", \"Strings\"."
    );
    assert_eq!(
        band.refusal(set_curve("Strings", CurveSetting::Volume, &[at(5, 80), at(1, 0)])),
        "nothing was changed: a curve's points go in rising order of bar, one per bar (bar 1 comes after bar 5)"
    );
    assert_eq!(
        band.refusal(set_curve("Strings", CurveSetting::Volume, &[at(1001, 80)])),
        "nothing was changed: a curve's points are at bars 1 to 1000 (got bar 1001)"
    );
    assert_eq!(
        band.refusal(set_curve("Strings", CurveSetting::MasterVolume, &[at(1, 80)])),
        "nothing was changed: the master volume's curve belongs to no track: give track as \"\""
    );
    assert_eq!(band.refusal(set_curve("Strings", CurveSetting::Volume, &[])), "nothing was changed: the track is already as asked");
}

#[test]
fn a_curve_from_claude_keeps_an_open_proposal_open() {
    let mut band = strings_at_80();
    let open = open_proposal_on(&mut band.session, "Synth", 1);

    let made = band.session.change_track(set_curve("Strings", CurveSetting::Volume, &[at(1, 0), at(5, 80)])).unwrap();

    assert_eq!(made.proposal_set_aside, None);
    assert_eq!(band.session.proposal(), Some(&open));
}

#[test]
fn claude_is_told_each_curve_a_track_or_the_master_has_and_only_a_curves_ends_when_it_has_many_points() {
    let mut band = strings_at_80();
    band.session.change_track(set_curve("Strings", CurveSetting::Volume, &[at(1, 0), at(5, 80)])).unwrap();
    band.session.change_track(set_curve("Strings", CurveSetting::Pan, &[at(1, -50)])).unwrap();
    band.session.change_track(set_curve("", CurveSetting::MasterVolume, &[at(9, 100), at(10, 0)])).unwrap();
    let many: Vec<PointAsked> = (1..=9).map(|bar| at(bar, 10 * i64::from(bar))).collect();
    band.session.change_track(set_curve("Synth", CurveSetting::Send, &many)).unwrap();

    let overview = band.session.project().overview();

    assert!(overview.contains("volume 80%, volume curve 0% at 1.1.000 → 80% at 5.1.000, pan curve L50 at 1.1.000)"), "{overview}");
    assert!(overview.contains("reverb send curve of 9 points, 10 at 1.1.000 to 90 at 9.1.000"), "{overview}");
    assert!(overview.contains(" Master volume curve 100% at 9.1.000 → 0% at 10.1.000."), "{overview}");
}
