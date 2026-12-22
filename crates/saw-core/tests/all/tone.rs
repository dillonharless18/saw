use crate::common;

use common::{new_session, saved_json};
use saw_core::{DrumShares, DrumsAtEachTempo, Fold, Grid, Key, LensAccepted, LensId, OCTAVE_BANDS, Project, ProjectLens, SettingsError, Tone, ToneAccepted, ToneExample, ToneKey, ToneReading, ToneSwing};
use serde_json::json;

const STEPS: usize = 16;

fn example(bpm: f64) -> ToneExample {
    ToneExample {
        seconds: 30.0,
        tempo_bpm: Some(bpm),
        key: None,
        swing: None,
        drums: DrumsAtEachTempo::default(),
        integrated_lufs: Some(-9.0),
        crest_db: Some(8.0),
        centroid_hz: Some(1_900.0),
        bands_db: vec![Some(-20.0); OCTAVE_BANDS],
    }
}

fn in_key(bpm: f64, root: u8, minor: bool, strength: f64) -> ToneExample {
    ToneExample { key: Some(ToneKey { root, minor, strength, relative_strength: strength * 0.9 }), ..example(bpm) }
}

fn swung(bpm: f64, step: Grid, percent: f64) -> ToneExample {
    ToneExample { swing: Some(ToneSwing { step, percent }), ..example(bpm) }
}

fn kick_on(steps: &[usize]) -> DrumShares {
    let mut low = vec![0.0; STEPS];
    for step in steps {
        low[*step] = 1.0;
    }
    DrumShares { low, mid: vec![0.0; STEPS], high: vec![0.0; STEPS] }
}

fn with_drums(bpm: f64, as_read: &[usize], half: &[usize], double: &[usize]) -> ToneExample {
    ToneExample { drums: DrumsAtEachTempo { as_read: Some(kick_on(as_read)), half: Some(kick_on(half)), double: Some(kick_on(double)) }, ..example(bpm) }
}

fn selected_bpm(reading: &ToneReading) -> Option<f64> {
    reading.tempo_selected.map(|at| reading.tempo[at].bpm)
}

fn bpm_of(reading: &ToneReading, group: usize, fold: Fold) -> f64 {
    reading.tempo.iter().find(|choice| choice.group == group && choice.fold == fold).expect("the choice is offered").bpm
}

fn a_tone() -> Tone {
    Tone::new(vec![in_key(92.0, 9, true, 0.8)], None).unwrap()
}

#[test]
fn one_example_gives_its_own_tempo_selected_with_its_half_and_double_beside_it() {
    let reading = ToneReading::of(&[example(92.0)]);

    assert_eq!(selected_bpm(&reading), Some(92.0));
    assert_eq!(bpm_of(&reading, 0, Fold::Half), 46.0);
    assert_eq!(bpm_of(&reading, 0, Fold::Double), 184.0);
}

#[test]
fn tempos_within_four_percent_agree_and_combine_to_their_median() {
    let reading = ToneReading::of(&[example(90.0), example(92.0), example(93.0)]);

    assert_eq!(reading.tempo.iter().filter(|choice| choice.fold == Fold::AsRead).count(), 1);
    assert_eq!(selected_bpm(&reading), Some(92.0));
    assert_eq!(reading.tempo[reading.tempo_selected.unwrap()].examples, vec![0, 1, 2]);
}

#[test]
fn an_example_read_at_double_folds_onto_the_octave_most_examples_read_whatever_order_they_came_in() {
    for order in [[92.0, 184.0, 93.0], [184.0, 92.0, 93.0], [93.0, 92.0, 184.0]] {
        let reading = ToneReading::of(&order.map(example));

        assert_eq!(selected_bpm(&reading), Some(92.0), "{order:?}");
        assert_eq!(reading.tempo[reading.tempo_selected.unwrap()].examples.len(), 3, "{order:?}");
    }
}

#[test]
fn examples_that_disagree_make_groups_the_larger_selected() {
    let reading = ToneReading::of(&[example(92.0), example(140.0), example(93.0), example(141.0), example(91.0)]);

    assert_eq!(selected_bpm(&reading), Some(92.0));
    assert_eq!(bpm_of(&reading, 1, Fold::AsRead), 140.5);
    assert_eq!(reading.tempo.iter().find(|choice| choice.group == 1).unwrap().examples, vec![1, 3]);
}

