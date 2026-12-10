use crate::common;

use common::audio_takes::{Takes, a_synth_and_two_takes, claude};
use common::{BAR_9, refused_changing_nothing};
use saw_core::{ClipChange, ClipId, Command, ProjectSettings};

const BAR: u64 = common::BAR;

fn tempo(bpm: f64) -> ProjectSettings {
    ProjectSettings { tempo_bpm: Some(bpm), ..ProjectSettings::default() }
}

fn set_project(takes: &mut Takes, settings: ProjectSettings) -> Vec<String> {
    takes.session.set_project(settings).unwrap().changes
}

#[test]
fn at_a_slower_tempo_the_card_says_where_each_audio_clip_now_runs_out_before_its_end() {
    let mut takes = a_synth_and_two_takes();

    let changes = set_project(&mut takes, tempo(40.0));

    assert_eq!(
        changes,
        [
            "Tempo 120 → 40 bpm",
            "the audio clip \"Verse take\" (bars 1 to 4) on \"Vocals\" now runs out at bar 3.6 and is silent after it; it cannot be lengthened",
            "the audio clip \"Chorus take\" (bars 9 to 12) on \"Vocals\" now runs out at bar 11.6 and is silent after it; it cannot be lengthened",
        ]
    );
}

#[test]
fn at_a_faster_tempo_the_card_says_how_far_each_audio_clip_can_now_be_lengthened() {
    let mut takes = a_synth_and_two_takes();

    let changes = set_project(&mut takes, tempo(180.0));

    assert_eq!(
        changes,
        [
            "Tempo 120 → 180 bpm",
            "the audio clip \"Verse take\" (bars 1 to 4) on \"Vocals\" can now be lengthened up to bar 12, where its audio file ends",
            "the audio clip \"Chorus take\" (bars 9 to 12) on \"Vocals\" can now be lengthened up to bar 20, where its audio file ends",
        ]
    );
}

#[test]
fn an_audio_clip_its_audio_now_fills_exactly_cannot_be_lengthened_and_the_card_says_so() {
    let mut takes = a_synth_and_two_takes();

    let changes = set_project(&mut takes, tempo(60.0));

    assert_eq!(
        changes[1],
        "the audio clip \"Verse take\" (bars 1 to 4) on \"Vocals\" now ends where its audio does; it cannot be lengthened"
    );
}

#[test]
fn settings_that_leave_the_tempo_alone_say_nothing_of_audio_clips() {
    let mut takes = a_synth_and_two_takes();

    let changes = set_project(&mut takes, ProjectSettings { length_bars: Some(20), ..ProjectSettings::default() });

    assert_eq!(changes, ["Length 16 → 20 bars", "Cycle bars 1 to 16 → bars 1 to 20"]);
}

#[test]
fn a_small_tempo_change_moving_where_audio_runs_out_within_its_bar_is_said_too() {
    let mut takes = a_synth_and_two_takes();
    set_project(&mut takes, tempo(40.0));

    let changes = set_project(&mut takes, tempo(41.0));

    assert_eq!(changes[1], "the audio clip \"Verse take\" (bars 1 to 4) on \"Vocals\" now runs out at bar 3.7 and is silent after it; it cannot be lengthened");
}

#[test]
fn a_tempo_change_leaving_every_audio_clip_as_it_fits_says_nothing_of_them() {
    let mut takes = a_synth_and_two_takes();
    set_project(&mut takes, tempo(240.0));

    let changes = set_project(&mut takes, tempo(239.0));

    assert_eq!(changes, ["Tempo 240 → 239 bpm"]);
}

fn chorus_to(chorus: ClipId, end_bar: u64) -> Vec<Command> {
    vec![Command::ResizeClip { clip: chorus, start_tick: BAR_9, end_tick: end_bar * BAR }]
}

#[test]
fn after_a_slower_tempo_an_audio_clips_longest_length_shrinks_and_a_resize_past_it_is_refused() {
    let mut takes = a_synth_and_two_takes();
    takes.session.edit(chorus_to(takes.chorus, 15)).unwrap();
    takes.session.undo().unwrap();

    set_project(&mut takes, tempo(80.0));
    let by_hand = refused_changing_nothing(&mut takes.session, chorus_to(takes.chorus, 15));
    let by_claude = claude(&mut takes, ClipChange::Resize { track: "Vocals", bar: 9, start_bar: None, end_bar: Some(15) });
    let to_its_new_longest = takes.session.edit(chorus_to(takes.chorus, 14));

    let refused = "the audio clip \"Chorus take\" (bars 9 to 12) on \"Vocals\" cannot end after bar 14, where its audio file ends";
    assert_eq!(by_hand, refused);
    assert_eq!(by_claude.unwrap_err(), format!("nothing was changed: {refused}"));
    assert!(to_its_new_longest.is_ok());
}
