use saw_core::{
    Automated, Command, ControlId, CurveEdit, ControlsOf, CurveSetting, PluginControl, PluginControls, PluginPlace, PluginRef, PluginsFound, PointAsked, Project, Session, StripKey,
    TimeSignature, TrackChange, TrackId, ValueAsked,
};

use crate::plugin_controls::{picked, plugin, ranged, held_at};

const BAR: u64 = 3840;
const FILTER: &str = "saw:filter";
const DELAY: &str = "au:aufx:Dlay:ACME";
const MODE: u32 = 0;
const CUTOFF: u32 = 1;
const WOBBLE_RATE: u32 = 3;
const DELAY_PLACE: usize = 1;
const DELAY_AS_CLAUDE_COUNTS: usize = DELAY_PLACE + 1;
const DELAY_TIME: u32 = 0;
const SHAPE: u32 = 5;

struct Keys {
    session: Session,
    keys: TrackId,
}

fn filter_controls() -> Vec<PluginControl> {
    vec![
        picked(MODE, "Mode", 0.0, &["Low-pass", "Band-pass", "High-pass"]),
        PluginControl { logarithmic: true, ..ranged(CUTOFF, "Cutoff", 20.0, 20_000.0, 20_000.0, "Hz") },
        ranged(2, "Resonance", 0.0, 100.0, 0.0, ""),
        picked(WOBBLE_RATE, "Wobble Rate", 0.0, &["Off", "1/1", "1/2", "1/4", "1/8", "1/16", "1/4T", "1/8T", "1/16T", "1/8."]),
    ]
}

fn filter_read(session: &Session, strip: StripKey, place: usize) -> ControlsOf {
    ControlsOf { held_in: held_at(session, strip, PluginPlace::Effect(place)), plugin: FILTER.to_string(), name: "Filter".to_string(), controls: filter_controls() }
}

fn delay_read(session: &Session, keys: TrackId) -> ControlsOf {
    ControlsOf {
        held_in: held_at(session, StripKey::Track(keys), PluginPlace::Effect(DELAY_PLACE)),
        plugin: DELAY.to_string(),
        name: "Fake Delay".to_string(),
        controls: vec![
            ranged(DELAY_TIME, "Delay Time", 0.0, 2.0, 1.0, "s"),
            PluginControl { least: 1.0, most: 4.0, ..picked(SHAPE, "Shape", 1.0, &["Sine", "Triangle", "Saw", "Square"]) },
        ],
    }
}

fn keys_with_a_filter_then_a_delay() -> Keys {
    let project = Project::empty_with_track_named("Keys", TimeSignature::new(4, 4));
    let keys = project.tracks()[0].id;
    let mut session = Session::new(project);
    let effect = |id: &str| Command::AddEffect { strip: StripKey::Track(keys), effect: PluginRef { id: id.to_string(), state: vec![1] } };
    session.edit(vec![effect(FILTER), effect(DELAY)]).expect("the effects go on the track");
    session.know_plugin_controls(PluginControls { read: vec![filter_read(&session, StripKey::Track(keys), 0), delay_read(&session, keys)] });
    Keys { session, keys }
}

fn at(position: &str, value: impl Into<ValueAsked>) -> PointAsked {
    PointAsked { at: position.to_string(), value: value.into(), bend: 0 }
}

fn on_knob<'a>(track: &'a str, place: usize, knob: &'a str, points: &'a [PointAsked]) -> TrackChange<'a> {
    TrackChange::SetCurve { track, setting: CurveSetting::Control, to: knob, place, points }
}

fn point_on_knob<'a>(knob: &'a str, points: &'a [PointAsked]) -> TrackChange<'a> {
    TrackChange::ChangePoint { track: "Keys", setting: CurveSetting::Control, to: knob, place: 1, points }
}

impl Keys {
    fn knob(&self, control: u32) -> Automated {
        self.knob_at(0, control)
    }

    fn knob_at(&self, place: usize, control: u32) -> Automated {
        let slot = self.session.project().strip(StripKey::Track(self.keys)).expect("the track's strip").effect_slots[place].id;
        Automated::Control { strip: StripKey::Track(self.keys), effect: slot, control: ControlId(control) }
    }

    fn positions(&self, control: u32) -> Vec<(u64, f32)> {
        self.positions_at(0, control)
    }

    fn positions_at(&self, place: usize, control: u32) -> Vec<(u64, f32)> {
        self.session.project().curve(self.knob_at(place, control)).map_or_else(Vec::new, |curve| curve.points().iter().map(|point| (point.tick, (point.value * 1000.0).round() / 1000.0)).collect())
    }

    fn card(&mut self, change: TrackChange) -> Vec<String> {
        self.session.change_track(change).expect("the curve is written").changes
    }

