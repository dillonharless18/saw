use crate::common;

use common::{BAR, C4, QUARTER, four_four};
use saw_core::{
    BadLine, BarSpan, BarsCopy, Clip, ClipId, CommandError, CopyError, MixError, Note, NoteId, NoteRef, NotesError, RegionError, Session, SettingsError, Sound,
    NotesWrite, TrackChange, TrackChangeError, TrackId, Transform, TransformError, TransformTarget, WriteError,
};

const NOTE_3_IN_CLIP_2: NoteRef = NoteRef { clip: ClipId(2), note: NoteId(3) };

#[test]
fn no_clip_at_names_the_track_its_gap_and_its_clips() {
    let gap = BarSpan { first: 9, last: 12 };
    let clips = vec![BarSpan { first: 1, last: 8 }, BarSpan { first: 13, last: 16 }];
    let refusal = CommandError::NoClipAt { track: TrackId(1), name: "Bass".into(), gap, clips };
    assert_eq!(refusal.to_string(), "\"Bass\" has no clip at bars 9 to 12. Its clips are bars 1 to 8 and 13 to 16.");
}

#[test]
fn no_clip_at_with_one_bar_and_one_clip_says_bar_and_clip() {
    let refusal = CommandError::NoClipAt { track: TrackId(1), name: "Bass".into(), gap: BarSpan { first: 4, last: 4 }, clips: vec![BarSpan { first: 3, last: 3 }] };
    assert_eq!(refusal.to_string(), "\"Bass\" has no clip at bar 4. Its clip is bar 3.");
}

#[test]
fn an_unknown_note_is_named_by_its_note_and_clip() {
    assert_eq!(CommandError::UnknownNote(NOTE_3_IN_CLIP_2).to_string(), "no note 3 in clip 2");
}

#[test]
fn a_note_to_restore_that_is_there_is_named_by_its_note_and_clip() {
    assert_eq!(CommandError::NoteExists(NOTE_3_IN_CLIP_2).to_string(), "note 3 already exists in clip 2");
}

#[test]
fn out_of_range_names_the_note_or_calls_it_the_new_note() {
    assert_eq!(
        CommandError::OutOfRange(Some(NOTE_3_IN_CLIP_2)).to_string(),
        "note 3 in clip 2 would start outside its clip or the project, or leave MIDI's 0\u{2013}127 pitch/velocity range"
    );
    assert_eq!(
        CommandError::OutOfRange(None).to_string(),
        "the new note would start outside its clip or the project, or leave MIDI's 0\u{2013}127 pitch/velocity range"
    );
}

#[test]
fn too_short_names_the_note_or_calls_it_the_new_note() {
    assert_eq!(CommandError::TooShort(Some(NOTE_3_IN_CLIP_2)).to_string(), "note 3 in clip 2 would be shorter than one tick");
    assert_eq!(CommandError::TooShort(None).to_string(), "the new note would be shorter than one tick");
}

#[test]
fn bad_length_states_the_range_and_what_was_given() {
    assert_eq!(CommandError::BadLength { bars: 0 }.to_string(), "a project must be 1 to 999 bars long (got 0)");
}

#[test]
fn clips_that_would_overlap_name_their_track() {
    assert_eq!(CommandError::ClipsWouldOverlap { track: "Keys".to_string() }.to_string(), "clips on \"Keys\" would then overlap");
}

#[test]
fn a_clip_of_no_length_is_named() {
    assert_eq!(CommandError::NoClipLength { clip: "Verse".to_string() }.to_string(), "\"Verse\" would then last no time at all");
}

#[test]
fn bad_tempo_states_the_range() {
    assert_eq!(CommandError::BadTempo.to_string(), "the tempo must be 20 to 300 bpm");
}

#[test]
fn no_step_says_a_step_needs_a_length() {
    assert_eq!(CommandError::NoStep.to_string(), "notes cannot be quantised to a step of no length");
}

#[test]
fn clips_that_do_not_fit_say_how() {
    assert_eq!(
        CommandError::ClipsDoNotFit.to_string(),
        "the clips do not fit the project: a track would play a clip that is not there, or a clip would go past the end of the clips"
    );
}

#[test]
fn a_blank_track_name_is_refused_as_no_name() {
    assert_eq!(CommandError::BadTrackName { name: "  ".into() }.to_string(), "a track needs a name");
    assert_eq!(CommandError::BadTrackName { name: String::new() }.to_string(), "a track needs a name");
}

