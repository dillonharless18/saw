use crate::common;

use common::{C4, G4, SIXTEENTH, gliding_for, new_session, saved_json, summary};
use saw_core::{
    Command, CommandError, Lyric, NoteRef, NotesWrite, PADS, Pad, Project, SOUNDS, Session, Sound, TrackId, TrackKind, TrackSetting, Transform,
    TransformError, TransformTarget,
};
use serde_json::json;

const HIT_VELOCITY: u8 = 100;
const BASS_IN_WORDS: &str = "a bass that plays one note at a time and glides into a note that starts before the one before it ends";

fn new_synth_project_plus_drums() -> (Session, TrackId) {
    let mut s = new_session();
    add(&mut s, "Drums", Sound::DrumKit).unwrap();
    let drums = s.project().tracks()[1].id;
    (s, drums)
}

fn add(s: &mut Session, name: &str, sound: Sound) -> Result<Vec<NoteRef>, CommandError> {
    s.edit(vec![Command::AddTrack {
        name: name.to_string(),
        kind: TrackKind::Instrument(sound),
    }])
}

fn note_at_the_start(s: &mut Session, track: TrackId, pitch: u8) -> Result<Vec<NoteRef>, CommandError> {
    s.edit(vec![Command::AddNote {
        track,
        pitch,
        start_tick: 0,
        duration_ticks: SIXTEENTH,
        velocity: HIT_VELOCITY,
        lyric: Lyric::NONE,
    }])
}

fn drums_bar(n: u32) -> TransformTarget<'static> {
    TransformTarget::Bars { track: "Drums", start_bar: n, end_bar: n, pitches: "" }
}

#[test]
fn a_project_starts_with_a_synth_track_and_a_drum_track_can_be_added() {
    let (s, _) = new_synth_project_plus_drums();

    let sounds: Vec<Sound> = s.project().tracks().iter().filter_map(|t| t.sound()).collect();
    assert_eq!(sounds, [Sound::Synth, Sound::DrumKit]);
}

#[test]
fn each_sound_has_a_name_and_a_name_taken_is_numbered_past() {
    assert_eq!(Sound::Synth.track_name(), "Synth");
    assert_eq!(Sound::DrumKit.track_name(), "Drums");

    let (s, _) = new_synth_project_plus_drums();
    assert_eq!(s.project().next_track_name(Sound::DrumKit.track_name()), "Drums 2");
}

#[test]
fn the_kit_has_twenty_three_pads_on_their_general_midi_notes_the_drums_then_the_cymbals_then_the_percussion_each_in_note_order() {
    let pads: Vec<(&str, u8)> = PADS.iter().map(|pad| (pad.name(), pad.pitch())).collect();
    assert_eq!(
        pads,
        [
            ("kick", 36),
            ("rim", 37),
            ("snare", 38),
            ("clap", 39),
            ("low tom", 45),
            ("mid tom", 47),
            ("high tom", 50),
            ("closed hat", 42),
            ("open hat", 46),
            ("crash", 49),
            ("ride", 51),
            ("china", 52),
            ("splash", 55),
            ("tambourine", 54),
            ("cowbell", 56),
            ("high bongo", 60),
            ("low bongo", 61),
            ("high conga", 63),
            ("low conga", 64),
            ("high timbale", 65),
            ("low timbale", 66),
            ("shaker", 70),
            ("clave", 75),
        ]
    );

    for pad in PADS {
        assert_eq!(Pad::at_pitch(pad.pitch()), Some(pad));
    }
}

#[test]
fn every_pitch_that_is_no_pads_note_is_refused_on_a_drum_track_naming_the_pads_on_their_new_notes() {
    let (mut s, drums) = new_synth_project_plus_drums();
    let pads = "kick C2, rim C#2, snare D2, clap D#2, low tom A2, mid tom B2, high tom D3, closed hat F#2, open hat A#2, crash C#3, ride D#3, china E3, splash G3, tambourine F#3, cowbell G#3, high bongo C4, low bongo C#4, high conga D#4, low conga E4, high timbale F4, low timbale F#4, shaker A#4, clave D#5";

    for pitch in (0..=127).filter(|pitch| PADS.iter().all(|pad| pad.pitch() != *pitch)) {
        assert_eq!(Pad::at_pitch(pitch), None, "{pitch}");
        let refused = note_at_the_start(&mut s, drums, pitch).unwrap_err();
        assert_eq!(refused, CommandError::NotAPad(None), "{pitch}");
        assert!(refused.to_string().ends_with(&format!("its pads: {pads}")), "{refused}");
    }
    assert!(s.project().timeline_notes().is_empty());
}

#[test]
fn a_hit_on_any_pad_can_be_put_on_a_drum_track() {
    let (mut s, drums) = new_synth_project_plus_drums();

    for pad in PADS {
        note_at_the_start(&mut s, drums, pad.pitch()).unwrap();
    }

    assert_eq!(s.project().timeline_notes().len(), PADS.len());
}

#[test]
fn a_note_that_is_on_no_pad_is_refused_on_a_drum_track_and_is_fine_on_a_synth() {
    let (mut s, drums) = new_synth_project_plus_drums();
    let synth = s.project().tracks()[0].id;

    let refused = note_at_the_start(&mut s, drums, G4).unwrap_err();

    assert_eq!(refused, CommandError::NotAPad(None));
    let reason = refused.to_string();
    assert!(
        reason.contains("kick C2") && reason.contains("clave D#5"),
        "names every pad with the pitch its hits are written as, for whoever has to try again: {reason}"
    );
    assert!(s.project().timeline_notes().is_empty());
    note_at_the_start(&mut s, synth, C4).unwrap();
}

#[test]
fn a_hit_can_be_moved_to_another_pad_but_not_off_the_pads() {
    let (mut s, drums) = new_synth_project_plus_drums();
    let hit = note_at_the_start(&mut s, drums, Pad::Clave.pitch()).unwrap();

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
    assert_eq!(s.project().timeline_notes()[0].pitch, Pad::Shaker.pitch());
}

#[test]
fn a_drum_track_is_not_transposed_even_to_another_pad() {
    let (mut s, drums) = new_synth_project_plus_drums();
    note_at_the_start(&mut s, drums, Pad::Kick.pitch()).unwrap();

    let (up_one_makes_every_kick_a_snare, up_twelve_leaves_the_pads) = (1, 12);
    for semitones in [up_one_makes_every_kick_a_snare, up_twelve_leaves_the_pads] {
        let refused = s
            .transform_notes(drums_bar(1), Transform::Transpose { semitones })
            .unwrap_err();

        assert!(refused.to_string().contains("drum track"), "{refused}");
        assert!(refused.to_string().contains("use shift_pad"), "points to the operation that moves hits to other pads: {refused}");
        assert!(!refused.to_string().contains("write the bars again"), "{refused}");
        assert!(s.proposal().is_none());
    }
}