#[test]
fn a_tie_selects_no_tempo() {
    let reading = ToneReading::of(&[example(92.0), example(140.0)]);

    assert_eq!(reading.tempo_selected, None);
    assert_eq!(reading.tempo.iter().filter(|choice| choice.fold == Fold::AsRead).count(), 2);
}

#[test]
fn tempos_past_what_a_project_holds_are_not_offered() {
    let reading = ToneReading::of(&[example(200.0)]);

    assert!(reading.tempo.iter().all(|choice| choice.bpm <= 300.0), "{:?}", reading.tempo);
    assert!(reading.tempo.iter().any(|choice| choice.fold == Fold::Half));
}

#[test]
fn drum_habits_come_with_each_tempo_choice_from_each_examples_own_grid_at_that_tempo() {
    let reading = ToneReading::of(&[with_drums(92.0, &[0], &[0, 8], &[4]), with_drums(184.0, &[2], &[0], &[6])]);

    let at = |fold: Fold| reading.tempo.iter().find(|choice| choice.fold == fold).unwrap().drums.clone().unwrap();
    let kicks = |fold: Fold| at(fold).low.iter().map(|step| step.share).collect::<Vec<_>>();
    let mut as_read = vec![0.0; STEPS];
    as_read[0] = 1.0;
    assert_eq!(kicks(Fold::AsRead), as_read, "92 as read and 184 halved both put the kick on 1");
    let mut half = vec![0.0; STEPS];
    half[0] = 1.0;
    half[8] = 1.0;
    assert_eq!(kicks(Fold::Half), half, "46: the first's half grid; the second would need a quarter, so it is left out");
    assert_eq!(at(Fold::Half).examples, vec![0]);
}

#[test]
fn a_step_hit_in_fewer_than_half_the_examples_is_faint() {
    let reading = ToneReading::of(&[with_drums(92.0, &[0], &[], &[]), with_drums(92.0, &[0], &[], &[]), with_drums(92.0, &[0, 6], &[], &[])]);

    let drums = reading.tempo[reading.tempo_selected.unwrap()].drums.clone().unwrap();
    assert!(!drums.low[0].faint);
    assert!(drums.low[6].faint);
    assert!((drums.low[6].share - 1.0 / 3.0).abs() < 1e-9);
}

#[test]
fn the_key_most_examples_read_is_selected_with_its_relative_beside_it() {
    let reading = ToneReading::of(&[in_key(92.0, 9, true, 0.8), in_key(92.0, 0, false, 0.7), in_key(92.0, 9, true, 0.6)]);

    let selected = &reading.key[reading.key_selected.unwrap()];
    assert_eq!(selected.key(), Key::new(9, "minor").unwrap());
    assert_eq!(selected.examples, vec![0, 2]);
    assert_eq!(selected.relative(), Key::new(0, "major").unwrap());
    assert_eq!(reading.key[1].key(), Key::new(0, "major").unwrap());
}

#[test]
fn a_tie_in_keys_selects_none_and_lists_the_stronger_first() {
    let reading = ToneReading::of(&[in_key(92.0, 9, true, 0.5), in_key(92.0, 2, false, 0.9)]);

    assert_eq!(reading.key_selected, None);
    assert_eq!(reading.key[0].key(), Key::new(2, "major").unwrap());
}

#[test]
fn swing_within_eight_points_combines_to_its_median_with_its_range() {
    let reading = ToneReading::of(&[swung(92.0, Grid::Sixteenth, 56.0), swung(92.0, Grid::Sixteenth, 58.0), swung(92.0, Grid::Sixteenth, 61.0), swung(92.0, Grid::Eighth, 66.0)]);

    let selected = &reading.swing[reading.swing_selected.unwrap()];
    assert_eq!((selected.step, selected.percent, selected.low, selected.high), (Grid::Sixteenth, 58.0, 56.0, 61.0));
    assert_eq!(reading.swing.len(), 2);
}

#[test]
fn swung_eighths_read_at_double_tempo_are_sixteenths_at_the_tempo_the_others_read() {
    let reading = ToneReading::of(&[swung(92.0, Grid::Sixteenth, 60.0), swung(92.0, Grid::Sixteenth, 62.0), swung(184.0, Grid::Eighth, 61.0)]);

    assert_eq!(reading.swing.len(), 1);
    assert_eq!(reading.swing[0].examples, vec![0, 1, 2]);
}