#[test]
fn a_taken_track_name_is_quoted_without_its_space() {
    assert_eq!(CommandError::BadTrackName { name: "  Bass ".into() }.to_string(), "there is already a track called \"Bass\"");
}

#[test]
fn an_unknown_track_is_named_by_its_id() {
    assert_eq!(CommandError::UnknownTrack(TrackId(99)).to_string(), "there is no track 99");
}

#[test]
fn a_track_to_restore_that_is_there_is_named_by_its_id() {
    assert_eq!(CommandError::TrackExists(TrackId(5)).to_string(), "track 5 is already there");
}

#[test]
fn the_last_track_refusal_says_a_project_keeps_one() {
    assert_eq!(CommandError::LastTrack.to_string(), "a project keeps at least one track");
}

#[test]
fn a_sound_change_with_notes_says_why_and_what_to_do_instead() {
    assert_eq!(
        CommandError::SoundChangeNeedsNoNotes { track: TrackId(1) }.to_string(),
        "a track's sound can only be changed to or from the drum kit while the track has no notes: its notes would mean something else. Delete its notes first, or add a new track"
    );
}

#[test]
fn a_bad_volume_says_the_fader_runs_from_0_to_1() {
    assert_eq!(CommandError::BadVolume.to_string(), "a track's volume is from 0 (silent) to 1");
}

#[test]
fn not_a_pad_names_the_note_and_lists_every_pad_with_its_pitch() {
    let pads = "kick C2, rim C#2, snare D2, clap D#2, low tom A2, mid tom B2, high tom D3, closed hat F#2, open hat A#2, crash C#3, ride D#3, china E3, splash G3, tambourine F#3, cowbell G#3, high bongo C4, low bongo C#4, high conga D#4, low conga E4, high timbale F4, low timbale F#4, shaker A#4, clave D#5";
    assert_eq!(
        CommandError::NotAPad(None).to_string(),
        format!("the new note would be on a drum track, which takes only hits on its pads: {pads}")
    );
    assert_eq!(
        CommandError::NotAPad(Some(NOTE_3_IN_CLIP_2)).to_string(),
        format!("note 3 in clip 2 would be on a drum track, which takes only hits on its pads: {pads}")
    );
}

#[test]
fn a_bad_cycle_says_what_a_cycle_must_be_and_what_was_given() {
    assert_eq!(
        CommandError::BadLoop { start_tick: 3840, end_tick: 0, length_ticks: 15360 }.to_string(),
        "a cycle must have its end after its start and lie inside the project (ticks 0 to 15360); got 3840 to 0"
    );
}

fn names(each: &[&str]) -> Vec<String> {
    each.iter().map(|name| name.to_string()).collect()
}

const BACKWARDS: RegionError = RegionError::BadBarRange { start_bar: 4, end_bar: 3 };
const BACKWARDS_SAID: &str = "bad bar range: start_bar 4, end_bar 3. Bars count from 1 and end_bar must not be before start_bar.";

#[test]
fn a_write_to_a_track_that_is_not_there_lists_the_tracks_exactly() {
    let unknown = WriteError::UnknownTrack { name: "Keys".into(), known: names(&["Synth", "Bass"]) };
    assert_eq!(unknown.to_string(), "nothing was written: there is no track named \"Keys\". The tracks are: \"Synth\", \"Bass\".");
}

#[test]
fn a_write_to_a_track_that_is_not_there_in_a_project_with_no_tracks_says_there_are_none() {
    let unknown = WriteError::UnknownTrack { name: "Keys".into(), known: Vec::new() };
    assert_eq!(unknown.to_string(), "nothing was written: there is no track named \"Keys\". There are no tracks.");
}

#[test]
fn a_write_over_a_bad_range_or_unreadable_notes_says_nothing_was_written_and_what_is_wrong_with_them() {
    assert_eq!(WriteError::Region(BACKWARDS).to_string(), format!("nothing was written: {BACKWARDS_SAID}"));
    let unreadable = NotesError { lines: vec![BadLine { line: 2, text: "5.1 C3".into(), problem: "no length".into() }] };
    assert_eq!(
        WriteError::Notes(unreadable).to_string(),
        "nothing was written: could not read 1 of the note lines. Each line must be: bar.beat.tick pitch length velocity, \
         for example `5.1.000 C3 1/8 v96`, then its lyric in double quotes if it is sung to one, as in `5.1.000 C3 1/8 v96 \"star\"`.\n\
         line 2 `5.1 C3`: no length\n"
    );
}