#[test]
fn changing_the_velocity_of_drum_hits_proposes_them_louder_on_the_same_pads() {
    let (mut s, drums) = new_synth_project_plus_drums();
    note_at_the_start(&mut s, drums, Pad::Kick.pitch()).unwrap();
    note_at_the_start(&mut s, drums, Pad::ClosedHat.pitch()).unwrap();

    let proposal = s.transform_notes(drums_bar(1), Transform::ChangeVelocity { amount: 10 }).unwrap();

    let mut hits: Vec<(u8, u8)> = proposal.picked_ignoring_locks()[0].added.iter().map(|hit| (hit.pitch, hit.velocity)).collect();
    hits.sort_unstable();
    let mut expected = [(Pad::Kick.pitch(), HIT_VELOCITY + 10), (Pad::ClosedHat.pitch(), HIT_VELOCITY + 10)];
    expected.sort_unstable();
    assert_eq!(hits, expected);
}

#[test]
fn shifting_a_kick_one_pad_up_proposes_the_rim_where_it_was_and_as_hard() {
    let (mut s, drums) = new_synth_project_plus_drums();
    note_at_the_start(&mut s, drums, Pad::Kick.pitch()).unwrap();

    let proposal = s.transform_notes(drums_bar(1), Transform::ShiftPad { pads: 1 }).unwrap();

    let hit = proposal.picked_ignoring_locks()[0].added[0];
    assert_eq!(
        (hit.pitch, hit.start_tick, hit.duration_ticks, hit.velocity),
        (Pad::Rim.pitch(), 0, SIXTEENTH, HIT_VELOCITY)
    );
    assert_eq!(s.project().timeline_notes()[0].pitch, Pad::Kick.pitch(), "the music is as it was until it is accepted");
}

#[test]
fn shifting_hits_down_takes_each_one_the_same_number_of_pads_down_the_kit() {
    let (mut s, drums) = new_synth_project_plus_drums();
    note_at_the_start(&mut s, drums, Pad::OpenHat.pitch()).unwrap();
    note_at_the_start(&mut s, drums, Pad::Clap.pitch()).unwrap();

    let proposal = s.transform_notes(drums_bar(1), Transform::ShiftPad { pads: -2 }).unwrap();

    let mut pitches: Vec<u8> = proposal.picked_ignoring_locks()[0].added.iter().map(|hit| hit.pitch).collect();
    pitches.sort_unstable();
    assert_eq!(pitches, [Pad::Rim.pitch(), Pad::HighTom.pitch()]);
}

#[test]
fn shifting_a_clave_up_is_refused_naming_the_hit_and_the_top_pad() {
    let (mut s, drums) = new_synth_project_plus_drums();
    note_at_the_start(&mut s, drums, Pad::Clave.pitch()).unwrap();

    let refused = s.transform_notes(drums_bar(1), Transform::ShiftPad { pads: 1 }).unwrap_err();

    assert_eq!(
        refused,
        TransformError::PastTheLastPad {
            hit: "clave".to_string(),
            position: "1.1.000".to_string(),
            above: true,
        }
    );
    assert_eq!(
        refused.to_string(),
        "nothing was proposed: that would take the clave at 1.1.000 past the top pad, the clave. Shift by \
         fewer pads, or leave that hit out."
    );
    assert!(s.proposal().is_none());
}

#[test]
fn shifting_a_snare_three_pads_down_is_refused_naming_the_bottom_pad() {
    let (mut s, drums) = new_synth_project_plus_drums();
    note_at_the_start(&mut s, drums, Pad::Snare.pitch()).unwrap();

    let refused = s.transform_notes(drums_bar(1), Transform::ShiftPad { pads: -3 }).unwrap_err();

    assert!(refused.to_string().contains("the snare at 1.1.000 past the bottom pad, the kick"), "{refused}");
}

#[test]
fn shifting_pads_on_a_track_of_pitches_is_refused_and_points_to_transpose() {
    let (mut s, _) = new_synth_project_plus_drums();
    let synth = s.project().tracks()[0].id;
    note_at_the_start(&mut s, synth, C4).unwrap();
    let synth_bar_1 = TransformTarget::Bars { track: "Synth", start_bar: 1, end_bar: 1, pitches: "" };

    let refused = s.transform_notes(synth_bar_1, Transform::ShiftPad { pads: 1 }).unwrap_err();

    assert_eq!(refused, TransformError::PadsOnPitches);
    assert!(refused.to_string().contains("use transpose"), "{refused}");
    assert!(s.proposal().is_none());
}

#[test]
fn a_drum_tracks_hits_can_still_be_made_louder_or_quantised_by_a_transform() {
    let (mut s, drums) = new_synth_project_plus_drums();
    note_at_the_start(&mut s, drums, Pad::Kick.pitch()).unwrap();

    let louder = s.transform_notes(drums_bar(1), Transform::SetVelocity { velocity: 60 }).unwrap();
    assert_eq!(louder.picked_ignoring_locks()[0].added[0].velocity, 60);

    let late = s.project().time_signature().ticks_per_bar() + SIXTEENTH + 7;
    s.edit(vec![Command::AddNote {
        track: drums,
        pitch: Pad::Snare.pitch(),
        start_tick: late,
        duration_ticks: SIXTEENTH,
        velocity: HIT_VELOCITY,
        lyric: Lyric::NONE,
    }])
    .unwrap();
    let tightened = s.transform_notes(drums_bar(2), Transform::Quantise { step_ticks: SIXTEENTH }).unwrap();
    assert_eq!(tightened.picked_ignoring_locks()[0].added[0].start_tick, late - 7, "the late hit is pulled back onto the sixteenth");
    assert_eq!(tightened.picked_ignoring_locks()[0].added[0].pitch, Pad::Snare.pitch());
}

#[test]
fn notes_written_for_a_drum_track_off_its_pads_are_refused_with_the_reason() {
    let (mut s, _) = new_synth_project_plus_drums();

    let refused = s.write_notes(NotesWrite::new("Drums", 1, 1, "1.1.000 C4 1/16 v100")).unwrap_err();

    assert!(refused.to_string().contains("is not a pad of the drum kit"), "{refused}");
    assert!(s.proposal().is_none());
}

#[test]
fn a_deleted_drum_track_comes_back_as_a_drum_track() {
    let (mut s, drums) = new_synth_project_plus_drums();
    note_at_the_start(&mut s, drums, Pad::Snare.pitch()).unwrap();

    s.edit(vec![Command::RemoveTrack { track: drums }]).unwrap();
    s.undo().unwrap();

    let back = &s.project().tracks()[1];
    assert_eq!((back.id, back.sound()), (drums, Some(Sound::DrumKit)));
    assert_eq!(s.project().timeline_notes()[0].pitch, Pad::Snare.pitch());
}