    fn refusal(&mut self, change: TrackChange) -> String {
        let steps = self.session.done_step_ids();
        let words = self.session.change_track(change).expect_err("the curve is refused").to_string();
        assert_eq!(self.session.done_step_ids(), steps, "a refusal makes no step");
        words
    }
}

#[test]
fn claude_opens_saws_filter_over_four_bars_in_hz_on_a_log_scale_with_a_card_naming_the_effect_and_knob_and_undo_takes_it_back() {
    let mut band = keys_with_a_filter_then_a_delay();

    let card = band.card(on_knob("Keys", 1, "cutoff", &[at("13", 200), at("17", "20000 Hz")]));

    assert_eq!(card, vec!["Cutoff curve of \"Filter\", effect 1 on \"Keys\": 200 Hz at 13.1.000 → 20000 Hz at 17.1.000"]);
    assert_eq!(band.positions(CUTOFF), vec![(12 * BAR, 0.333), (16 * BAR, 1.0)]);
    band.session.undo().expect("the curve undoes");
    assert_eq!(band.positions(CUTOFF), vec![]);
}

#[test]
fn claude_curves_a_plugins_knob_once_the_effect_above_it_is_removed_by_hand() {
    let mut band = keys_with_a_filter_then_a_delay();
    band.session.edit(vec![Command::RemoveEffect { strip: StripKey::Track(band.keys), place: 0 }]).expect("the filter is removed");

    let card = band.card(on_knob("Keys", 1, "Delay Time", &[at("1", 0), at("3", "1.5")]));

    assert_eq!(card, vec!["Delay Time curve of \"Fake Delay\", effect 1 on \"Keys\": 0 s at 1.1.000 \u{2192} 1.5 s at 3.1.000"]);
}

#[test]
fn claude_moves_a_point_of_a_knobs_curve_by_its_value_in_the_knobs_units_and_clears_the_curve_with_no_points() {
    let mut band = keys_with_a_filter_then_a_delay();
    band.card(on_knob("Keys", 1, "Cutoff", &[at("1", 200), at("5", 20_000)]));

    let moved = band.card(point_on_knob("Cutoff", &[at("5", 20_000), at("5", 2_000)]));
    assert_eq!(moved, vec!["Cutoff curve of \"Filter\", effect 1 on \"Keys\": moved 20000 Hz at 5.1.000 to 2000 Hz at 5.1.000"]);
    assert_eq!(band.positions(CUTOFF), vec![(0, 0.333), (4 * BAR, 0.667)]);

    let cleared = band.card(on_knob("Keys", 1, "Cutoff", &[]));
    assert_eq!(cleared, vec!["Cleared the Cutoff curve of \"Filter\", effect 1 on \"Keys\""]);
    assert_eq!(band.positions(CUTOFF), vec![]);
}

#[test]
fn claude_moves_a_point_the_user_drew_off_the_round_numbers_by_the_value_project_context_shows_and_undo_puts_it_back() {
    let mut band = keys_with_a_filter_then_a_delay();
    let drawn = 0.902_825;
    band.session.edit(vec![Command::EditCurve { of: band.knob(CUTOFF), edit: CurveEdit::Add { tick: 0, value: drawn } }]).expect("the user draws a point");
    let shown = band.session.plugin_controls_in_words();
    let value = shown.split("Cutoff curve ").nth(1).and_then(|rest| rest.split(" at ").next()).expect("the point in words").to_string();

    let moved = band.card(point_on_knob("Cutoff", &[at("1", value.as_str()), at("1", 400)]));

    assert_eq!(moved, vec![format!("Cutoff curve of \"Filter\", effect 1 on \"Keys\": moved {value} at 1.1.000 to 400 Hz at 1.1.000")]);
    band.session.undo().expect("the move undoes");
    assert_eq!(band.session.project().curve(band.knob(CUTOFF)).expect("the curve").points()[0].value, drawn);
}

#[test]
fn a_named_knob_takes_and_shows_its_names_each_at_its_own_step() {
    let mut band = keys_with_a_filter_then_a_delay();

    let card = band.card(on_knob("Keys", 1, "Wobble Rate", &[at("1", "1/4"), at("5", "1/16"), at("9", "Off")]));

    assert_eq!(card, vec!["Wobble Rate curve of \"Filter\", effect 1 on \"Keys\": 1/4 at 1.1.000 → 1/16 at 5.1.000 → Off at 9.1.000"]);
    assert_eq!(band.positions(WOBBLE_RATE), vec![(0, 0.333), (4 * BAR, 0.556), (8 * BAR, 0.0)]);
}

