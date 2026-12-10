use crate::common;

use common::{BAR, C4, EIGHTH, QUARTER, four_four_bars_long, quarter_note};
use saw_core::{Clip, Pad, Project, Session, Sound, Transform, TransformError, TransformTarget};

const G2: u8 = 43;
const A2: u8 = 45;
const HARDER: Transform = Transform::ChangeVelocity { amount: 10 };

fn a_beat_of_kick_snare_and_hats_over_two_bars_then_kicks_alone() -> Session {
    let mut project = four_four_bars_long(4);
    let track = project.add_track_playing("Drums", Sound::DrumKit);
    let bar = |at: u64| {
        vec![
            quarter_note(Pad::Kick.pitch(), at),
            quarter_note(Pad::ClosedHat.pitch(), at),
            quarter_note(Pad::ClosedHat.pitch(), at + EIGHTH),
            quarter_note(Pad::Snare.pitch(), at + QUARTER),
            quarter_note(Pad::OpenHat.pitch(), at + QUARTER + EIGHTH),
        ]
    };
    let mut notes = bar(0);
    notes.extend(bar(BAR));
    notes.extend([quarter_note(Pad::Kick.pitch(), 2 * BAR), quarter_note(Pad::Kick.pitch(), 3 * BAR)]);
    let clip = project.add_clip(Clip::midi(4 * BAR, notes).named("Beat"));
    project.place_clip(track, clip, 0);
    Session::new(project)
}

fn a_bass_of_g2s_and_a2s_in_bar_1() -> Session {
    let mut project = four_four_bars_long(4);
    let track = project.add_track("Bass");
    let notes = vec![quarter_note(G2, 0), quarter_note(A2, QUARTER), quarter_note(G2, 2 * QUARTER), quarter_note(C4, 3 * QUARTER)];
    let clip = project.add_clip(Clip::midi(BAR, notes).named("Line"));
    project.place_clip(track, clip, 0);
    Session::new(project)
}

fn drums(start_bar: u32, end_bar: u32, pitches: &str) -> TransformTarget<'_> {
    TransformTarget::Bars { track: "Drums", start_bar, end_bar, pitches }
}

fn bass_bar_1(pitches: &str) -> TransformTarget<'_> {
    TransformTarget::Bars { track: "Bass", start_bar: 1, end_bar: 1, pitches }
}

fn velocities_by_pitch(project: &Project) -> Vec<(u64, u8, u8)> {
    let mut notes: Vec<(u64, u8, u8)> = project.timeline_notes().iter().map(|n| (n.start_tick, n.pitch, n.velocity)).collect();
    notes.sort();
    notes
}

fn refused(s: &mut Session, target: TransformTarget) -> String {
    s.transform_notes(target, HARDER).map(|proposal| proposal.id).expect_err("refused").to_string()
}

#[test]
fn a_velocity_nudge_on_bars_1_to_2_of_a_beat_with_the_hats_named_changes_only_the_hat_hits() {
    let mut s = a_beat_of_kick_snare_and_hats_over_two_bars_then_kicks_alone();
    let before = velocities_by_pitch(s.project());
    let hats = [Pad::ClosedHat.pitch(), Pad::OpenHat.pitch()];

    s.transform_notes(drums(1, 2, "closed-hat, open-hat"), HARDER).unwrap();

    let after = velocities_by_pitch(&s.audible());
    let expected: Vec<(u64, u8, u8)> = before
        .iter()
        .map(|&(start, pitch, velocity)| if hats.contains(&pitch) && start < 2 * BAR { (start, pitch, velocity + 10) } else { (start, pitch, velocity) })
        .collect();
    assert_eq!(after, expected);
    assert_eq!(after.iter().zip(&before).filter(|(a, b)| a != b).count(), 6);
}

#[test]
fn every_g2_in_the_bass_is_nudged_and_no_other_pitch() {
    let mut s = a_bass_of_g2s_and_a2s_in_bar_1();
    let before = velocities_by_pitch(s.project());

    s.transform_notes(bass_bar_1("G2"), HARDER).unwrap();

    let changed: Vec<u8> = velocities_by_pitch(&s.audible()).iter().zip(&before).filter(|(a, b)| a != b).map(|(a, _)| a.1).collect();
    assert_eq!(changed, [G2, G2]);
}