#[test]
fn undoing_and_redoing_the_add_keeps_the_sound() {
    let (mut s, _) = new_synth_project_plus_drums();

    s.undo().unwrap();
    assert_eq!(s.project().tracks().len(), 1);
    s.redo().unwrap();

    assert_eq!(s.project().tracks()[1].sound(), Some(Sound::DrumKit));
}

#[test]
fn a_tracks_sound_is_saved_with_the_project_and_comes_back() {
    let (mut s, drums) = new_synth_project_plus_drums();
    note_at_the_start(&mut s, drums, Pad::Clap.pitch()).unwrap();

    let file = saved_json(s.project());
    assert_eq!(file["tracks"][0]["sound"], json!("synth"));
    assert_eq!(file["tracks"][1]["sound"], json!("drums"));

    let reopened = Project::from_file_text(&s.project().to_file_text()).unwrap();
    assert_eq!(&reopened, s.project());
}

#[test]
fn a_file_from_before_tracks_had_sounds_opens_with_synth_tracks() {
    let (s, _) = new_synth_project_plus_drums();
    let mut file = saved_json(s.project());
    for track in file["tracks"].as_array_mut().unwrap() {
        track.as_object_mut().unwrap().remove("sound");
    }

    let reopened = Project::from_file_text(&file.to_string()).unwrap();

    assert!(reopened.tracks().iter().all(|t| t.sound() == Some(Sound::Synth)));
}

#[test]
fn a_file_with_a_sound_this_build_does_not_know_or_a_hit_on_no_pad_is_not_opened() {
    let (mut s, drums) = new_synth_project_plus_drums();
    note_at_the_start(&mut s, drums, Pad::Kick.pitch()).unwrap();

    let mut unknown = saved_json(s.project());
    unknown["tracks"][1]["sound"] = json!("theremin");
    assert!(Project::from_file_text(&unknown.to_string()).is_err());

    let synth = s.project().tracks()[0].id;
    note_at_the_start(&mut s, synth, G4).unwrap();
    let mut synth_holding_a_note_on_no_pad_given_the_kit = saved_json(s.project());
    synth_holding_a_note_on_no_pad_given_the_kit["tracks"][0]["sound"] = json!("drums");
    let refused = Project::from_file_text(&synth_holding_a_note_on_no_pad_given_the_kit.to_string()).unwrap_err();
    assert!(refused.to_string().contains("pad"), "{refused}");
}

const PAD_WORDS_CLAUDE_READS_AND_WRITES: &str = "kick, rim, snare, clap, low-tom, mid-tom, high-tom, closed-hat, open-hat, crash, ride, china, splash, tambourine, cowbell, high-bongo, low-bongo, high-conga, low-conga, high-timbale, low-timbale, shaker, clave";

#[test]
fn claude_reads_a_drum_tracks_hits_by_the_names_of_their_pads() {
    let (mut s, drums) = new_synth_project_plus_drums();
    note_at_the_start(&mut s, drums, Pad::Snare.pitch()).unwrap();
    note_at_the_start(&mut s, drums, Pad::ClosedHat.pitch()).unwrap();

    let read = s.project().read_region(1, 1).unwrap();

    assert!(read.contains(&format!("Track \"Drums\" (a drum kit: {PAD_WORDS_CLAUDE_READS_AND_WRITES}), bar 1: 2 notes\n")), "{read}");
    assert!(read.contains("\n1.1.000 snare 1/16 v100\n"), "{read}");
    assert!(read.contains("\n1.1.000 closed-hat 1/16 v100\n"), "a pad's name is one word: {read}");
    assert!(!read.contains("Track \"Synth\" (a drum kit"), "{read}");
    assert!(read.contains("On a drum kit's track the pad that is hit stands in place of the pitch"), "{read}");
}

#[test]
fn the_selection_claude_is_shown_names_a_drum_tracks_hits_by_pad_too() {
    let (mut s, drums) = new_synth_project_plus_drums();
    let hit = note_at_the_start(&mut s, drums, Pad::OpenHat.pitch()).unwrap();

    let told = s.project().describe_selection(&hit);

    assert!(told.contains("1.1.000 open-hat 1/16 v100"), "{told}");
}

#[test]
fn claude_writes_a_drum_tracks_hits_by_pad_name() {
    let (mut s, _) = new_synth_project_plus_drums();

    let proposal = s
        .write_notes(NotesWrite::new("Drums", 1, 1, "1.1.000 kick 1/16 v110\n1.2.000 closed-hat 1/16 v80\n1.3.000 snare 1/16 v100"))
        .unwrap();

    let written: Vec<(u8, u8)> = proposal.picked_ignoring_locks()[0].added.iter().map(|n| (n.pitch, n.velocity)).collect();
    assert_eq!(written, [(Pad::Kick.pitch(), 110), (Pad::ClosedHat.pitch(), 80), (Pad::Snare.pitch(), 100)]);
    let id = proposal.id;
    s.accept(id).unwrap();
    assert_eq!(s.project().timeline_notes().len(), 3);
}

#[test]
fn a_pads_name_is_read_however_its_two_words_are_joined_and_in_any_case() {
    let (mut s, _) = new_synth_project_plus_drums();

    let proposal = s
        .write_notes(NotesWrite::new(
            "Drums",
            1,
            1,
            "1.1.000 closed_hat 1/16 v100\n1.2.000 Closed-Hat 1/16 v100\n1.3.000 closed hat 1/16 v100\n1.4.000 KICK 1/16 v100",
        ))
        .unwrap();

    let pitches: Vec<u8> = proposal.picked_ignoring_locks()[0].added.iter().map(|n| n.pitch).collect();
    let hat = Pad::ClosedHat.pitch();
    assert_eq!(pitches, [hat, hat, hat, Pad::Kick.pitch()]);
}

#[test]
fn what_claude_reads_of_a_drum_track_can_be_written_back_as_it_is() {
    let (mut s, drums) = new_synth_project_plus_drums();
    for pad in PADS {
        note_at_the_start(&mut s, drums, pad.pitch()).unwrap();
    }
    let read = s.project().read_region(1, 1).unwrap();
    let lines: Vec<&str> = read.lines().filter(|line| line.starts_with("1.")).collect();
    let in_empty_bar_2_so_a_change: Vec<String> = lines.iter().map(|line| line.replacen("1.", "2.", 1)).collect();

    let proposal = s.write_notes(NotesWrite::new("Drums", 2, 2, &in_empty_bar_2_so_a_change.join("\n"))).unwrap();

    assert_eq!(proposal.picked_ignoring_locks()[0].added.len(), PADS.len());
}