#[test]
fn a_write_with_notes_outside_its_bars_lists_them() {
    let outside = WriteError::OutsideBars { positions: names(&["4.1.000", "4.2.000"]), bars: "bar 3".into() };
    assert_eq!(
        outside.to_string(),
        "nothing was written: every note must start in bar 3, the bars being replaced, but these do not: 4.1.000, 4.2.000. Widen the range or move the notes."
    );
}

#[test]
fn a_write_refused_for_a_missing_clip_names_the_note_and_where_the_clips_are() {
    let gap = CommandError::NoClipAt { track: TrackId(1), name: "Bass".into(), gap: BarSpan { first: 9, last: 12 }, clips: vec![BarSpan { first: 1, last: 8 }] };
    let refused = WriteError::Refused { position: "9.1.000".into(), reason: gap };
    assert_eq!(
        refused.to_string(),
        "nothing was written: the note at 9.1.000 cannot be placed: \"Bass\" has no clip at bars 9 to 12. Its clip is bars 1 to 8."
    );
}

#[test]
fn a_write_the_project_refuses_for_another_reason_names_the_note_and_the_reason_and_no_clip() {
    let refused = WriteError::Refused { position: "1.1.000".into(), reason: CommandError::OutOfRange(None) };
    assert_eq!(
        refused.to_string(),
        "nothing was written: the note at 1.1.000 cannot be placed (the new note would start outside its clip or the project, \
         or leave MIDI's 0–127 pitch/velocity range)."
    );
}

#[test]
fn writing_past_the_end_of_a_one_bar_project_says_it_is_1_bar_long() {
    let beyond = |length_bars| WriteError::BeyondProject { bars: "bars 1 to 4".into(), length_bars }.to_string();
    assert_eq!(
        beyond(1),
        "nothing was written: bars 1 to 4 reaches beyond the end of the project, which is 1 bar long. Write within it, or make the project longer first."
    );
    assert_eq!(
        beyond(3),
        "nothing was written: bars 1 to 4 reaches beyond the end of the project, which is 3 bars long. Write within it, or make the project longer first."
    );
}

#[test]
fn a_write_of_the_wrong_kind_for_the_open_proposal_says_what_to_do() {
    assert_eq!(
        WriteError::PlainAmongVariations { labels: names(&["busy", "sparse"]) }.to_string(),
        "nothing was written: the open proposal offers variations (\"busy\", \"sparse\"), and this write has no variation label. \
         To add to them, give it the label of the variation it belongs to (write it once for each variation that should have it), \
         or a new label for one more variation. To replace them all with a single change, call again with extend false as the \
         first write of your answer."
    );
    assert_eq!(
        WriteError::VariationBesidePlain.to_string(),
        "nothing was written: the open proposal is a single change with no variations, and this write has a variation label. \
         To add to it, write with variation null. To offer variations in its place, start again: label every write, the first \
         of them with extend false as the first write of your answer."
    );
}

#[test]
fn a_write_to_a_full_proposal_or_of_nothing_over_nothing_says_why() {
    assert_eq!(
        WriteError::TooManyVariations { max: 9 }.to_string(),
        "nothing was written: the proposal already has 9 variations, the most it can hold. Reuse an existing label to replace one of them."
    );
    assert_eq!(
        WriteError::NothingToChange { bars: "bar 3".into() }.to_string(),
        "nothing was written: no notes were given and no notes start in bar 3, so there is nothing to change."
    );
}

#[test]
fn a_copy_from_a_track_that_is_not_there_lists_the_tracks_exactly() {
    assert_eq!(
        CopyError::UnknownTrack { name: "Keys".into(), known: names(&["Synth", "Bass"]) }.to_string(),
        "nothing was copied: there is no track named \"Keys\". The tracks are: \"Synth\", \"Bass\"."
    );
}

#[test]
fn a_copy_over_a_bad_range_says_what_is_wrong_with_the_range() {
    assert_eq!(CopyError::Region(BACKWARDS).to_string(), format!("nothing was copied: {BACKWARDS_SAID}"));
}