#[test]
fn project_context_lists_each_knobs_curve_in_its_units_under_its_effect() {
    let mut band = keys_with_a_filter_then_a_delay();
    band.card(on_knob("Keys", 1, "Cutoff", &[at("1", 200), at("5", 20_000)]));
    band.card(on_knob("Keys", 1, "Mode", &[at("1", "High-pass")]));

    let words = band.session.plugin_controls_in_words();

    assert!(words.contains("\"Filter\", effect 1 on \"Keys\": Mode curve High-pass at 1.1.000\n"), "{words}");
    assert!(words.contains("\"Filter\", effect 1 on \"Keys\": Cutoff curve 200 Hz at 1.1.000 → 20000 Hz at 5.1.000\n"), "{words}");
}

#[test]
fn a_knob_the_effect_does_not_have_is_refused_with_the_knobs_it_has() {
    let mut band = keys_with_a_filter_then_a_delay();

    assert_eq!(
        band.refusal(on_knob("Keys", 1, "Brightness", &[at("1", 50)])),
        "nothing was changed: \"Filter\", effect 1 on \"Keys\" has no knob \"Brightness\": give name one of Mode, Cutoff, Resonance and Wobble Rate"
    );
}

#[test]
fn a_value_outside_the_knobs_range_or_not_one_of_its_names_is_refused_with_what_it_takes() {
    let mut band = keys_with_a_filter_then_a_delay();

    assert_eq!(band.refusal(on_knob("Keys", 1, "Cutoff", &[at("1", 30_000)])), "nothing was changed: at 1.1.000, Cutoff goes from 20 to 20000 Hz, so it cannot be 30000.");
    assert_eq!(
        band.refusal(on_knob("Keys", 1, "Mode", &[at("1", 1)])),
        "nothing was changed: at 1.1.000, Mode is one of Low-pass, Band-pass, High-pass, not \"1\". A name goes in value as a string."
    );
    assert_eq!(
        band.refusal(on_knob("Keys", 1, "Wobble Rate", &[at("2", "1/3")])),
        "nothing was changed: at 2.1.000, Wobble Rate is one of Off, 1/1, 1/2, 1/4, 1/8, 1/16, 1/4T, 1/8T, 1/16T, 1/8., not \"1/3\". A name goes in value as a string."
    );
}

#[test]
fn a_curve_on_no_effect_or_on_an_effect_not_there_is_refused_with_what_to_do_instead() {
    let mut band = keys_with_a_filter_then_a_delay();

    assert!(band.refusal(on_knob("Keys", 0, "Cutoff", &[at("1", 200)])).starts_with("nothing was changed: a control curve moves a knob of an effect: give amount the effect's place"));
    assert_eq!(band.refusal(on_knob("Keys", 3, "Cutoff", &[at("1", 200)])), "nothing was changed: \"Keys\" has 2 effects, so it has no effect 3.");
}

#[test]
fn claude_writes_a_curve_on_a_plugins_knob_in_its_units_as_on_saws_own() {
    let mut band = keys_with_a_filter_then_a_delay();

    let card = band.card(on_knob("Keys", DELAY_AS_CLAUDE_COUNTS, "Delay Time", &[at("1", 0), at("3", "1.5 s")]));

    assert_eq!(card, vec!["Delay Time curve of \"Fake Delay\", effect 2 on \"Keys\": 0 s at 1.1.000 \u{2192} 1.5 s at 3.1.000"]);
    assert_eq!(band.positions_at(DELAY_PLACE, DELAY_TIME), vec![(0, 0.0), (2 * BAR, 0.75)]);
}

#[test]
fn a_plugins_named_knob_whose_range_starts_above_zero_keeps_each_name_on_its_own_step() {
    let mut band = keys_with_a_filter_then_a_delay();

    let card = band.card(on_knob("Keys", DELAY_AS_CLAUDE_COUNTS, "Shape", &[at("1", "Sine"), at("2", "Saw"), at("3", "Square")]));

    assert_eq!(card, vec!["Shape curve of \"Fake Delay\", effect 2 on \"Keys\": Sine at 1.1.000 \u{2192} Saw at 2.1.000 \u{2192} Square at 3.1.000"]);
    assert_eq!(band.positions_at(DELAY_PLACE, SHAPE), vec![(0, 0.0), (BAR, 0.667), (2 * BAR, 1.0)]);
    assert!(band.session.plugin_controls_in_words().contains("Shape curve Sine at 1.1.000 \u{2192} Saw at 2.1.000 \u{2192} Square at 3.1.000"));
}

#[test]
fn a_knob_in_hertz_takes_thousands_as_khz_or_k() {
    let mut band = keys_with_a_filter_then_a_delay();

    let card = band.card(on_knob("Keys", 1, "Cutoff", &[at("1", "2 kHz"), at("3", "20k")]));

    assert_eq!(card, vec!["Cutoff curve of \"Filter\", effect 1 on \"Keys\": 2000 Hz at 1.1.000 \u{2192} 20000 Hz at 3.1.000"]);
    assert_eq!(
        band.refusal(on_knob("Keys", DELAY_AS_CLAUDE_COUNTS, "Delay Time", &[at("1", "1k")])),
        "nothing was changed: at 1.1.000, Delay Time takes a number from 0 to 2 s, not \"1k\"."
    );
}

