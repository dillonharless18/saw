use crate::common;

use common::{BAR, C4, E4, G4, QUARTER, add_a_quarter_by_hand, four_four_bars_long};
use saw_core::{BarsCopy, Command, CopyError, Session, Sound, TrackId, TrackKind};

const KICK: u8 = 36;

struct Band {
    session: Session,
    bass: TrackId,
    synth: TrackId,
    drums: TrackId,
}

fn a_bass_line_in_bars_1_to_4_and_an_empty_synth() -> Band {
    let mut project = four_four_bars_long(8);
    let bass = project.add_track_playing("Bass", Sound::Bass);
    let synth = project.add_track_playing("Synth", Sound::Synth);
    let drums = project.add_track_playing("Drums", Sound::DrumKit);
    let mut session = Session::new(project);
    for (pitch, bar) in [(C4, 0), (E4, 1), (G4, 2), (C4, 3)] {
        add_a_quarter_by_hand(&mut session, bass, pitch, bar * BAR);
    }
    add_a_quarter_by_hand(&mut session, drums, KICK, 0);
    session.edit(vec![Command::AddTrack { name: "Vocals".to_string(), kind: TrackKind::Audio }]).expect("an audio track can be added");
    Band { session, bass, synth, drums }
}

fn bars_1_to_4<'a>(track: &'a str, to_track: Option<&'a str>, to_start_bar: u32) -> BarsCopy<'a> {
    BarsCopy {
        track: Some(track),
        to_track,
        from_start_bar: 1,
        from_end_bar: 4,
        to_start_bar,
        to_beat: 0,
        times: 1,
        variation: None,
        into: None,
        summary: "",
        on_top: false,
    }
}

fn notes_on(s: &Session, track: TrackId) -> Vec<(u8, u64)> {
    s.project().timeline_notes().iter().filter(|n| n.track == track).map(|n| (n.pitch, n.start_tick)).collect()
}

#[test]
fn bars_1_to_4_of_the_bass_copied_to_the_synth_at_bar_1_go_on_the_synth_and_leave_the_bass_alone() {
    let mut band = a_bass_line_in_bars_1_to_4_and_an_empty_synth();
    let bass_before = notes_on(&band.session, band.bass);

    let copied = band.session.copy_bars(bars_1_to_4("Bass", Some("Synth"), 1)).unwrap();

    assert_eq!(copied.copied_from.as_deref(), Some("Bass"));
    assert_eq!(copied.filled, vec![("Synth".to_string(), 4)]);
    band.session.accept(copied.id).unwrap();
    assert_eq!(notes_on(&band.session, band.synth), bass_before);
    assert_eq!(notes_on(&band.session, band.bass), bass_before);
}

#[test]
fn a_copy_to_the_same_bars_of_another_track_is_not_refused_as_landing_on_itself() {
    let mut band = a_bass_line_in_bars_1_to_4_and_an_empty_synth();

    let copied = band.session.copy_bars(bars_1_to_4("Bass", Some("Synth"), 1));

    assert!(copied.is_ok(), "{copied:?}");
}

#[test]
fn a_copy_onto_the_same_bars_of_its_own_track_named_as_to_track_is_still_refused_as_landing_on_itself() {
    let mut band = a_bass_line_in_bars_1_to_4_and_an_empty_synth();

    let refused = band.session.copy_bars(bars_1_to_4("Bass", Some("Bass"), 1)).unwrap_err();

    assert!(matches!(refused, CopyError::OntoItself { .. }), "{refused:?}");
}

#[test]
fn a_copy_into_the_other_tracks_bars_replaces_only_what_starts_there_on_that_track() {
    let mut band = a_bass_line_in_bars_1_to_4_and_an_empty_synth();
    add_a_quarter_by_hand(&mut band.session, band.synth, G4, 4 * BAR);
    add_a_quarter_by_hand(&mut band.session, band.synth, G4, 2 * BAR);

    let copied = band.session.copy_bars(bars_1_to_4("Bass", Some("Synth"), 5)).unwrap();

    assert_eq!(copied.replaced, 1);
    band.session.accept(copied.id).unwrap();
    assert_eq!(notes_on(&band.session, band.synth), [(G4, 2 * BAR), (C4, 4 * BAR), (E4, 5 * BAR), (G4, 6 * BAR), (C4, 7 * BAR)]);
}

#[test]
fn a_copy_onto_an_audio_track_is_refused_in_the_words_every_note_write_there_gets() {
    let mut band = a_bass_line_in_bars_1_to_4_and_an_empty_synth();

    let refused = band.session.copy_bars(bars_1_to_4("Bass", Some("Vocals"), 5)).unwrap_err().to_string();

    assert_eq!(refused, "nothing was copied: \"Vocals\" is an audio track: it holds no notes, so it stays empty until audio is imported");
    assert!(band.session.proposal().is_none());
}

