//! A track's sound: the synth, or the drum kit, whose notes are hits on its
//! pads. Observed through `Session` and `Project`.

mod common;

use common::{C4, SIXTEENTH};
use saw_core::{
    Command, CommandError, NoteRef, NotesWrite, PADS, Pad, Project, Session, Sound, TimeSignature, TrackId, Transform,
    TransformTarget,
};
use serde_json::{Value, json};

const HIT_VELOCITY: u8 = 100;

/// A session over a new project (one synth track) with a drum track added.
fn with_drums() -> (Session, TrackId) {
    let mut s = Session::new(Project::empty(TimeSignature::new(4, 4)));
    add(&mut s, "Drums", Sound::DrumKit).unwrap();
    let drums = s.project().tracks()[1].id;
    (s, drums)
}

fn add(s: &mut Session, name: &str, sound: Sound) -> Result<Vec<NoteRef>, CommandError> {
    s.edit(vec![Command::AddTrack {
        name: name.to_string(),
        sound,
    }])
}

/// Put a note of `pitch` at the start of `track`.
fn note_at(s: &mut Session, track: TrackId, pitch: u8) -> Result<Vec<NoteRef>, CommandError> {
    s.edit(vec![Command::AddNote {
        track,
        pitch,
        start_tick: 0,
        duration_ticks: SIXTEENTH,
        velocity: HIT_VELOCITY,
    }])
}

fn saved(p: &Project) -> Value {
    serde_json::from_str(&p.to_file_text()).unwrap()
}

#[test]
fn a_project_starts_with_a_synth_track_and_a_drum_track_can_be_added() {
    let (s, _) = with_drums();

    let sounds: Vec<Sound> = s.project().tracks().iter().map(|t| t.sound).collect();
    assert_eq!(sounds, [Sound::Synth, Sound::DrumKit]);
}

#[test]
fn a_new_track_is_named_for_its_sound() {
    assert_eq!(Sound::Synth.track_name(), "Synth");
    assert_eq!(Sound::DrumKit.track_name(), "Drums");

    let (s, _) = with_drums();
    assert_eq!(s.project().next_track_name(Sound::DrumKit.track_name()), "Drums 2");
}

#[test]
fn the_kit_has_eight_pads_on_eight_pitches_in_a_row_from_the_kick_up() {
    let names: Vec<&str> = PADS.iter().map(|pad| pad.name()).collect();
    assert_eq!(
        names,
        ["kick", "snare", "clap", "low tom", "mid tom", "high tom", "closed hat", "open hat"]
    );

    let pitches: Vec<u8> = PADS.iter().map(|pad| pad.pitch()).collect();
    let lowest = Pad::Kick.pitch();
    assert_eq!(pitches, (lowest..lowest + 8).collect::<Vec<u8>>());
    for pad in PADS {
        assert_eq!(Pad::at_pitch(pad.pitch()), Some(pad));
    }
    assert_eq!(Pad::at_pitch(lowest - 1), None);
    assert_eq!(Pad::at_pitch(Pad::OpenHat.pitch() + 1), None);
}

#[test]
fn a_hit_on_any_pad_can_be_put_on_a_drum_track() {
    let (mut s, drums) = with_drums();

    for pad in PADS {
        note_at(&mut s, drums, pad.pitch()).unwrap();
    }

    assert_eq!(s.project().timeline_notes().len(), PADS.len());
}

#[test]
fn a_note_that_is_on_no_pad_is_refused_on_a_drum_track_and_is_fine_on_a_synth() {
    let (mut s, drums) = with_drums();
    let synth = s.project().tracks()[0].id;

    let refused = note_at(&mut s, drums, C4).unwrap_err();

    assert_eq!(refused, CommandError::NotAPad(None));
    // The reason names every pad with the pitch its hits are written as, for whoever has to try again.
    let reason = refused.to_string();
    assert!(reason.contains("kick C2") && reason.contains("open hat G2"), "{reason}");
    assert!(s.project().timeline_notes().is_empty());
    note_at(&mut s, synth, C4).unwrap();
}

#[test]
fn a_hit_can_be_moved_to_another_pad_but_not_off_the_pads() {
    let (mut s, drums) = with_drums();
    let hit = note_at(&mut s, drums, Pad::OpenHat.pitch()).unwrap();

    let off_the_top = s.edit(vec![Command::MoveNotes {
        notes: hit.clone(),
        delta_ticks: 0,
        delta_pitch: 1,
    }]);
    assert_eq!(off_the_top.unwrap_err(), CommandError::NotAPad(Some(hit[0])));

    s.edit(vec![Command::MoveNotes {
        notes: hit,
        delta_ticks: 0,
        delta_pitch: -1,
    }])
    .unwrap();
    assert_eq!(s.project().timeline_notes()[0].pitch, Pad::ClosedHat.pitch());
}

