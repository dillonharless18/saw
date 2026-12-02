mod common;

use common::{glide_ms_of, open_proposal_on};
use saw_core::{Command, HandStep, Project, Session, Sound, TimeSignature, TrackChange, TrackId, TrackKind};

struct Band {
    session: Session,
    bass: TrackId,
    synth: TrackId,
    drums: TrackId,
    vocals: TrackId,
}

fn a_bass_a_synth_a_kit_and_an_audio_track() -> Band {
    let mut project = Project::empty(TimeSignature::new(4, 4));
    let synth = project.tracks()[0].id;
    let bass = project.add_track_playing("Bass", Sound::Bass);
    let drums = project.add_track_playing("Drums", Sound::DrumKit);
    let mut session = Session::new(project);
    session.edit(vec![Command::AddTrack { name: "Vocals".to_string(), kind: TrackKind::Audio }]).unwrap();
    let vocals = session.project().tracks().iter().find(|t| t.name == "Vocals").unwrap().id;
    Band { session, bass, synth, drums, vocals }
}

fn set_glide(track: TrackId, ms: u64) -> Vec<Command> {
    vec![Command::SetGlideTime { track, ms }]
}

fn refused_by_hand(s: &mut Session, track: TrackId, ms: u64) -> String {
    let before = s.project().to_file_text();
    let refusal = s.edit(set_glide(track, ms)).expect_err("refused").to_string();
    assert_eq!(s.project().to_file_text(), before, "nothing changed");
    refusal
}

#[test]
fn setting_a_bass_tracks_glide_time_by_hand_is_one_undo_step() {
    let mut band = a_bass_a_synth_a_kit_and_an_audio_track();

    let touched = band.session.edit(set_glide(band.bass, 120)).unwrap();

    assert_eq!(touched, vec![], "a glide time touches no note");
    assert_eq!(glide_ms_of(band.session.project(), band.bass), 120);
    band.session.undo().unwrap();
    assert_eq!(glide_ms_of(band.session.project(), band.bass), 50);
    band.session.redo().unwrap();
    assert_eq!(glide_ms_of(band.session.project(), band.bass), 120);
}

#[test]
fn a_glide_time_of_0_and_of_1000_ms_are_both_taken() {
    let mut band = a_bass_a_synth_a_kit_and_an_audio_track();

    band.session.edit(set_glide(band.bass, 0)).unwrap();
    assert_eq!(glide_ms_of(band.session.project(), band.bass), 0);
    band.session.edit(set_glide(band.bass, 1000)).unwrap();
    assert_eq!(glide_ms_of(band.session.project(), band.bass), 1000);
}

#[test]
fn setting_the_glide_time_keeps_an_open_proposal_open_and_so_do_its_undo_and_redo() {
    let mut band = a_bass_a_synth_a_kit_and_an_audio_track();
    let open = open_proposal_on(&mut band.session, "Bass", 1);

    assert!(!band.session.would_set_aside(&HandStep::Edit(set_glide(band.bass, 120))));
    band.session.edit(set_glide(band.bass, 120)).unwrap();
    assert_eq!(band.session.proposal(), Some(&open));
    band.session.undo().unwrap();
    assert_eq!(band.session.proposal(), Some(&open));
    band.session.redo().unwrap();
    assert_eq!(band.session.proposal(), Some(&open));
    assert!(band.session.set_aside().is_empty());
}

#[test]
fn a_glide_time_is_refused_on_a_sound_that_plays_chords_a_drum_kit_and_an_audio_track() {
    let mut band = a_bass_a_synth_a_kit_and_an_audio_track();
    let (synth, drums, vocals) = (band.synth, band.drums, band.vocals);

    assert_eq!(
        refused_by_hand(&mut band.session, synth, 120),
        "\"Synth\" plays Synth, which does not play one note at a time, so it has no glide time to set"
    );
    assert_eq!(
        refused_by_hand(&mut band.session, drums, 120),
        "\"Drums\" plays Drums, which does not play one note at a time, so it has no glide time to set"
    );
    assert_eq!(refused_by_hand(&mut band.session, vocals, 120), "\"Vocals\" is an audio track, so it has no glide time to set");
}