#[test]
fn a_copy_no_times_says_times_must_be_at_least_1() {
    assert_eq!(CopyError::NoTimes.to_string(), "nothing was copied: times must be at least 1 (copy the bars at least once)");
}

#[test]
fn a_copy_onto_itself_names_both_ranges_and_where_to_copy_instead() {
    assert_eq!(
        CopyError::OntoItself { from: "bars 3 to 4".into(), to: "bars 4 to 5".into() }.to_string(),
        "nothing was copied: the copies would land on the bars being copied (bars 3 to 4 copied to bars 4 to 5). Copy to bars \
         that start after the last bar copied, or end before the first."
    );
}

#[test]
fn a_copy_of_nothing_from_one_track_names_the_track() {
    assert_eq!(
        CopyError::NothingToCopy { from: "bars 1 to 2".into(), to: "bars 7 to 8".into(), track: Some("Synth".into()), onto_track: None }.to_string(),
        "nothing was copied: no notes start in bars 1 to 2 on the track \"Synth\", and none in bars 7 to 8 where they would go, \
         so there is nothing to copy or to clear. (Notes that are only proposed are copied by a call that joins their proposal: \
         one made in the same answer, or with extend true.)"
    );
}

#[test]
fn a_copy_of_nothing_from_every_track_says_on_any_track() {
    assert_eq!(
        CopyError::NothingToCopy { from: "bar 1".into(), to: "bar 7".into(), track: None, onto_track: None }.to_string(),
        "nothing was copied: no notes start in bar 1 on any track, and none in bar 7 where they would go, so there is nothing \
         to copy or to clear. (Notes that are only proposed are copied by a call that joins their proposal: one made in the \
         same answer, or with extend true.)"
    );
}

#[test]
fn a_copy_with_no_label_among_variations_lists_them_and_asks_for_a_label() {
    assert_eq!(
        CopyError::AmongVariations { labels: names(&["busy"]) }.to_string(),
        "nothing was copied: the open proposal offers variations (\"busy\"), and this copy has no variation label. Give it the \
         label of the variation whose notes it should copy (copy once for each variation that should have it)."
    );
}

#[test]
fn a_copy_with_a_label_beside_a_plain_proposal_says_to_copy_with_variation_null() {
    assert_eq!(
        CopyError::BesidePlain.to_string(),
        "nothing was copied: the open proposal is a single change with no variations, and this copy has a variation label. \
         Copy with variation null to add to it."
    );
}

#[test]
fn a_copy_joining_a_proposal_that_no_longer_applies_says_so_and_why_with_no_position() {
    assert_eq!(
        CopyError::JoinedNoLongerApplies { label: String::new(), reason: CommandError::UnknownNote(NOTE_3_IN_CLIP_2) }.to_string(),
        "nothing was copied: the open proposal can no longer be applied to the music as it is now (no note 3 in clip 2), so its \
         notes cannot be copied. If the change is still wanted, propose it again against the notes as they are now with extend false."
    );
}

#[test]
fn a_copy_joining_a_variation_that_no_longer_applies_names_it_and_keeps_no_full_stop_of_the_reason_inside_the_brackets() {
    let gap = CommandError::NoClipAt { track: TrackId(1), name: "Bass".into(), gap: BarSpan { first: 9, last: 12 }, clips: vec![BarSpan { first: 1, last: 8 }] };
    assert_eq!(
        CopyError::JoinedNoLongerApplies { label: "busy".into(), reason: gap }.to_string(),
        "nothing was copied: variation \"busy\" of the open proposal can no longer be applied to the music as it is now \
         (\"Bass\" has no clip at bars 9 to 12. Its clip is bars 1 to 8), so its notes cannot be copied. If the change is \
         still wanted, propose it again against the notes as they are now with extend false."
    );
}

#[test]
fn a_copy_the_proposal_refuses_says_what_the_write_refusal_says() {
    let full = WriteError::TooManyVariations { max: 9 };
    assert_eq!(CopyError::Proposal(full.clone()).to_string(), full.to_string());
}

