use saw_core::{Automated, CurveSetting, PointAsked, Project, Session, Sound, TimeSignature, TrackChange, TrackId, TrackSetting, ramp_value};

const BAR: u64 = 3840;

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

fn bent(position: &str, value: i64, bend: i64) -> PointAsked {
    PointAsked { at: position.to_string(), value: value.into(), bend }
}

fn at(position: &str, value: i64) -> PointAsked {
    bent(position, value, 0)
}

fn set_curve<'a>(points: &'a [PointAsked]) -> TrackChange<'a> {
    TrackChange::SetCurve { track: "Strings", setting: CurveSetting::Volume, to: "", place: 0, points }
}

fn change_point<'a>(points: &'a [PointAsked]) -> TrackChange<'a> {
    TrackChange::ChangePoint { track: "Strings", setting: CurveSetting::Volume, to: "", place: 0, points }
}

impl Band {
    fn volume(&self) -> Automated {
        Automated::Volume(self.strings)
    }

    fn points(&self) -> Vec<(u64, f32, f32)> {
        self.session.project().curve(self.volume()).map_or_else(Vec::new, |curve| curve.points().iter().map(|p| (p.tick, p.value, p.bend)).collect())
    }

    fn value_at(&self, tick: u64) -> Option<f32> {
        self.session.project().curve(self.volume()).and_then(|curve| curve.value_at(tick))
    }

    fn refusal(&mut self, change: TrackChange) -> String {
        let steps = self.session.done_step_ids();
        let words = self.session.change_track(change).unwrap_err().to_string();
        assert_eq!(self.session.done_step_ids(), steps, "a refusal makes no step");
        words
    }
}

#[test]
fn claudes_slow_fade_in_that_starts_gently_is_bent_down_and_playback_follows_the_bend() {
    let mut band = strings_at_80();

    band.session.change_track(set_curve(&[bent("1", 0, -50), at("5", 80)])).unwrap();

    assert_eq!(band.points(), vec![(0, 0.0, -0.5), (4 * BAR, 0.8, 0.0)]);
    let half_way = band.value_at(2 * BAR).unwrap();
    assert_eq!(half_way, ramp_value(0.0, 0.8, -0.5, 0.5));
    assert!(half_way < 0.4 / 2.0, "starts gently: {half_way} is well under the straight line's 0.4");
}

#[test]
fn the_card_says_the_ramp_is_bent_and_undo_takes_it_back() {
    let mut band = strings_at_80();

    let made = band.session.change_track(set_curve(&[bent("1", 0, -50), bent("5", 80, 25), at("9", 0)])).unwrap();

    assert_eq!(
        made.changes,
        vec!["Volume curve on \"Strings\": 0% at 1.1.000 (ramp bent down 50%) → 80% at 5.1.000 (ramp bent up 25%) → 0% at 9.1.000".to_string()]
    );
    band.session.undo().unwrap();
    assert_eq!(band.points(), vec![]);
    band.session.redo().unwrap();
    assert_eq!(band.points(), vec![(0, 0.0, -0.5), (4 * BAR, 0.8, 0.25), (8 * BAR, 0.0, 0.0)]);
}

#[test]
fn claude_bends_one_ramp_with_change_point_and_straightens_it_again_each_one_step() {
    let mut band = strings_at_80();
    band.session.change_track(set_curve(&[at("1", 0), at("5", 80)])).unwrap();

    let bending = band.session.change_track(change_point(&[at("1", 0), bent("1", 0, 40)])).unwrap();
    assert_eq!(bending.changes, vec!["Volume curve on \"Strings\": bent the ramp from 0% at 1.1.000 up 40%".to_string()]);
    assert_eq!(band.points(), vec![(0, 0.0, 0.4), (4 * BAR, 0.8, 0.0)]);

    let straightening = band.session.change_track(change_point(&[bent("1", 0, 40), at("1", 0)])).unwrap();
    assert_eq!(straightening.changes, vec!["Volume curve on \"Strings\": straightened the ramp from 0% at 1.1.000".to_string()]);
    assert_eq!(band.points(), vec![(0, 0.0, 0.0), (4 * BAR, 0.8, 0.0)]);

    band.session.undo().unwrap();
    assert_eq!(band.points(), vec![(0, 0.0, 0.4), (4 * BAR, 0.8, 0.0)]);
    band.session.undo().unwrap();
    assert_eq!(band.points(), vec![(0, 0.0, 0.0), (4 * BAR, 0.8, 0.0)]);
}