#[test]
fn a_copy_to_a_track_that_is_not_there_names_the_tracks_there_are() {
    let mut band = a_bass_line_in_bars_1_to_4_and_an_empty_synth();

    let refused = band.session.copy_bars(bars_1_to_4("Bass", Some("Strings"), 5)).unwrap_err();

    assert!(matches!(refused, CopyError::UnknownTrack { ref name, .. } if name == "Strings"), "{refused:?}");
}

#[test]
fn a_copy_from_a_pitched_track_onto_a_drum_kit_is_refused_saying_why() {
    let mut band = a_bass_line_in_bars_1_to_4_and_an_empty_synth();

    let refused = band.session.copy_bars(bars_1_to_4("Bass", Some("Drums"), 5)).unwrap_err().to_string();

    assert_eq!(
        refused,
        "nothing was copied: \"Bass\" plays pitches and \"Drums\" plays a drum kit, so its notes would be heard as \
         other sounds there. Copy between two pitched tracks or two drum tracks, or write the part for \"Drums\" with \
         write_notes."
    );
    assert!(band.session.proposal().is_none());
}

#[test]
fn a_copy_from_a_drum_kit_onto_a_pitched_track_is_refused_saying_why() {
    let mut band = a_bass_line_in_bars_1_to_4_and_an_empty_synth();

    let refused = band.session.copy_bars(bars_1_to_4("Drums", Some("Synth"), 5)).unwrap_err().to_string();

    assert_eq!(
        refused,
        "nothing was copied: \"Drums\" plays a drum kit and \"Synth\" plays pitches, so its notes would be heard as \
         other sounds there. Copy between two pitched tracks or two drum tracks, or write the part for \"Synth\" with \
         write_notes."
    );
    assert_eq!(notes_on(&band.session, band.drums), [(KICK, 0)]);
}

#[test]
fn a_copy_on_top_onto_another_track_adds_to_what_is_there() {
    let mut band = a_bass_line_in_bars_1_to_4_and_an_empty_synth();
    add_a_quarter_by_hand(&mut band.session, band.synth, G4, QUARTER);

    let copied = band.session.copy_bars(BarsCopy { on_top: true, ..bars_1_to_4("Bass", Some("Synth"), 1) }).unwrap();

    band.session.accept(copied.id).unwrap();
    assert_eq!(notes_on(&band.session, band.synth), [(C4, 0), (G4, QUARTER), (E4, BAR), (G4, 2 * BAR), (C4, 3 * BAR)]);
}

#[test]
fn a_copy_on_the_same_track_names_no_track_copied_from() {
    let mut band = a_bass_line_in_bars_1_to_4_and_an_empty_synth();

    let copied = band.session.copy_bars(bars_1_to_4("Bass", None, 5)).unwrap();

    assert_eq!(copied.copied_from, None);
}

#[test]
fn a_copy_of_every_track_onto_one_track_is_refused_in_words() {
    let mut band = a_bass_line_in_bars_1_to_4_and_an_empty_synth();

    let refused = band.session.copy_bars(BarsCopy { track: None, ..bars_1_to_4("", Some("Synth"), 5) }).unwrap_err().to_string();

    assert_eq!(
        refused,
        "nothing was copied: a copy of every track goes on those same tracks, so it cannot go onto \"Synth\". Copy one \
         track's bars to another track, naming both."
    );
}

#[test]
fn a_copy_to_another_track_starts_on_the_beat_asked_for() {
    let mut band = a_bass_line_in_bars_1_to_4_and_an_empty_synth();

    let copied = band.session.copy_bars(BarsCopy { to_beat: 3, from_end_bar: 1, ..bars_1_to_4("Bass", Some("Synth"), 5) }).unwrap();

    band.session.accept(copied.id).unwrap();
    assert_eq!(notes_on(&band.session, band.synth), [(C4, 4 * BAR + 2 * QUARTER)]);
}

#[test]
fn nothing_to_copy_to_another_track_names_both_tracks() {
    let mut band = a_bass_line_in_bars_1_to_4_and_an_empty_synth();

    let refused = band.session.copy_bars(BarsCopy { from_start_bar: 6, from_end_bar: 6, ..bars_1_to_4("Bass", Some("Synth"), 7) }).unwrap_err().to_string();

    assert!(refused.starts_with("nothing was copied: no notes start in bar 6 on the track \"Bass\", and none in bar 7 on the track \"Synth\" where they would go"), "{refused}");
}