#[test]
fn a_copy_past_the_end_of_a_one_bar_project_says_it_is_1_bar_long() {
    let beyond = |length_bars| CopyError::BeyondProject { to: "bars 5 to 10".into(), length_bars }.to_string();
    assert_eq!(
        beyond(1),
        "nothing was copied: the copies would fill bars 5 to 10, but the project is 1 bar long. Make it longer with set_project \
         first, or copy fewer times."
    );
    assert_eq!(
        beyond(8),
        "nothing was copied: the copies would fill bars 5 to 10, but the project is 8 bars long. Make it longer with set_project \
         first, or copy fewer times."
    );
    let from_beyond = |length_bars| CopyError::FromBeyondProject { from: "bars 8 to 9".into(), length_bars }.to_string();
    assert_eq!(
        from_beyond(1),
        "nothing was copied: bars 8 to 9 cannot be copied, because the project is 1 bar long. Copy bars that are in the project."
    );
    assert_eq!(
        from_beyond(8),
        "nothing was copied: bars 8 to 9 cannot be copied, because the project is 8 bars long. Copy bars that are in the project."
    );
}

#[test]
fn a_mix_of_a_track_that_is_not_there_lists_the_tracks_exactly() {
    assert_eq!(
        MixError::UnknownTrack { name: "Keys".into(), known: names(&["Synth"]) }.to_string(),
        "nothing was changed: there is no track named \"Keys\". The tracks are: \"Synth\"."
    );
}

#[test]
fn a_mix_that_asks_nothing_names_what_it_can_set() {
    assert_eq!(MixError::NothingAsked.to_string(), "nothing was changed: give at least one of muted, soloed and volume");
}

#[test]
fn a_mix_above_full_volume_says_the_range_and_to_turn_the_others_down() {
    assert_eq!(
        MixError::BadVolume { percent: 120 }.to_string(),
        "nothing was changed: a track's volume is from 0 (silent) to 100 (the top of its fader, where it plays as written), \
         not 120. A track cannot be made louder than written: turn the others down."
    );
}

#[test]
fn a_soloed_track_already_so_says_soloed() {
    assert_eq!(
        MixError::AlreadySo { muted: true, soloed: true, volume_percent: 60 }.to_string(),
        "nothing was changed: the track is already set that way: it is muted, soloed, at volume 60. (If it cannot be heard \
         and is not muted, another track is soloed.)"
    );
}

#[test]
fn a_sound_there_is_not_is_refused_with_every_sound_by_its_word_and_its_name_and_the_word_for_an_audio_track() {
    assert_eq!(
        TrackChangeError::UnknownSound { word: "piano".into() }.to_string(),
        "nothing was changed: there is no sound \"piano\". The sounds are: synth (Synth), bass (Bass), sub-bass (Sub bass), \
         epiano (Electric piano), organ (Organ), bell (Bell), warm-pad (Warm pad), strings (Strings), pluck (Pluck), lead (Lead), \
         brass (Brass), flute (Flute), alto-sax (Alto sax), tenor-sax (Tenor sax), baritone-sax (Baritone sax), drums (Drums); or audio to add an audio track."
    );
}

#[test]
fn a_track_change_the_project_refuses_says_the_projects_reason() {
    assert_eq!(TrackChangeError::Refused(CommandError::LastTrack).to_string(), "nothing was changed: a project keeps at least one track");
}

#[test]
fn a_settings_change_the_project_refuses_says_the_projects_reason() {
    assert_eq!(SettingsError::Refused(CommandError::BadTempo).to_string(), "nothing was changed: the tempo must be 20 to 300 bpm");
}

#[test]
fn a_transformed_note_the_project_refuses_is_said_with_its_position_and_the_projects_reason() {
    let mut p = four_four();
    let shared = p.add_clip(Clip::midi(BAR, vec![Note::new(C4, 0, QUARTER, 100)]));
    let synth = p.add_track("Synth");
    let drums = p.add_track_playing("Drums", Sound::DrumKit);
    p.place_clip(synth, shared, 0);
    p.place_clip(drums, shared, 0);
    let mut s = Session::new(p);
    let bar_1_of_the_synth = TransformTarget::Bars { track: "Synth", start_bar: 1, end_bar: 1, pitches: "" };

    let refused = s.transform_notes(bar_1_of_the_synth, Transform::Transpose { semitones: 12 }).unwrap_err();

    assert_eq!(refused, TransformError::Refused { position: "1.1.000".into(), reason: CommandError::NotAPad(None) });
    assert_eq!(
        refused.to_string(),
        "nothing was proposed: the note at 1.1.000 was refused: the new note would be on a drum track, which takes only hits on \
         its pads: kick C2, rim C#2, snare D2, clap D#2, low tom A2, mid tom B2, high tom D3, closed hat F#2, open hat A#2, crash \
         C#3, ride D#3, china E3, splash G3, tambourine F#3, cowbell G#3, high bongo C4, low bongo C#4, high conga D#4, low conga E4, \
         high timbale F4, low timbale F#4, shaker A#4, clave D#5"
    );
    assert_eq!(s.proposal(), None);
}