#[test]
fn loudness_and_brightness_combine_to_their_median_and_range() {
    let loud = |lufs: f64| ToneExample { integrated_lufs: Some(lufs), ..example(92.0) };
    let reading = ToneReading::of(&[loud(-10.0), loud(-8.0), loud(-9.5)]);

    let lufs = reading.integrated_lufs.unwrap();
    assert_eq!((lufs.median, lufs.low, lufs.high), (-9.5, -10.0, -8.0));
    assert_eq!(reading.centroid_hz.unwrap().median, 1_900.0);
    assert_eq!(reading.bands_db, vec![Some(-20.0); OCTAVE_BANDS]);
}

#[test]
fn a_tone_takes_one_to_eight_examples_of_sound_numbers() {
    assert!(Tone::new(Vec::new(), None).is_err());
    assert!(Tone::new(vec![example(92.0); 9], None).is_err());
    assert!(Tone::new(vec![example(92.0); 8], None).is_ok());
    assert!(Tone::new(vec![example(f64::NAN)], None).is_err());
    assert!(Tone::new(vec![example(92.0)], Some(ToneSwing { step: Grid::Quarter, percent: 60.0 })).is_err());
    assert!(Tone::new(vec![example(92.0)], Some(ToneSwing { step: Grid::Eighth, percent: 80.0 })).is_err());
}

#[test]
fn accepting_sets_tempo_key_tone_and_lens_in_one_step_that_undo_takes_back_together() {
    let mut s = new_session();
    let before = s.project().clone();
    let jazz = LensId::new("jazz").unwrap();

    s.accept_tone(ToneAccepted { tempo_bpm: Some(92.0), key: Some(Key::new(9, "minor").unwrap()), lens: LensAccepted::Set(Some(ProjectLens::from(jazz.clone()))), tone: a_tone() }).unwrap();

    assert_eq!(s.project().tempo_bpm(), 92.0);
    assert_eq!(s.project().key(), Some(Key::new(9, "minor").unwrap()));
    assert_eq!(s.project().lens(), Some(&ProjectLens::from(jazz.clone())));
    assert_eq!(s.project().tone(), Some(&a_tone()));
    s.undo().unwrap();
    assert_eq!(s.project(), &before);
    s.redo().unwrap();
    assert_eq!(s.project().lens(), Some(&ProjectLens::from(jazz.clone())));
}

#[test]
fn rows_left_unticked_are_left_as_they_were() {
    let mut s = new_session();
    let tempo = s.project().tempo_bpm();

    s.accept_tone(ToneAccepted { tempo_bpm: None, key: None, lens: LensAccepted::Unchanged, tone: a_tone() }).unwrap();

    assert_eq!(s.project().tempo_bpm(), tempo);
    assert_eq!(s.project().key(), None);
    assert_eq!(s.project().tone(), Some(&a_tone()));
}

#[test]
fn a_lens_picked_by_hand_after_the_tone_stays_outside_undo() {
    let mut s = new_session();
    s.accept_tone(ToneAccepted { tempo_bpm: None, key: None, lens: LensAccepted::Unchanged, tone: a_tone() }).unwrap();

    s.set_lens(Some(LensId::new("jazz").unwrap().into()));
    s.undo().unwrap();

    assert_eq!(s.project().tone(), None);
    assert_eq!(s.project().lens(), Some(&LensId::new("jazz").unwrap().into()));
}

#[test]
fn the_tone_is_saved_with_numbers_only_and_comes_back() {
    let mut s = new_session();
    let tone = Tone::new(vec![with_drums(92.0, &[0], &[0], &[0])], Some(ToneSwing { step: Grid::Sixteenth, percent: 58.0 })).unwrap();
    s.accept_tone(ToneAccepted { tempo_bpm: None, key: None, lens: LensAccepted::Unchanged, tone: tone.clone() }).unwrap();

    let file = saved_json(s.project());
    let back = Project::from_file_text(&file.to_string()).unwrap();

    assert_eq!(back.tone(), Some(&tone));
    assert_eq!(file["tone"]["measuredWith"], json!(1));
    assert_eq!(file["tone"]["swing"], json!({ "step": "1/16", "percent": 58.0 }));
    assert_eq!(file["tone"]["examples"][0].get("name"), None);
}