#[test]
fn a_pitch_or_a_word_that_is_no_pad_is_refused_on_a_drum_track_and_the_pads_are_listed() {
    let (mut s, _) = new_synth_project_plus_drums();

    for no_pad in ["C2", "gong"] {
        let line = format!("1.1.000 {no_pad} 1/16 v100");
        let refused = s.write_notes(NotesWrite::new("Drums", 1, 1, &line)).unwrap_err().to_string();

        assert!(refused.contains(&format!("`{no_pad}` is not a pad of the drum kit")), "{refused}");
        assert!(refused.contains(PAD_WORDS_CLAUDE_READS_AND_WRITES), "{refused}");
        assert!(s.proposal().is_none());
    }
}

#[test]
fn a_pads_name_is_refused_on_a_track_of_pitches_and_claude_is_told_why() {
    let (mut s, _) = new_synth_project_plus_drums();

    let refused = s.write_notes(NotesWrite::new("Synth", 1, 1, "1.1.000 kick 1/16 v100")).unwrap_err().to_string();

    assert!(refused.contains("`kick` is a pad of the drum kit, and this is not a drum track"), "{refused}");
    assert!(s.proposal().is_none());
}

fn synth_drums_and_bass() -> (Session, [TrackId; 3]) {
    let (mut s, drums) = new_synth_project_plus_drums();
    add(&mut s, "Low end", Sound::Bass).unwrap();
    let synth = s.project().tracks()[0].id;
    let bass = s.project().tracks()[2].id;
    let bar = s.project().time_signature().ticks_per_bar();
    for (track, pitch, start_tick) in [(synth, C4, 0), (synth, C4 + 4, SIXTEENTH), (synth, C4, 2 * bar), (drums, Pad::Kick.pitch(), bar)] {
        s.edit(vec![Command::AddNote {
            track,
            pitch,
            start_tick,
            duration_ticks: SIXTEENTH,
            velocity: HIT_VELOCITY,
            lyric: Lyric::NONE,
        }])
        .unwrap();
    }
    (s, [synth, drums, bass])
}

#[test]
fn the_context_lists_the_tracks_in_order_with_what_each_plays() {
    let (s, _) = synth_drums_and_bass();

    let context = s.chat_context(&[], None);

    let synth = context.find("\"Synth\" (a synth)").expect(&context);
    let drums = context.find(&format!("\"Drums\" (a drum kit: {PAD_WORDS_CLAUDE_READS_AND_WRITES})")).expect(&context);
    let bass = context.find(&format!("\"Low end\" ({BASS_IN_WORDS}; glide 50 ms)")).expect(&context);
    assert!(synth < drums && drums < bass, "{context}");
}

#[test]
fn the_context_says_which_track_the_user_is_looking_at() {
    let (s, [_, _, bass]) = synth_drums_and_bass();

    let context = s.chat_context(&[], Some(bass));

    assert!(context.contains("The user is looking at \"Low end\"."), "{context}");
}

#[test]
fn the_context_does_not_guess_at_the_track_showing_when_it_is_not_told_or_the_track_is_gone() {
    let (s, _) = synth_drums_and_bass();

    for showing in [None, Some(TrackId(99))] {
        let context = s.chat_context(&[], showing);
        assert!(!context.contains("is looking at"), "{context}");
    }
}

#[test]
fn the_context_counts_the_notes_in_each_bar_of_each_track_leaving_out_empty_bars() {
    let (s, _) = synth_drums_and_bass();

    let context = s.chat_context(&[], None);

    assert!(context.contains("\"Synth\" (a synth): one clip, \"Synth\" every bar; 3 notes, by bar 1:2 3:1\n"), "{context}");
    assert!(context.contains("): one clip, \"Drums\" every bar; 1 note, by bar 2:1\n"), "{context}");
    assert!(context.contains(&format!("\"Low end\" ({BASS_IN_WORDS}; glide 50 ms): one clip, \"Low end\" every bar; no notes\n")), "{context}");
    assert!(context.contains("by bar"), "{context}");
    assert!(context.contains("bar:notes"), "the counts are explained: {context}");
}

#[test]
fn the_context_says_which_track_an_open_proposal_is_on() {
    let (mut s, _) = synth_drums_and_bass();
    s.write_notes(NotesWrite::new("Low end", 1, 1, "1.1.000 C2 1/4 v100")).unwrap();

    let context = s.chat_context(&[], None);

    assert!(context.contains("not been accepted"), "{context}");
    assert!(context.contains("It changes the track \"Low end\"."), "{context}");
}

fn set_sound(s: &mut Session, track: TrackId, sound: Sound) -> Result<Vec<NoteRef>, CommandError> {
    s.edit(vec![Command::SetTrackSound { track, sound }])
}

fn sound_of(s: &Session, track: TrackId) -> Option<Sound> {
    s.project().tracks().iter().find(|t| t.id == track).unwrap().sound()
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
    let mut s = new_session();
    add(&mut s, "Bass", Sound::Bass).unwrap();
    let bass = s.project().tracks()[1].id;

    note_at_the_start(&mut s, bass, C4).unwrap();

    assert_eq!(sound_of(&s, bass), Some(Sound::Bass));
    assert_eq!(s.project().timeline_notes()[0].sound, Sound::Bass);
}

#[test]
fn a_tracks_sound_can_be_changed_as_one_undo_step() {
    let mut s = new_session();
    let track = s.project().tracks()[0].id;
    note_at_the_start(&mut s, track, C4).unwrap();

    set_sound(&mut s, track, Sound::Bass).unwrap();
    assert_eq!(sound_of(&s, track), Some(Sound::Bass));
    assert_eq!(s.project().timeline_notes()[0].sound, Sound::Bass);

    s.undo().unwrap();
    assert_eq!(sound_of(&s, track), Some(Sound::Synth));
    assert_eq!(s.project().timeline_notes().len(), 1, "the undo took back the sound and nothing else");

    s.redo().unwrap();
    assert_eq!(sound_of(&s, track), Some(Sound::Bass));
}

#[test]
fn choosing_the_sound_a_track_already_has_is_not_an_undo_step() {
    let mut s = new_session();
    let track = s.project().tracks()[0].id;

    set_sound(&mut s, track, Sound::Synth).unwrap();

    assert!(s.done_step_ids().is_empty());
}

#[test]
fn an_empty_track_can_become_a_kit_and_go_back() {
    let mut s = new_session();
    let track = s.project().tracks()[0].id;

    set_sound(&mut s, track, Sound::DrumKit).unwrap();
    assert_eq!(sound_of(&s, track), Some(Sound::DrumKit));
    assert_eq!(note_at_the_start(&mut s, track, G4), Err(CommandError::NotAPad(None)));

    set_sound(&mut s, track, Sound::Bass).unwrap();
    assert_eq!(sound_of(&s, track), Some(Sound::Bass));
}