#[test]
fn a_point_claude_moves_takes_the_bend_it_is_given_in_one_step() {
    let mut band = strings_at_80();
    band.session.change_track(set_curve(&[bent("1", 0, 30), at("5", 80)])).unwrap();

    let moved = band.session.change_track(change_point(&[at("1", 0), bent("2", 10, -60)])).unwrap();

    assert_eq!(moved.changes, vec!["Volume curve on \"Strings\": moved 0% at 1.1.000 to 10% at 2.1.000 (ramp bent down 60%)".to_string()]);
    assert_eq!(band.points(), vec![(BAR, 0.1, -0.6), (4 * BAR, 0.8, 0.0)]);
    band.session.undo().unwrap();
    assert_eq!(band.points(), vec![(0, 0.0, 0.3), (4 * BAR, 0.8, 0.0)]);
}

#[test]
fn a_point_moved_with_its_bend_said_again_keeps_it_and_the_card_says_the_move_with_its_bend() {
    let mut band = strings_at_80();
    band.session.change_track(set_curve(&[bent("1", 0, 30), at("5", 80)])).unwrap();

    let moved = band.session.change_track(change_point(&[at("1", 0), bent("2", 0, 30)])).unwrap();

    assert_eq!(moved.changes, vec!["Volume curve on \"Strings\": moved 0% at 1.1.000 to 0% at 2.1.000 (ramp bent up 30%)".to_string()]);
    assert_eq!(band.points(), vec![(BAR, 0.0, 0.3), (4 * BAR, 0.8, 0.0)]);
}

#[test]
fn a_bent_point_moved_with_no_bend_has_its_ramp_straightened_and_the_card_says_so() {
    let mut band = strings_at_80();
    band.session.change_track(set_curve(&[bent("1", 0, 30), at("5", 80)])).unwrap();

    let moved = band.session.change_track(change_point(&[at("1", 0), at("2", 0)])).unwrap();

    assert_eq!(moved.changes, vec!["Volume curve on \"Strings\": moved 0% at 1.1.000 to 0% at 2.1.000, its ramp straightened".to_string()]);
    assert_eq!(band.points(), vec![(BAR, 0.0, 0.0), (4 * BAR, 0.8, 0.0)]);
}

#[test]
fn claude_is_told_the_bends_of_a_curve() {
    let mut band = strings_at_80();
    band.session.change_track(set_curve(&[bent("1", 0, -50), at("5", 80)])).unwrap();

    let overview = band.session.project().overview();

    assert!(overview.contains("volume curve 0% at 1.1.000 (ramp bent down 50%) → 80% at 5.1.000"), "{overview}");
}

#[test]
fn claude_is_told_the_bends_at_the_ends_of_a_long_curve() {
    let mut band = strings_at_80();
    let mut many: Vec<PointAsked> = (1..=9).map(|bar| at(&bar.to_string(), 10 * i64::from(bar))).collect();
    many[0].bend = 20;
    band.session.change_track(set_curve(&many)).unwrap();

    let overview = band.session.project().overview();

    assert!(overview.contains("volume curve of 9 points, 10% at 1.1.000 (ramp bent up 20%) to 90% at 9.1.000"), "{overview}");
}

#[test]
fn a_bend_out_of_range_or_with_no_ramp_to_shape_is_refused_in_words() {
    let mut band = strings_at_80();
    band.session.change_track(set_curve(&[at("1", 0), at("5", 80)])).unwrap();

    assert_eq!(
        band.refusal(set_curve(&[bent("1", 0, 120), at("5", 80)])),
        "nothing was changed: a ramp's bend is a whole number from -100 to 100, 0 straight (got 120 at 1.1.000)"
    );
    assert_eq!(
        band.refusal(set_curve(&[at("1", 0), bent("9", 80, 50)])),
        "nothing was changed: a bend shapes the ramp from a point to the next, and no ramp leaves 80% at 9.1.000 \
         (it is the curve's last point, or the first of a jump)"
    );
    assert_eq!(
        band.refusal(set_curve(&[bent("3", 0, 50), at("3", 100)])),
        "nothing was changed: a bend shapes the ramp from a point to the next, and no ramp leaves 0% at 3.1.000 \
         (it is the curve's last point, or the first of a jump)"
    );
    assert_eq!(
        band.refusal(change_point(&[at("5", 80), bent("5", 80, 20)])),
        "nothing was changed: a bend shapes the ramp from a point to the next, and no ramp leaves 80% at 5.1.000 \
         (it is the curve's last point, or the first of a jump)"
    );
    assert_eq!(
        band.refusal(change_point(&[at("1", 0), bent("1", 0, -101)])),
        "nothing was changed: a ramp's bend is a whole number from -100 to 100, 0 straight (got -101 at 1.1.000)"
    );
}

#[test]
fn the_last_point_of_a_write_bends_the_ramp_to_a_point_after_the_write() {
    let mut band = strings_at_80();
    band.session.change_track(set_curve(&[at("1", 0), at("9", 80)])).unwrap();

    band.session.change_track(set_curve(&[bent("3", 40, 70)])).unwrap();

    assert_eq!(band.points(), vec![(0, 0.0, 0.0), (2 * BAR, 0.4, 0.7), (8 * BAR, 0.8, 0.0)]);
}