#[test]
fn a_glide_time_outside_0_to_1000_ms_is_refused() {
    let mut band = a_bass_a_synth_a_kit_and_an_audio_track();
    let bass = band.bass;

    assert_eq!(
        refused_by_hand(&mut band.session, bass, 1001),
        "a glide time is a whole number of milliseconds from 0 to 1000 (got 1001)"
    );
    assert_eq!(glide_ms_of(band.session.project(), bass), 50);
}

#[test]
fn a_glide_time_kept_on_a_track_that_now_plays_chords_comes_back_with_its_sound() {
    let mut band = a_bass_a_synth_a_kit_and_an_audio_track();
    band.session.edit(set_glide(band.bass, 120)).unwrap();

    band.session.edit(vec![Command::SetTrackSound { track: band.bass, sound: Sound::Synth }]).unwrap();
    assert!(band.session.edit(set_glide(band.bass, 300)).is_err());
    band.session.edit(vec![Command::SetTrackSound { track: band.bass, sound: Sound::Bass }]).unwrap();

    assert_eq!(glide_ms_of(band.session.project(), band.bass), 120);
}

#[test]
fn claudes_glide_time_is_one_step_with_a_card_and_keeps_its_open_proposal() {
    let mut band = a_bass_a_synth_a_kit_and_an_audio_track();
    let open = open_proposal_on(&mut band.session, "Bass", 1);

    let made = band.session.change_track(TrackChange::SetGlide { track: "Bass", ms: 200 }).unwrap();

    assert_eq!(made.changes, vec!["The track \"Bass\" glides for 200 ms (it glided for 50 ms)".to_string()]);
    assert_eq!(made.proposal_set_aside, None);
    assert_eq!(band.session.proposal(), Some(&open));
    assert_eq!(glide_ms_of(band.session.project(), band.bass), 200);
    band.session.undo().unwrap();
    assert_eq!(glide_ms_of(band.session.project(), band.bass), 50);
}

#[test]
fn claudes_glide_time_is_refused_in_words_where_a_hand_one_is() {
    let mut band = a_bass_a_synth_a_kit_and_an_audio_track();
    let refusal = |s: &mut Session, track, ms| s.change_track(TrackChange::SetGlide { track, ms }).unwrap_err().to_string();

    assert_eq!(
        refusal(&mut band.session, "Synth", 200),
        "nothing was changed: \"Synth\" plays Synth, which does not play one note at a time, so it has no glide time to set"
    );
    assert_eq!(
        refusal(&mut band.session, "Vocals", 200),
        "nothing was changed: \"Vocals\" is an audio track, so it has no glide time to set"
    );
    assert_eq!(
        refusal(&mut band.session, "Bass", 1500),
        "nothing was changed: a glide time is a whole number of milliseconds from 0 to 1000 (got 1500)"
    );
    assert_eq!(refusal(&mut band.session, "Bass", 50), "nothing was changed: the track is already as asked");
    assert!(refusal(&mut band.session, "Keys", 50).starts_with("nothing was changed: there is no track named \"Keys\""));
}

#[test]
fn a_sub_bass_tracks_glide_time_is_set_by_hand_and_by_claude() {
    let mut project = Project::empty(TimeSignature::new(4, 4));
    let sub = project.add_track_playing("Boom", Sound::SubBass);
    let mut s = Session::new(project);

    s.edit(set_glide(sub, 120)).unwrap();
    assert_eq!(glide_ms_of(s.project(), sub), 120);
    let made = s.change_track(TrackChange::SetGlide { track: "Boom", ms: 300 }).unwrap();

    assert_eq!(made.changes, vec!["The track \"Boom\" glides for 300 ms (it glided for 120 ms)".to_string()]);
    assert_eq!(glide_ms_of(s.project(), sub), 300);
}