#[test]
fn a_track_with_notes_is_not_changed_to_or_from_a_kit_and_the_reason_is_given() {
    let (mut s, drums) = new_synth_project_plus_drums();
    let synth = s.project().tracks()[0].id;
    let a_pitch_that_is_also_a_pads = Pad::Kick.pitch();
    note_at_the_start(&mut s, synth, a_pitch_that_is_also_a_pads).unwrap();
    note_at_the_start(&mut s, drums, Pad::Kick.pitch()).unwrap();

    let to_kit = set_sound(&mut s, synth, Sound::DrumKit).unwrap_err();
    let from_kit = set_sound(&mut s, drums, Sound::Bass).unwrap_err();

    assert_eq!(to_kit, CommandError::SoundChangeNeedsNoNotes { track: synth });
    assert_eq!(from_kit, CommandError::SoundChangeNeedsNoNotes { track: drums });
    assert_eq!(
        to_kit.to_string(),
        "a track's sound can only be changed to or from the drum kit while the track has no notes: \
         its notes would mean something else. Delete its notes first, or add a new track"
    );
    assert_eq!(sound_of(&s, synth), Some(Sound::Synth));
    assert_eq!(sound_of(&s, drums), Some(Sound::DrumKit));
}

#[test]
fn the_sound_of_a_track_that_is_not_there_is_not_changed() {
    let mut s = new_session();
    let nowhere = TrackId(99);

    assert_eq!(set_sound(&mut s, nowhere, Sound::Bass), Err(CommandError::UnknownTrack(nowhere)));
}

#[test]
fn a_changed_sound_is_saved_with_the_project_and_comes_back() {
    let mut s = new_session();
    let track = s.project().tracks()[0].id;
    set_sound(&mut s, track, Sound::Bass).unwrap();

    assert_eq!(saved_json(s.project())["tracks"][0]["sound"], json!("bass"));
    let reopened = Project::from_file_text(&s.project().to_file_text()).unwrap();
    assert_eq!(reopened.tracks()[0].sound(), Some(Sound::Bass));
}

#[test]
fn claude_is_told_which_track_is_a_bass() {
    let mut s = new_session();
    add(&mut s, "Low end", Sound::Bass).unwrap();
    let (synth, bass) = (s.project().tracks()[0].id, s.project().tracks()[1].id);
    note_at_the_start(&mut s, synth, C4).unwrap();
    note_at_the_start(&mut s, bass, C4).unwrap();

    let read = s.project().read_region(1, 1).unwrap();

    assert!(read.contains("Track \"Low end\" (a bass that plays one note at a time and glides into a note that starts before the one before it ends)"), "{read}");
    assert!(!read.contains("Track \"Synth\" (a"), "{read}");
}

#[test]
fn claude_is_told_a_sub_bass_track_plays_one_note_at_a_time_and_glides() {
    let mut s = new_session();
    add(&mut s, "Boom", Sound::SubBass).unwrap();
    let sub = s.project().tracks()[1].id;
    note_at_the_start(&mut s, sub, C4).unwrap();

    let read = s.project().read_region(1, 1).unwrap();
    let context = s.chat_context(&[], None);

    let told = "a sub bass (a deep boom that dies away) that plays one note at a time and glides into a note that starts before the one before it ends";
    assert!(read.contains(&format!("Track \"Boom\" ({told})")), "{read}");
    assert!(context.contains(&format!("\"Boom\" ({told}; glide 50 ms)")), "{context}");
}

#[test]
fn each_sound_says_which_rows_an_empty_track_of_it_shows() {
    const C3_TO_B4: (u8, u8) = (48, 71);
    const E1_TO_D_SHARP_3: (u8, u8) = (28, 51);

    assert_eq!(Sound::Synth.home_range(), C3_TO_B4);
    assert_eq!(Sound::Bass.home_range(), E1_TO_D_SHARP_3, "two octaves up from the bass guitar's lowest note");
    assert_eq!(Sound::DrumKit.home_range(), (Pad::Kick.pitch(), Pad::Clave.pitch()), "from the lowest pad's note to the highest's");
}

#[test]
fn notes_hidden_beyond_the_end_of_the_project_still_keep_a_track_from_becoming_a_kit() {
    let mut s = new_session();
    let track = s.project().tracks()[0].id;
    let last_bar = s.project().length_ticks() - SIXTEENTH;
    s.edit(vec![Command::AddNote {
        track,
        pitch: C4,
        start_tick: last_bar,
        duration_ticks: SIXTEENTH,
        velocity: HIT_VELOCITY,
        lyric: Lyric::NONE,
    }])
    .unwrap();
    s.edit(vec![Command::SetLength { bars: 1 }]).unwrap();
    assert!(s.project().timeline_notes().is_empty(), "the note is hidden");

    let refused = set_sound(&mut s, track, Sound::DrumKit);

    assert_eq!(refused, Err(CommandError::SoundChangeNeedsNoNotes { track }));
}

const C4_ON_THE_FIRST_BEAT: &str = "1.1.000 C4 1/16 v100";
const KICK_ON_THE_FIRST_BEAT: &str = "1.1.000 kick 1/16 v100";

fn proposed(s: &mut Session, track: &str, notes: &str) -> u32 {
    s.write_notes(NotesWrite::new(track, 1, 1, notes)).unwrap().id
}

fn open_proposal_id(s: &Session) -> Option<u32> {
    s.proposal().map(|p| p.id)
}

#[test]
fn changing_the_sound_of_the_track_a_proposal_writes_to_keeps_it_open_and_it_still_accepts() {
    let (mut s, _) = new_synth_project_plus_drums();
    let synth = s.project().tracks()[0].id;
    let id = proposed(&mut s, "Synth", C4_ON_THE_FIRST_BEAT);

    set_sound(&mut s, synth, Sound::Bass).unwrap();

    assert_eq!(open_proposal_id(&s), Some(id));
    assert!(s.project().timeline_notes().is_empty(), "nothing is applied until it is accepted");
    assert!(s.accept(id).unwrap().is_some());
    let pitches: Vec<(TrackId, u8)> = s.project().timeline_notes().iter().map(|n| (n.track, n.pitch)).collect();
    assert_eq!(pitches, [(synth, C4)]);
    assert_eq!(sound_of(&s, synth), Some(Sound::Bass));
}