#[test]
fn no_tone_is_left_out_of_the_file_and_a_damaged_one_opens_as_none() {
    let file = saved_json(&Project::demo());
    assert_eq!(file.get("tone"), None);

    let mut damaged = file.clone();
    damaged["tone"] = json!({ "examples": [], "swing": null, "measuredWith": 1 });
    let opened = Project::from_file_text(&damaged.to_string()).unwrap();

    assert_eq!(opened.tone(), None);
}

#[test]
fn drum_habits_combine_every_example_each_on_its_own_grid_whatever_its_tempo() {
    let reading = ToneReading::of(&[with_drums(92.0, &[0], &[], &[]), with_drums(93.0, &[0], &[], &[]), with_drums(140.0, &[0, 8], &[], &[])]);

    let drums = reading.tempo[reading.tempo_selected.unwrap()].drums.clone().unwrap();
    assert_eq!(drums.examples, vec![0, 1, 2]);
    assert!((drums.low[8].share - 1.0 / 3.0).abs() < 1e-9);
}

fn a_swung_tone() -> Tone {
    Tone::new(vec![example(92.0)], Some(ToneSwing { step: Grid::Sixteenth, percent: 58.0 })).unwrap()
}

fn with_tone(tone: Tone) -> saw_core::Session {
    let mut s = new_session();
    s.accept_tone(ToneAccepted { tempo_bpm: None, key: None, lens: LensAccepted::Unchanged, tone }).unwrap();
    s
}

#[test]
fn the_tones_swing_is_kept_switched_on() {
    let s = with_tone(a_swung_tone());

    let tone = s.project().tone().unwrap();
    assert!(tone.swing_on());
    assert_eq!(tone.swing(), Some(ToneSwing { step: Grid::Sixteenth, percent: 58.0 }));
}

#[test]
fn switching_the_tones_swing_off_and_on_is_a_step_each_that_undo_takes_back() {
    let mut s = with_tone(a_swung_tone());

    s.set_tone_swing_on(false).unwrap();
    assert!(!s.project().tone().unwrap().swing_on());
    assert_eq!(s.project().tone().unwrap().swing(), Some(ToneSwing { step: Grid::Sixteenth, percent: 58.0 }));
    s.set_tone_swing_on(true).unwrap();
    assert!(s.project().tone().unwrap().swing_on());

    s.undo().unwrap();
    assert!(!s.project().tone().unwrap().swing_on());
    s.undo().unwrap();
    assert!(s.project().tone().unwrap().swing_on());
}

#[test]
fn the_switch_is_refused_with_no_swing_kept_and_says_so_when_it_is_already_so() {
    let mut no_tone = new_session();
    let mut no_swing = with_tone(a_tone());
    let mut swung = with_tone(a_swung_tone());

    assert!(matches!(no_tone.set_tone_swing_on(false), Err(SettingsError::NoToneSwing)));
    assert!(matches!(no_swing.set_tone_swing_on(false), Err(SettingsError::NoToneSwing)));
    assert!(matches!(swung.set_tone_swing_on(true), Err(SettingsError::ToneSwingAlready { on: true })));
    assert!(SettingsError::ToneSwingAlready { on: true }.to_string().contains("the tone's swing is already switched on"));
    assert!(SettingsError::NoToneSwing.to_string().contains("no swing as the tone's"));
}

#[test]
fn the_switch_is_saved_and_a_tone_saved_before_it_opens_switched_on() {
    let mut s = with_tone(a_swung_tone());
    s.set_tone_swing_on(false).unwrap();

    let mut file = saved_json(s.project());
    assert_eq!(file["tone"]["swingOn"], json!(false));
    assert!(!Project::from_file_text(&file.to_string()).unwrap().tone().unwrap().swing_on());

    file["tone"].as_object_mut().unwrap().remove("swingOn");
    assert!(Project::from_file_text(&file.to_string()).unwrap().tone().unwrap().swing_on());
}

#[test]
fn accepting_a_tone_again_with_its_swing_switches_the_swing_back_on() {
    let mut s = with_tone(a_swung_tone());
    s.set_tone_swing_on(false).unwrap();

    s.accept_tone(ToneAccepted { tempo_bpm: None, key: None, lens: LensAccepted::Unchanged, tone: a_swung_tone() }).unwrap();

    assert!(s.project().tone().unwrap().swing_on());
}
