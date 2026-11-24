//! A track's sound: the synth, or the drum kit, whose notes are hits on its
//! pads. Observed through `Session` and `Project`.

mod common;

use common::{C4, SIXTEENTH};
use saw_core::{
    Command, CommandError, NoteRef, NotesWrite, PADS, Pad, Project, SOUNDS, Session, Sound, TimeSignature, TrackId, Transform,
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

fn set_sound(s: &mut Session, track: TrackId, sound: Sound) -> Result<Vec<NoteRef>, CommandError> {
    s.edit(vec![Command::SetTrackSound { track, sound }])
}

fn sound_of(s: &Session, track: TrackId) -> Sound {
    s.project().tracks().iter().find(|t| t.id == track).unwrap().sound
}

#[test]
fn the_sounds_are_one_list_each_with_a_word_and_a_name() {
    let listed: Vec<(&str, &str)> = SOUNDS.iter().map(|sound| (sound.id(), sound.track_name())).collect();
    assert_eq!(
        listed,
        [
            ("synth", "Synth"),
            ("bass", "Bass"),
            ("sub-bass", "Sub bass"),
            ("epiano", "Electric piano"),
            ("organ", "Organ"),
            ("bell", "Bell"),
            ("warm-pad", "Warm pad"),
            ("strings", "Strings"),
            ("pluck", "Pluck"),
            ("lead", "Lead"),
            ("brass", "Brass"),
            ("flute", "Flute"),
            ("alto-sax", "Alto sax"),
            ("tenor-sax", "Tenor sax"),
            ("baritone-sax", "Baritone sax"),
            ("drums", "Drums")
        ]
    );

    for sound in SOUNDS {
        assert_eq!(Sound::with_id(sound.id()), Some(sound));
    }
}

#[test]
fn only_the_kit_keeps_its_notes_to_pads() {
    let kits: Vec<Sound> = SOUNDS.into_iter().filter(|sound| sound.is_kit()).collect();
    assert_eq!(kits, [Sound::DrumKit]);
    assert!(Sound::Bass.plays(C4));
}

#[test]
fn a_bass_track_can_be_added_and_holds_any_note() {
    let mut s = Session::new(Project::empty(TimeSignature::new(4, 4)));
    add(&mut s, "Bass", Sound::Bass).unwrap();
    let bass = s.project().tracks()[1].id;

    note_at(&mut s, bass, C4).unwrap();

    assert_eq!(sound_of(&s, bass), Sound::Bass);
    assert_eq!(s.project().timeline_notes()[0].sound, Sound::Bass);
}

#[test]
fn a_tracks_sound_can_be_changed_as_one_undo_step() {
    let mut s = Session::new(Project::empty(TimeSignature::new(4, 4)));
    let track = s.project().tracks()[0].id;
    note_at(&mut s, track, C4).unwrap();

    set_sound(&mut s, track, Sound::Bass).unwrap();
    assert_eq!(sound_of(&s, track), Sound::Bass);
    assert_eq!(s.project().timeline_notes()[0].sound, Sound::Bass);

    s.undo().unwrap();
    assert_eq!(sound_of(&s, track), Sound::Synth);
    assert_eq!(s.project().timeline_notes().len(), 1, "the undo took back the sound and nothing else");

    s.redo().unwrap();
    assert_eq!(sound_of(&s, track), Sound::Bass);
}

#[test]
fn choosing_the_sound_a_track_already_has_is_not_an_undo_step() {
    let mut s = Session::new(Project::empty(TimeSignature::new(4, 4)));
    let track = s.project().tracks()[0].id;

    set_sound(&mut s, track, Sound::Synth).unwrap();

    assert!(s.done_step_ids().is_empty());
}

#[test]
fn an_empty_track_can_become_a_kit_and_go_back() {
    let mut s = Session::new(Project::empty(TimeSignature::new(4, 4)));
    let track = s.project().tracks()[0].id;

    set_sound(&mut s, track, Sound::DrumKit).unwrap();
    assert_eq!(sound_of(&s, track), Sound::DrumKit);
    assert_eq!(note_at(&mut s, track, C4), Err(CommandError::NotAPad(None)));

    set_sound(&mut s, track, Sound::Bass).unwrap();
    assert_eq!(sound_of(&s, track), Sound::Bass);
}

#[test]
fn a_track_with_notes_is_not_changed_to_or_from_a_kit_and_the_reason_is_given() {
    let (mut s, drums) = with_drums();
    let synth = s.project().tracks()[0].id;
    // A pitch that is also a pad's: refused all the same, since it would mean something else.
    note_at(&mut s, synth, Pad::Kick.pitch()).unwrap();
    note_at(&mut s, drums, Pad::Kick.pitch()).unwrap();

    let to_kit = set_sound(&mut s, synth, Sound::DrumKit).unwrap_err();
    let from_kit = set_sound(&mut s, drums, Sound::Bass).unwrap_err();

    assert_eq!(to_kit, CommandError::SoundChangeNeedsNoNotes { track: synth });
    assert_eq!(from_kit, CommandError::SoundChangeNeedsNoNotes { track: drums });
    assert_eq!(
        to_kit.to_string(),
        "a track's sound can only be changed to or from the drum kit while the track has no notes: \
         its notes would mean something else. Delete its notes first, or add a new track"
    );
    assert_eq!(sound_of(&s, synth), Sound::Synth);
    assert_eq!(sound_of(&s, drums), Sound::DrumKit);
}

#[test]
fn the_sound_of_a_track_that_is_not_there_is_not_changed() {
    let mut s = Session::new(Project::empty(TimeSignature::new(4, 4)));
    let nowhere = TrackId(99);

    assert_eq!(set_sound(&mut s, nowhere, Sound::Bass), Err(CommandError::UnknownTrack(nowhere)));
}

#[test]
fn a_changed_sound_is_saved_with_the_project_and_comes_back() {
    let mut s = Session::new(Project::empty(TimeSignature::new(4, 4)));
    let track = s.project().tracks()[0].id;
    set_sound(&mut s, track, Sound::Bass).unwrap();

    assert_eq!(saved(s.project())["tracks"][0]["sound"], json!("bass"));
    let reopened = Project::from_file_text(&s.project().to_file_text()).unwrap();
    assert_eq!(reopened.tracks()[0].sound, Sound::Bass);
}

#[test]
fn claude_is_told_which_track_is_a_bass() {
    let mut s = Session::new(Project::empty(TimeSignature::new(4, 4)));
    add(&mut s, "Low end", Sound::Bass).unwrap();
    let (synth, bass) = (s.project().tracks()[0].id, s.project().tracks()[1].id);
    note_at(&mut s, synth, C4).unwrap();
    note_at(&mut s, bass, C4).unwrap();

    let read = s.project().read_region(1, 1).unwrap();

    assert!(read.contains("Track \"Low end\" (a bass)"), "{read}");
    assert!(!read.contains("Track \"Synth\" (a"), "{read}");
}

#[test]
fn each_sound_says_which_rows_an_empty_track_of_it_shows() {
    const C3_TO_B4: (u8, u8) = (48, 71);
    const E1_TO_D_SHARP_3: (u8, u8) = (28, 51);

    assert_eq!(Sound::Synth.home_range(), C3_TO_B4);
    assert_eq!(Sound::Bass.home_range(), E1_TO_D_SHARP_3, "two octaves up from the bass guitar's lowest note");
    assert_eq!(Sound::DrumKit.home_range(), (Pad::Kick.pitch(), Pad::OpenHat.pitch()));
}

#[test]
fn notes_hidden_beyond_the_end_of_the_project_still_keep_a_track_from_becoming_a_kit() {
    let mut s = Session::new(Project::empty(TimeSignature::new(4, 4)));
    let track = s.project().tracks()[0].id;
    let last_bar = s.project().length_ticks() - SIXTEENTH;
    s.edit(vec![Command::AddNote {
        track,
        pitch: C4,
        start_tick: last_bar,
        duration_ticks: SIXTEENTH,
        velocity: HIT_VELOCITY,
    }])
    .unwrap();
    s.edit(vec![Command::SetLength { bars: 1 }]).unwrap();
    assert!(s.project().timeline_notes().is_empty(), "the note is hidden");

    let refused = set_sound(&mut s, track, Sound::DrumKit);

    assert_eq!(refused, Err(CommandError::SoundChangeNeedsNoNotes { track }));
}

#[test]
fn changing_a_tracks_sound_rejects_an_open_proposal_as_any_edit_by_hand_does() {
    let mut s = Session::new(Project::empty(TimeSignature::new(4, 4)));
    let track = s.project().tracks()[0].id;
    s.write_notes(NotesWrite::new("Synth", 1, 1, "1.1.000 C4 1/16 v100")).unwrap();

    set_sound(&mut s, track, Sound::Bass).unwrap();

    assert!(s.proposal().is_none());
    assert!(s.project().timeline_notes().is_empty());
}

#[test]
fn every_sound_can_be_chosen_for_a_track_undone_saved_and_opened() {
    for sound in SOUNDS {
        let mut s = Session::new(Project::empty(TimeSignature::new(4, 4)));
        let track = s.project().tracks()[0].id;

        set_sound(&mut s, track, sound).unwrap();
        assert_eq!(sound_of(&s, track), sound);
        assert_eq!(saved(s.project())["tracks"][0]["sound"], json!(sound.id()));
        let reopened = Project::from_file_text(&s.project().to_file_text()).unwrap();
        assert_eq!(reopened.tracks()[0].sound, sound);

        if sound != Sound::Synth {
            s.undo().unwrap();
            assert_eq!(sound_of(&s, track), Sound::Synth, "undoing the change to {sound:?}");
        }
    }
}

#[test]
fn every_sound_has_a_word_and_a_name_of_its_own_and_a_new_track_can_be_named_for_it() {
    for (n, sound) in SOUNDS.iter().enumerate() {
        for other in &SOUNDS[n + 1..] {
            assert_ne!(sound.id(), other.id());
            assert_ne!(sound.track_name(), other.track_name());
        }
        let mut s = Session::new(Project::empty(TimeSignature::new(4, 4)));
        let name = s.project().next_track_name(sound.track_name());
        add(&mut s, &name, *sound).unwrap();
        assert_eq!(s.project().tracks()[1].sound, *sound);
    }
}

#[test]
fn claude_is_told_what_each_track_plays_unless_it_is_the_synth() {
    let mut s = Session::new(Project::empty(TimeSignature::new(4, 4)));
    add(&mut s, "Keys", Sound::ElectricPiano).unwrap();
    add(&mut s, "Wash", Sound::WarmPad).unwrap();
    add(&mut s, "Harp", Sound::Pluck).unwrap();
    add(&mut s, "Tune", Sound::Lead).unwrap();
    for track in s.project().tracks().to_vec() {
        note_at(&mut s, track.id, C4).unwrap();
    }

    let read = s.project().read_region(1, 1).unwrap();

    assert!(read.contains("Track \"Keys\" (an electric piano)"), "{read}");
    assert!(read.contains("Track \"Wash\" (a warm pad: a soft held synth sound)"), "{read}");
    assert!(read.contains("Track \"Harp\" (a plucked synth sound)"), "{read}");
    assert!(read.contains("Track \"Tune\" (a lead synth sound)"), "{read}");
    assert!(!read.contains("Track \"Synth\" ("), "{read}");
}

#[test]
fn a_track_with_notes_can_change_between_any_two_sounds_for_pitches() {
    let mut s = Session::new(Project::empty(TimeSignature::new(4, 4)));
    let track = s.project().tracks()[0].id;
    note_at(&mut s, track, C4).unwrap();

    for sound in SOUNDS.into_iter().filter(|sound| !sound.is_kit()) {
        set_sound(&mut s, track, sound).unwrap();
        assert_eq!(s.project().timeline_notes()[0].sound, sound);
    }
}

#[test]
fn claude_is_told_what_every_sound_but_the_synth_is() {
    for sound in SOUNDS.into_iter().filter(|sound| *sound != Sound::Synth && !sound.is_kit()) {
        let mut s = Session::new(Project::empty(TimeSignature::new(4, 4)));
        add(&mut s, "Other", sound).unwrap();
        let other = s.project().tracks()[1].id;
        note_at(&mut s, other, C4).unwrap();

        let read = s.project().read_region(1, 1).unwrap();

        assert!(read.contains("Track \"Other\" (a"), "{sound:?}: {read}");
    }
    let mut s = Session::new(Project::empty(TimeSignature::new(4, 4)));
    add(&mut s, "Horn", Sound::TenorSax).unwrap();
    let horn = s.project().tracks()[1].id;
    note_at(&mut s, horn, C4).unwrap();
    assert!(s.project().read_region(1, 1).unwrap().contains("Track \"Horn\" (a tenor sax)"));
}

#[test]
fn the_low_instruments_open_low_and_each_sax_lower_than_the_one_before() {
    assert_eq!(Sound::SubBass.home_range(), Sound::Bass.home_range());
    let lowest_row = |sound: Sound| sound.home_range().0;
    assert!(lowest_row(Sound::Flute) > lowest_row(Sound::AltoSax));
    assert!(lowest_row(Sound::AltoSax) > lowest_row(Sound::TenorSax));
    assert!(lowest_row(Sound::TenorSax) > lowest_row(Sound::BaritoneSax));
    for sound in SOUNDS.into_iter().filter(|sound| !sound.is_kit()) {
        let (low, high) = sound.home_range();
        assert_eq!(high - low + 1, 24, "{sound:?} opens on two octaves of rows");
    }
}