#[test]
fn changing_the_sound_of_another_track_keeps_an_open_proposal_open_even_to_or_from_the_kit() {
    let (mut s, drums) = new_synth_project_plus_drums();
    add(&mut s, "Keys", Sound::ElectricPiano).unwrap();
    let keys = s.project().tracks()[2].id;
    let id = proposed(&mut s, "Synth", C4_ON_THE_FIRST_BEAT);

    set_sound(&mut s, keys, Sound::Lead).unwrap();
    set_sound(&mut s, keys, Sound::DrumKit).unwrap();
    set_sound(&mut s, drums, Sound::Synth).unwrap();

    assert_eq!(open_proposal_id(&s), Some(id));
    assert!(s.accept(id).unwrap().is_some());
    assert_eq!(s.project().timeline_notes().len(), 1);
}

#[test]
fn undoing_and_redoing_a_sound_change_keeps_an_open_proposal_open() {
    let mut s = new_session();
    let synth = s.project().tracks()[0].id;
    set_sound(&mut s, synth, Sound::Bass).unwrap();
    let id = proposed(&mut s, "Synth", C4_ON_THE_FIRST_BEAT);

    s.undo().unwrap();
    assert_eq!(sound_of(&s, synth), Some(Sound::Synth));
    assert_eq!(open_proposal_id(&s), Some(id), "after the undo");
    s.redo().unwrap();
    assert_eq!(sound_of(&s, synth), Some(Sound::Bass));
    assert_eq!(open_proposal_id(&s), Some(id), "after the redo");
}

#[test]
fn changing_a_track_a_proposal_writes_to_into_the_kit_discards_the_proposal_whose_notes_no_pad_plays() {
    let mut s = new_session();
    let synth = s.project().tracks()[0].id;
    proposed(&mut s, "Synth", C4_ON_THE_FIRST_BEAT);

    set_sound(&mut s, synth, Sound::DrumKit).unwrap();

    assert_eq!(open_proposal_id(&s), None);
    assert_eq!(sound_of(&s, synth), Some(Sound::DrumKit));
}

#[test]
fn changing_a_drum_track_a_proposal_writes_to_out_of_the_kit_discards_the_proposal_whose_hits_would_mean_other_notes() {
    let (mut s, drums) = new_synth_project_plus_drums();
    proposed(&mut s, "Drums", KICK_ON_THE_FIRST_BEAT);

    set_sound(&mut s, drums, Sound::Bass).unwrap();

    assert_eq!(open_proposal_id(&s), None);
}

#[test]
fn undoing_a_change_out_of_the_kit_of_a_track_a_proposal_writes_to_discards_the_proposal() {
    let (mut s, drums) = new_synth_project_plus_drums();
    set_sound(&mut s, drums, Sound::Synth).unwrap();
    proposed(&mut s, "Drums", C4_ON_THE_FIRST_BEAT);

    s.undo().unwrap();

    assert_eq!(sound_of(&s, drums), Some(Sound::DrumKit));
    assert_eq!(open_proposal_id(&s), None);
}