#[test]
fn too_long_names_the_note_or_calls_it_the_new_note_and_states_the_longest() {
    assert_eq!(
        CommandError::TooLong(Some(NOTE_3_IN_CLIP_2)).to_string(),
        "note 3 in clip 2 would be longer than 1099511627776 ticks"
    );
    assert_eq!(CommandError::TooLong(None).to_string(), "the new note would be longer than 1099511627776 ticks");
}

#[test]
fn no_ids_left_says_what_ran_out_of_numbers() {
    assert_eq!(
        CommandError::NoIdsLeft.to_string(),
        "there are no ids left to number it with: the clip has numbered as many notes as it can, or the project as many tracks and clips"
    );
}

#[test]
fn too_many_tracks_states_the_most_and_what_to_do() {
    assert_eq!(CommandError::TooManyTracks { max: 7 }.to_string(), "a project holds at most 7 tracks; delete one before adding another");
}

const ODD_TRACK: &str = "Lead \"x\"\n<y>";
const ODD_TRACK_QUOTED: &str = r#""Lead \"x\"\n\u003cy\u003e""#;
const ODD_MISSING: &str = "Keys \"k\" <v>";
const ODD_MISSING_QUOTED: &str = r#""Keys \"k\" \u003cv\u003e""#;

fn with_one_oddly_named_track() -> Session {
    let mut s = common::new_session();
    s.change_track(TrackChange::Rename { track: "Synth", name: ODD_TRACK }).unwrap();
    s
}

fn names_both_tracks_only_as_one_escaped_string(refusal: &str, nothing: &str) {
    assert_eq!(
        refusal,
        format!("{nothing}there is no track named {ODD_MISSING_QUOTED}. The tracks are: {ODD_TRACK_QUOTED}.")
    );
    assert!(!refusal.contains('<') && !refusal.contains('\n'), "{refusal}");
}

#[test]
fn write_notes_names_an_oddly_named_track_and_the_tracks_there_each_as_one_escaped_string() {
    let mut s = with_one_oddly_named_track();
    let refusal = s.write_notes(NotesWrite::new(ODD_MISSING, 1, 1, "1.1.000 C3 1/4 v100")).map(|_| ()).unwrap_err().to_string();
    names_both_tracks_only_as_one_escaped_string(&refusal, "nothing was written: ");
}

#[test]
fn a_copy_names_an_oddly_named_track_and_the_tracks_there_each_as_one_escaped_string() {
    let mut s = with_one_oddly_named_track();
    let copy = BarsCopy { track: Some(ODD_MISSING), to_track: None, from_start_bar: 1, from_end_bar: 1, to_start_bar: 2, to_beat: 0, times: 1, variation: None, into: None, summary: "", on_top: false };
    let refusal = s.copy_bars(copy).map(|_| ()).unwrap_err().to_string();
    names_both_tracks_only_as_one_escaped_string(&refusal, "nothing was copied: ");
}

#[test]
fn a_transform_names_an_oddly_named_track_and_the_tracks_there_each_as_one_escaped_string() {
    let mut s = with_one_oddly_named_track();
    let target = TransformTarget::Bars { track: ODD_MISSING, start_bar: 1, end_bar: 1, pitches: "" };
    let refusal = s.transform_notes(target, Transform::Transpose { semitones: 1 }).map(|_| ()).unwrap_err().to_string();
    names_both_tracks_only_as_one_escaped_string(&refusal, "nothing was proposed: ");
}

#[test]
fn change_track_names_an_oddly_named_track_and_the_tracks_there_each_as_one_escaped_string() {
    let mut s = with_one_oddly_named_track();
    let refusal = s.change_track(TrackChange::Delete { track: ODD_MISSING }).map(|_| ()).unwrap_err().to_string();
    names_both_tracks_only_as_one_escaped_string(&refusal, "nothing was changed: ");
}