#[test]
fn a_drum_track_is_not_transposed_even_to_another_pad() {
    let (mut s, drums) = with_drums();
    note_at(&mut s, drums, Pad::Kick.pitch()).unwrap();

    // Up one would make every kick a snare; up twelve would leave the pads.
    for semitones in [1, 12] {
        let refused = s
            .transform_notes(
                TransformTarget::Bars {
                    track: "Drums",
                    start_bar: 1,
                    end_bar: 1,
                },
                Transform::Transpose { semitones },
            )
            .unwrap_err();

        assert!(refused.to_string().contains("drum track"), "{refused}");
        assert!(s.proposal().is_none());
    }
}

#[test]
fn a_drum_tracks_hits_can_still_be_made_louder_or_quantised_by_a_transform() {
    let (mut s, drums) = with_drums();
    note_at(&mut s, drums, Pad::Kick.pitch()).unwrap();

    let target = TransformTarget::Bars {
        track: "Drums",
        start_bar: 1,
        end_bar: 1,
    };
    s.transform_notes(target, Transform::SetVelocity { velocity: 60 }).unwrap();

    assert!(s.proposal().is_some());
}

#[test]
fn notes_written_for_a_drum_track_off_its_pads_are_refused_with_the_reason() {
    let (mut s, _) = with_drums();

    let refused = s.write_notes(NotesWrite::new("Drums", 1, 1, "1.1.000 C4 1/16 v100")).unwrap_err();

    assert!(refused.to_string().contains("pads"), "{refused}");
    assert!(s.proposal().is_none());
}

#[test]
fn a_deleted_drum_track_comes_back_as_a_drum_track() {
    let (mut s, drums) = with_drums();
    note_at(&mut s, drums, Pad::Snare.pitch()).unwrap();

    s.edit(vec![Command::RemoveTrack { track: drums }]).unwrap();
    s.undo().unwrap();

    let back = &s.project().tracks()[1];
    assert_eq!((back.id, back.sound), (drums, Sound::DrumKit));
    assert_eq!(s.project().timeline_notes()[0].pitch, Pad::Snare.pitch());
}

#[test]
fn undoing_and_redoing_the_add_keeps_the_sound() {
    let (mut s, _) = with_drums();

    s.undo().unwrap();
    assert_eq!(s.project().tracks().len(), 1);
    s.redo().unwrap();

    assert_eq!(s.project().tracks()[1].sound, Sound::DrumKit);
}

#[test]
fn a_tracks_sound_is_saved_with_the_project_and_comes_back() {
    let (mut s, drums) = with_drums();
    note_at(&mut s, drums, Pad::Clap.pitch()).unwrap();

    let file = saved(s.project());
    assert_eq!(file["tracks"][0]["sound"], json!("synth"));
    assert_eq!(file["tracks"][1]["sound"], json!("drums"));

    let reopened = Project::from_file_text(&s.project().to_file_text()).unwrap();
    assert_eq!(&reopened, s.project());
}

#[test]
fn a_file_from_before_tracks_had_sounds_opens_with_synth_tracks() {
    let (s, _) = with_drums();
    let mut file = saved(s.project());
    for track in file["tracks"].as_array_mut().unwrap() {
        track.as_object_mut().unwrap().remove("sound");
    }

    let reopened = Project::from_file_text(&file.to_string()).unwrap();

    assert!(reopened.tracks().iter().all(|t| t.sound == Sound::Synth));
}

#[test]
fn a_file_with_a_sound_this_build_does_not_know_or_a_hit_on_no_pad_is_not_opened() {
    let (mut s, drums) = with_drums();
    note_at(&mut s, drums, Pad::Kick.pitch()).unwrap();

    let mut unknown = saved(s.project());
    unknown["tracks"][1]["sound"] = json!("theremin");
    assert!(Project::from_file_text(&unknown.to_string()).is_err());

    // The synth's file, with the drum track's sound given to a track holding a note on no pad.
    let synth = s.project().tracks()[0].id;
    note_at(&mut s, synth, C4).unwrap();
    let mut off_pad = saved(s.project());
    off_pad["tracks"][0]["sound"] = json!("drums");
    let refused = Project::from_file_text(&off_pad.to_string()).unwrap_err();
    assert!(refused.to_string().contains("pad"), "{refused}");
}

#[test]
fn claude_is_told_which_track_is_a_kit_and_which_pitch_is_which_pad() {
    let (mut s, drums) = with_drums();
    note_at(&mut s, drums, Pad::Snare.pitch()).unwrap();

    let read = s.project().read_region(1, 1).unwrap();

    assert!(read.contains("Track \"Drums\" (a drum kit: kick C2, snare C#2, clap D2,"), "{read}");
    assert!(!read.contains("Track \"Synth\" (a drum kit"), "{read}");
}