#[test]
fn removing_an_effect_names_on_the_card_the_curves_that_went_with_it_and_undo_brings_both_back() {
    let mut band = keys_with_a_filter_then_a_delay();
    band.card(on_knob("Keys", 1, "Cutoff", &[at("1", 200), at("5", 20_000)]));
    band.card(on_knob("Keys", 1, "Mode", &[at("1", "High-pass")]));
    band.card(on_knob("Keys", DELAY_AS_CLAUDE_COUNTS, "Delay Time", &[at("1", 1)]));
    let before = band.session.project().clone();

    let delay = band.card(TrackChange::RemoveEffect { track: "Keys", place: DELAY_PLACE, found: &PluginsFound::default() });
    let filter = band.card(TrackChange::RemoveEffect { track: "Keys", place: 0, found: &PluginsFound::default() });

    assert_eq!(delay, vec![format!("Removed the effect \"{DELAY}\" from place 2 on the track \"Keys\", with its Delay Time curve")]);
    assert_eq!(filter, vec![format!("Removed the effect \"{FILTER}\" from place 1 on the track \"Keys\", with its Mode and Cutoff curves")]);
    band.session.undo().expect("the filter comes back");
    band.session.undo().expect("the delay comes back");
    assert_eq!(band.session.project(), &before);
}

#[test]
fn an_effect_removed_before_its_knobs_were_read_counts_the_curves_that_went_and_one_with_none_says_nothing_of_curves() {
    let mut band = keys_with_a_filter_then_a_delay();
    band.card(on_knob("Keys", DELAY_AS_CLAUDE_COUNTS, "Delay Time", &[at("1", 1)]));
    band.session.know_plugin_controls(PluginControls::default());

    let delay = band.card(TrackChange::RemoveEffect { track: "Keys", place: DELAY_PLACE, found: &PluginsFound::default() });
    let filter = band.card(TrackChange::RemoveEffect { track: "Keys", place: 0, found: &PluginsFound::default() });

    assert_eq!(delay, vec![format!("Removed the effect \"{DELAY}\" from place 2 on the track \"Keys\", with its 1 curve")]);
    assert_eq!(filter, vec![format!("Removed the effect \"{FILTER}\" from place 1 on the track \"Keys\"")]);
}

#[test]
fn project_context_says_of_a_curve_on_a_knob_the_plugin_no_longer_offers_that_it_is_kept_and_not_played() {
    let mut band = keys_with_a_filter_then_a_delay();
    band.card(on_knob("Keys", DELAY_AS_CLAUDE_COUNTS, "Delay Time", &[at("1", 1)]));
    band.card(on_knob("Keys", DELAY_AS_CLAUDE_COUNTS, "Shape", &[at("1", "Saw")]));
    let keys = band.keys;
    let updated = ControlsOf { controls: vec![ranged(7, "Feedback", 0.0, 100.0, 20.0, "%")], ..delay_read(&band.session, keys) };
    band.session.know_plugin_controls(PluginControls { read: vec![filter_read(&band.session, StripKey::Track(keys), 0), updated] });

    let words = band.session.plugin_controls_in_words();

    assert!(words.contains("\"Fake Delay\", effect 2 on \"Keys\": 2 curves on knobs the plugin no longer offers, kept and not played\n"), "{words}");
    assert_eq!(
        band.refusal(on_knob("Keys", DELAY_AS_CLAUDE_COUNTS, "Delay Time", &[at("1", 1)])),
        "nothing was changed: \"Fake Delay\", effect 2 on \"Keys\" has no knob \"Delay Time\": give name one of Feedback"
    );
    assert_eq!(band.positions_at(DELAY_PLACE, DELAY_TIME), vec![(0, 0.5)], "the curve is kept");
}

#[test]
fn a_knob_curve_on_the_master_takes_track_empty() {
    let mut band = keys_with_a_filter_then_a_delay();
    band.session.edit(vec![Command::AddEffect { strip: StripKey::Master, effect: plugin(FILTER) }]).expect("the filter goes on the master");
    let keys = band.keys;
    band.session.know_plugin_controls(PluginControls { read: vec![filter_read(&band.session, StripKey::Track(keys), 0), filter_read(&band.session, StripKey::Master, 0)] });

    let card = band.card(on_knob("", 1, "Resonance", &[at("1", 0), at("3", 80)]));

    assert_eq!(card, vec!["Resonance curve of \"Filter\", effect 1 on the master: 0 at 1.1.000 → 80 at 3.1.000"]);
}