#[test]
fn no_pitches_named_transforms_every_note_in_the_bars_as_before() {
    let mut s = a_bass_of_g2s_and_a2s_in_bar_1();

    let proposal = s.transform_notes(bass_bar_1(" , "), HARDER).unwrap();

    assert_eq!(proposal.variations[0].notes_changed(), 4);
}

#[test]
fn a_pitch_name_on_a_kit_is_refused_with_the_pads_and_nothing_is_proposed() {
    let mut s = a_beat_of_kick_snare_and_hats_over_two_bars_then_kicks_alone();

    let refusal = refused(&mut s, drums(1, 2, "closed-hat, G2"));

    assert!(refusal.starts_with("nothing was proposed: names that are not a pitch or pad here: 1. Name pitches"), "{refusal}");
    assert!(refusal.contains("`G2`: "), "{refusal}");
    assert!(refusal.contains("closed-hat"), "the kit's pads are listed: {refusal}");
    assert!(!refusal.contains("selected"), "{refusal}");
    assert!(s.proposal().is_none());
}

#[test]
fn a_pad_word_on_a_pitched_track_is_refused_in_notations_words() {
    let mut s = a_bass_of_g2s_and_a2s_in_bar_1();

    let refusal = refused(&mut s, bass_bar_1("G2, closed hat"));

    assert!(refusal.contains("`closed-hat`: `closed-hat` is a pad of the drum kit, and this is not a drum track"), "{refusal}");
    assert!(s.proposal().is_none());
}

#[test]
fn pitches_that_start_nowhere_in_those_bars_are_refused_as_nothing_to_transform() {
    let mut s = a_beat_of_kick_snare_and_hats_over_two_bars_then_kicks_alone();

    let refusal = refused(&mut s, drums(3, 4, "closed-hat, open-hat"));

    assert_eq!(
        refusal,
        "nothing was proposed: no closed-hat or open-hat starts in bars 3 to 4 of \"Drums\", so there is nothing to transform there; \
         what starts there: kick. Name one of those, or other bars"
    );
    assert!(s.proposal().is_none());
}

#[test]
fn a_pitch_named_in_bars_holding_no_notes_at_all_says_so() {
    let mut s = a_bass_of_g2s_and_a2s_in_bar_1();

    let refusal = refused(&mut s, TransformTarget::Bars { track: "Bass", start_bar: 2, end_bar: 2, pitches: "G2" });

    assert_eq!(
        refusal,
        "nothing was proposed: no G2 starts in bar 2 of \"Bass\", so there is nothing to transform there; no notes start there at all. Name other bars"
    );
}

#[test]
fn a_pad_named_beside_pads_that_are_there_is_named_as_starting_nowhere() {
    let s = a_beat_of_kick_snare_and_hats_over_two_bars_then_kicks_alone();

    let missed = s.project().pitches_starting_nowhere(drums(1, 2, "closed-hat, clap, low-tom")).unwrap();

    assert_eq!(missed, ["clap", "low-tom"]);
}

#[test]
fn nothing_is_named_as_starting_nowhere_when_every_name_is_there_or_none_is_given() {
    let s = a_bass_of_g2s_and_a2s_in_bar_1();
    let notes: Vec<_> = s.project().timeline_notes().iter().map(|n| n.id).collect();

    for target in [bass_bar_1("G2, A2"), bass_bar_1(""), TransformTarget::Notes(&notes)] {
        assert_eq!(s.project().pitches_starting_nowhere(target), Ok(Vec::new()), "{target:?}");
    }
}

#[test]
fn naming_pitches_leaves_the_bars_refusals_as_they_were() {
    let mut s = a_bass_of_g2s_and_a2s_in_bar_1();

    let refused = s.transform_notes(TransformTarget::Bars { track: "Keys", start_bar: 1, end_bar: 1, pitches: "G2" }, HARDER).map(|proposal| proposal.id);

    assert!(matches!(refused, Err(TransformError::UnknownTrack { .. })), "{refused:?}");
}