#[test]
fn every_sound_can_be_chosen_for_a_track_undone_saved_and_opened() {
    for sound in SOUNDS {
        let mut s = new_session();
        let track = s.project().tracks()[0].id;

        set_sound(&mut s, track, sound).unwrap();
        assert_eq!(sound_of(&s, track), Some(sound));
        assert_eq!(saved_json(s.project())["tracks"][0]["sound"], json!(sound.id()));
        let reopened = Project::from_file_text(&s.project().to_file_text()).unwrap();
        assert_eq!(reopened.tracks()[0].sound(), Some(sound));

        if sound != Sound::Synth {
            s.undo().unwrap();
            assert_eq!(sound_of(&s, track), Some(Sound::Synth), "undoing the change to {sound:?}");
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
        let mut s = new_session();
        let name = s.project().next_track_name(sound.track_name());
        add(&mut s, &name, *sound).unwrap();
        assert_eq!(s.project().tracks()[1].sound(), Some(*sound));
    }
}

#[test]
fn claude_is_told_what_each_track_plays_unless_it_is_the_synth() {
    let mut s = new_session();
    add(&mut s, "Keys", Sound::ElectricPiano).unwrap();
    add(&mut s, "Wash", Sound::WarmPad).unwrap();
    add(&mut s, "Harp", Sound::Pluck).unwrap();
    add(&mut s, "Tune", Sound::Lead).unwrap();
    for track in s.project().tracks().to_vec() {
        note_at_the_start(&mut s, track.id, C4).unwrap();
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
    let mut s = new_session();
    let track = s.project().tracks()[0].id;
    note_at_the_start(&mut s, track, C4).unwrap();

    for sound in SOUNDS.into_iter().filter(|sound| !sound.is_kit()) {
        set_sound(&mut s, track, sound).unwrap();
        assert_eq!(s.project().timeline_notes()[0].sound, sound);
    }
}

#[test]
fn claude_is_told_what_every_sound_but_the_synth_is() {
    for sound in SOUNDS.into_iter().filter(|sound| *sound != Sound::Synth && !sound.is_kit()) {
        let mut s = new_session();
        add(&mut s, "Other", sound).unwrap();
        let other = s.project().tracks()[1].id;
        note_at_the_start(&mut s, other, C4).unwrap();

        let read = s.project().read_region(1, 1).unwrap();

        assert!(read.contains("Track \"Other\" (a"), "{sound:?}: {read}");
    }
    let mut s = new_session();
    add(&mut s, "Horn", Sound::TenorSax).unwrap();
    let horn = s.project().tracks()[1].id;
    note_at_the_start(&mut s, horn, C4).unwrap();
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

#[test]
fn bars_in_a_row_with_as_many_notes_each_are_counted_once_in_the_context() {
    let mut s = new_session();
    let track = s.project().tracks()[0].id;
    let bar = s.project().time_signature().ticks_per_bar();
    let one_in_each_of_bars_1_to_3_then_two_in_bar_4 = [0, bar, 2 * bar, 3 * bar, 3 * bar + SIXTEENTH];
    for start_tick in one_in_each_of_bars_1_to_3_then_two_in_bar_4 {
        s.edit(vec![Command::AddNote {
            track,
            pitch: C4,
            start_tick,
            duration_ticks: SIXTEENTH,
            velocity: HIT_VELOCITY,
            lyric: Lyric::NONE,
        }])
        .unwrap();
    }

    let context = s.chat_context(&[], None);

    assert!(context.contains("\"Synth\" (a synth): one clip, \"Synth\" every bar; 5 notes, by bar 1-3:1 4:2\n"), "{context}");
    assert!(context.contains("first-last:notes"), "the form is explained: {context}");
}

#[test]
fn a_pad_written_as_two_words_is_refused_as_a_pad_wherever_it_cannot_be_one() {
    let (mut s, _) = new_synth_project_plus_drums();

    let on_synth = s.write_notes(NotesWrite::new("Synth", 1, 1, "1.1.000 closed hat 1/16 v100")).unwrap_err().to_string();
    assert!(on_synth.contains("`closed-hat` is a pad of the drum kit, and this is not a drum track"), "{on_synth}");

    let no_such_pad = s.write_notes(NotesWrite::new("Drums", 1, 1, "1.1.000 hi hat 1/16 v100")).unwrap_err().to_string();
    assert!(no_such_pad.contains("`hi-hat` is not a pad of the drum kit"), "{no_such_pad}");
    assert!(no_such_pad.contains(PAD_WORDS_CLAUDE_READS_AND_WRITES), "{no_such_pad}");
}

#[test]
fn the_context_names_an_open_proposals_track_by_the_name_it_has_now() {
    let (mut s, [_, _, bass]) = synth_drums_and_bass();
    s.write_notes(NotesWrite::new("Low end", 1, 1, "1.1.000 C2 1/4 v100")).unwrap();
    s.edit(vec![Command::RenameTrack {
        track: bass,
        name: "Sub".to_string(),
    }])
    .unwrap();

    let context = s.chat_context(&[], None);

    assert!(context.contains("It changes the track \"Sub\"."), "{context}");
}

#[test]
fn every_sound_opens_on_its_own_rows_and_only_the_kit_on_its_pads() {
    let homes: Vec<(Sound, (u8, u8), bool)> = SOUNDS.iter().map(|s| (*s, s.home_range(), s.is_kit())).collect();
    assert_eq!(
        homes,
        [
            (Sound::Synth, (48, 71), false),
            (Sound::Bass, (28, 51), false),
            (Sound::SubBass, (28, 51), false),
            (Sound::ElectricPiano, (48, 71), false),
            (Sound::Organ, (48, 71), false),
            (Sound::Bell, (48, 71), false),
            (Sound::WarmPad, (48, 71), false),
            (Sound::Strings, (48, 71), false),
            (Sound::Pluck, (48, 71), false),
            (Sound::Lead, (48, 71), false),
            (Sound::Brass, (48, 71), false),
            (Sound::Flute, (60, 83), false),
            (Sound::AltoSax, (53, 76), false),
            (Sound::TenorSax, (46, 69), false),
            (Sound::BaritoneSax, (36, 59), false),
            (Sound::DrumKit, (36, 75), true),
        ]
    );
}

#[test]
fn the_bass_and_the_sub_bass_play_one_note_at_a_time_and_no_other_sound_does() {
    let one_note: Vec<Sound> = SOUNDS.into_iter().filter(|sound| sound.plays_one_note_at_a_time()).collect();

    assert_eq!(one_note, [Sound::Bass, Sound::SubBass]);
}

fn drums_hitting(pads: &[Pad]) -> (Session, Vec<NoteRef>) {
    let (mut s, drums) = new_synth_project_plus_drums();
    let mut hits = Vec::new();
    for (sixteenth, pad) in (0..).zip(pads) {
        hits.extend(
            s.edit(vec![Command::AddNote {
                track: drums,
                pitch: pad.pitch(),
                start_tick: sixteenth * SIXTEENTH,
                duration_ticks: SIXTEENTH,
                velocity: HIT_VELOCITY,
                lyric: Lyric::NONE,
            }])
            .unwrap(),
        );
    }
    (s, hits)
}

fn moved_by(s: &mut Session, notes: &[NoteRef], steps: i32) -> Result<Vec<NoteRef>, CommandError> {
    s.edit(vec![Command::MoveNotes {
        notes: notes.to_vec(),
        delta_ticks: 0,
        delta_pitch: steps,
    }])
}

fn pads_hit(s: &Session) -> Vec<Option<Pad>> {
    s.project().timeline_notes().iter().map(|hit| Pad::at_pitch(hit.pitch)).collect()
}

const A_MIXED_SELECTION: [Pad; 3] = [Pad::Snare, Pad::LowTom, Pad::ClosedHat];

#[test]
fn moving_hits_by_hand_lands_them_where_claudes_shift_pad_of_the_same_amount_does() {
    for pads in [1, -1] {
        let (mut by_hand, hits) = drums_hitting(&A_MIXED_SELECTION);
        let (mut by_claude, _) = drums_hitting(&A_MIXED_SELECTION);

        moved_by(&mut by_hand, &hits, pads).unwrap();
        let id = by_claude.transform_notes(drums_bar(1), Transform::ShiftPad { pads }).unwrap().id;
        by_claude.accept(id).unwrap();

        assert_eq!(summary(by_hand.project()), summary(by_claude.project()), "{pads} pads");
    }
}

#[test]
fn moving_a_mixed_selection_of_hits_takes_each_one_the_same_number_of_pads() {
    let (mut s, hits) = drums_hitting(&A_MIXED_SELECTION);

    moved_by(&mut s, &hits, 1).unwrap();

    assert_eq!(pads_hit(&s), [Some(Pad::Clap), Some(Pad::MidTom), Some(Pad::OpenHat)]);
}

#[test]
fn moving_the_clave_up_or_the_kick_down_is_refused_and_no_hit_moves() {
    for (off_the_end, pads) in [(Pad::Clave, 1), (Pad::Kick, -1)] {
        let (mut s, hits) = drums_hitting(&[Pad::Clap, off_the_end]);
        let (before, steps_before) = (summary(s.project()), s.done_step_ids());

        let refused = moved_by(&mut s, &hits, pads).unwrap_err();

        assert_eq!(refused, CommandError::NotAPad(Some(hits[1])), "{off_the_end:?}");
        assert_eq!(summary(s.project()), before, "the clap stays where it is too");
        assert_eq!(s.done_step_ids(), steps_before, "a refused move is no step to undo");
    }
}

#[test]
fn a_move_far_past_the_last_pad_is_refused_as_off_the_pads_and_not_as_off_midis_range() {
    let (mut s, hits) = drums_hitting(&[Pad::Kick]);
    let a_pitch_delta_past_midis_top = 100;

    let refused = moved_by(&mut s, &hits, a_pitch_delta_past_midis_top).unwrap_err();

    assert_eq!(refused, CommandError::NotAPad(Some(hits[0])));
}

#[test]
fn undoing_a_move_by_pads_puts_every_hit_back_on_its_pad() {
    let (mut s, hits) = drums_hitting(&A_MIXED_SELECTION);
    let before = summary(s.project());

    moved_by(&mut s, &hits, -1).unwrap();
    assert_eq!(pads_hit(&s), [Some(Pad::Rim), Some(Pad::Clap), Some(Pad::HighTom)]);
    s.undo().unwrap();

    assert_eq!(summary(s.project()), before);
}

#[test]
fn moving_notes_on_a_track_of_pitches_is_still_by_semitones() {
    let (mut s, _) = new_synth_project_plus_drums();
    let synth = s.project().tracks()[0].id;
    let note = note_at_the_start(&mut s, synth, C4).unwrap();

    moved_by(&mut s, &note, 5).unwrap();
    assert_eq!(s.project().timeline_notes()[0].pitch, C4 + 5);
    moved_by(&mut s, &note, -1).unwrap();
    assert_eq!(s.project().timeline_notes()[0].pitch, C4 + 4);
}

fn track_line<'c>(context: &'c str, name: &str) -> &'c str {
    context.lines().find(|line| line.starts_with(&format!("\"{name}\" ("))).unwrap_or_else(|| panic!("no line for {name}: {context}"))
}

#[test]
fn the_context_gives_a_bass_tracks_glide_time_as_it_is_now() {
    let (s, [_, _, bass]) = synth_drums_and_bass();
    assert!(track_line(&s.chat_context(&[], None), "Low end").starts_with(&format!("\"Low end\" ({BASS_IN_WORDS}; glide 50 ms): ")));

    let s = Session::new(gliding_for(s.project(), bass, 120));

    let context = s.chat_context(&[], None);
    assert!(track_line(&context, "Low end").starts_with(&format!("\"Low end\" ({BASS_IN_WORDS}; glide 120 ms): ")), "{context}");
}

#[test]
fn the_context_gives_no_glide_time_for_a_track_that_plays_chords_or_a_drum_kit_even_one_that_keeps_a_glide_time() {
    let (s, [synth, drums, bass]) = synth_drums_and_bass();
    let mut s = Session::new(gliding_for(&gliding_for(s.project(), synth, 300), drums, 300));
    set_sound(&mut s, bass, Sound::WarmPad).unwrap();

    let context = s.chat_context(&[], None);

    for name in ["Synth", "Drums", "Low end"] {
        assert!(!track_line(&context, name).contains("glide"), "{name}: {context}");
    }
}

#[test]
fn a_track_that_plays_one_note_at_a_time_again_gives_the_glide_time_it_kept() {
    let (s, [_, _, bass]) = synth_drums_and_bass();
    let mut s = Session::new(gliding_for(s.project(), bass, 120));
    set_sound(&mut s, bass, Sound::Synth).unwrap();

    set_sound(&mut s, bass, Sound::Bass).unwrap();

    assert!(track_line(&s.chat_context(&[], None), "Low end").contains("; glide 120 ms)"));
}

#[test]
fn the_glide_time_is_said_before_how_the_track_is_heard() {
    let (mut s, [_, _, bass]) = synth_drums_and_bass();
    s.set_track_setting(bass, TrackSetting::Muted(true)).unwrap();

    let context = s.chat_context(&[], None);

    assert!(track_line(&context, "Low end").starts_with(&format!("\"Low end\" ({BASS_IN_WORDS}; glide 50 ms, muted): ")), "{context}");
}

#[test]
fn the_kick_and_the_closed_hat_moved_up_one_land_on_the_rim_and_the_open_hat() {
    let (mut s, hits) = drums_hitting(&[Pad::Kick, Pad::ClosedHat]);

    moved_by(&mut s, &hits, 1).unwrap();

    assert_eq!(pads_hit(&s), [Some(Pad::Rim), Some(Pad::OpenHat)]);
}

#[test]
fn the_open_hat_moved_up_one_lands_on_the_crash_and_each_cymbal_on_the_next() {
    let (mut s, hits) = drums_hitting(&[Pad::OpenHat, Pad::Crash, Pad::Ride, Pad::China]);

    moved_by(&mut s, &hits, 1).unwrap();

    assert_eq!(pads_hit(&s), [Some(Pad::Crash), Some(Pad::Ride), Some(Pad::China), Some(Pad::Splash)]);
}

#[test]
fn the_splash_moved_up_one_lands_on_the_tambourine_and_each_high_drum_on_its_low_one() {
    let (mut s, hits) = drums_hitting(&[Pad::Splash, Pad::HighBongo, Pad::HighConga, Pad::HighTimbale]);

    moved_by(&mut s, &hits, 1).unwrap();

    assert_eq!(pads_hit(&s), [Some(Pad::Tambourine), Some(Pad::LowBongo), Some(Pad::LowConga), Some(Pad::LowTimbale)]);
}

#[test]
fn the_high_tom_moved_up_one_lands_on_the_closed_hat_the_next_row_though_a_lower_note() {
    let (mut s, hits) = drums_hitting(&[Pad::HighTom]);

    moved_by(&mut s, &hits, 1).unwrap();

    assert_eq!(pads_hit(&s), [Some(Pad::ClosedHat)]);
}

#[test]
fn claudes_shift_pad_1_on_the_kick_and_the_closed_hat_proposes_the_rim_and_the_open_hat() {
    let (mut s, _) = drums_hitting(&[Pad::Kick, Pad::ClosedHat]);

    let proposal = s.transform_notes(drums_bar(1), Transform::ShiftPad { pads: 1 }).unwrap();

    let mut proposed: Vec<(u64, Option<Pad>)> = proposal.picked_ignoring_locks()[0].added.iter().map(|hit| (hit.start_tick, Pad::at_pitch(hit.pitch))).collect();
    proposed.sort_unstable_by_key(|(start, _)| *start);
    assert_eq!(proposed, [(0, Some(Pad::Rim)), (SIXTEENTH, Some(Pad::OpenHat))]);
}

#[test]
fn claudes_shift_pad_1_takes_each_pad_to_the_next_up_the_kits_list_from_the_kick_to_the_clave() {
    for step in PADS.windows(2) {
        let (mut s, _) = drums_hitting(&[step[0]]);

        let proposal = s.transform_notes(drums_bar(1), Transform::ShiftPad { pads: 1 }).unwrap();

        assert_eq!(Pad::at_pitch(proposal.picked_ignoring_locks()[0].added[0].pitch), Some(step[1]), "{:?} one pad up", step[0]);
    }
}

#[test]
fn claudes_shift_pad_minus_1_takes_the_snare_to_the_rim_and_the_crash_to_the_open_hat() {
    let (mut s, _) = drums_hitting(&[Pad::Snare, Pad::Crash]);

    let proposal = s.transform_notes(drums_bar(1), Transform::ShiftPad { pads: -1 }).unwrap();

    let mut proposed: Vec<(u64, Option<Pad>)> = proposal.picked_ignoring_locks()[0].added.iter().map(|hit| (hit.start_tick, Pad::at_pitch(hit.pitch))).collect();
    proposed.sort_unstable_by_key(|(start, _)| *start);
    assert_eq!(proposed, [(0, Some(Pad::Rim)), (SIXTEENTH, Some(Pad::OpenHat))]);
}
