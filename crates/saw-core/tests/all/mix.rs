use crate::common;

use common::{C4, SIXTEENTH, four_four, new_session, saved_json};
use saw_core::{
    Clip, Command, CommandError, Lyric, MixChange, MixError, Note, NotesWrite, Project, REST_VOLUME, Session, Sound, TrackId, TrackKind,
    TrackSetting,
};
use serde_json::json;

fn synth_bass_and_lead() -> (Session, [TrackId; 3]) {
    let mut s = new_session();
    for name in ["Bass", "Lead"] {
        s.edit(vec![Command::AddTrack { name: name.to_string(), kind: TrackKind::Instrument(Sound::Synth) }]).unwrap();
    }
    let ids = [0, 1, 2].map(|i| s.project().tracks()[i].id);
    (s, ids)
}

fn levels_in_list_order(s: &Session) -> Vec<f32> {
    s.project().track_levels().iter().map(|(_, level)| *level).collect()
}

fn set(s: &mut Session, track: TrackId, setting: TrackSetting) -> bool {
    s.set_track_setting(track, setting).expect("the setting is one a track can have")
}

#[test]
fn a_track_starts_unmuted_unsoloed_at_rest_and_showing_both_ways() {
    let (s, _) = synth_bass_and_lead();

    for track in s.project().tracks() {
        assert!(!track.strip.muted && !track.strip.soloed);
        assert_eq!(track.strip.volume, REST_VOLUME);
        assert!(track.shown_on_others && track.shows_others);
    }
    assert!(s.project().others_shown());
    assert_eq!(levels_in_list_order(&s), [1.0, 1.0, 1.0], "every track plays as it always has");
}

#[test]
fn a_muted_track_is_silent_and_the_others_are_not() {
    let (mut s, [_, bass, _]) = synth_bass_and_lead();

    assert!(set(&mut s, bass, TrackSetting::Muted(true)));

    assert_eq!(levels_in_list_order(&s), [1.0, 0.0, 1.0]);
}

#[test]
fn soloing_silences_every_track_that_is_not_soloed() {
    let (mut s, [synth, bass, _]) = synth_bass_and_lead();

    set(&mut s, bass, TrackSetting::Soloed(true));
    assert_eq!(levels_in_list_order(&s), [0.0, 1.0, 0.0]);

    set(&mut s, synth, TrackSetting::Soloed(true));
    assert_eq!(levels_in_list_order(&s), [1.0, 1.0, 0.0], "several tracks can be soloed together");

    set(&mut s, synth, TrackSetting::Soloed(false));
    set(&mut s, bass, TrackSetting::Soloed(false));
    assert_eq!(levels_in_list_order(&s), [1.0, 1.0, 1.0]);
}

#[test]
fn a_track_that_is_both_muted_and_soloed_is_silent() {
    let (mut s, [_, bass, _]) = synth_bass_and_lead();

    set(&mut s, bass, TrackSetting::Soloed(true));
    set(&mut s, bass, TrackSetting::Muted(true));

    assert_eq!(levels_in_list_order(&s), [0.0, 0.0, 0.0]);
}

#[test]
fn volume_only_turns_a_track_down_from_silent_up_to_as_written_at_the_top_of_the_fader() {
    let (mut s, [synth, bass, lead]) = synth_bass_and_lead();
    assert_eq!(REST_VOLUME, 1.0, "a fader rests at its top");

    set(&mut s, synth, TrackSetting::Volume(0.0));
    set(&mut s, bass, TrackSetting::Volume(HALF_WAY_UP_THE_FADER));
    set(&mut s, lead, TrackSetting::Volume(0.9));
    set(&mut s, lead, TrackSetting::Volume(1.0));

    let [silent, half_way, full] = levels_in_list_order(&s)[..] else { panic!("three tracks") };
    assert_eq!(silent, 0.0);
    assert!(
        (half_way - 0.25).abs() < 1e-6,
        "half the fader's travel is a quarter of the level, so its lower part is not all near-silence: {half_way}"
    );
    assert_eq!(full, 1.0, "no louder than the notes were written, so no fader can make the sum distort");
}

#[test]
fn a_volume_outside_the_fader_or_a_track_that_is_not_there_is_refused() {
    let (mut s, [synth, _, _]) = synth_bass_and_lead();
    let before = s.save_point();

    for bad in [-0.1, 1.1, f32::NAN, f32::INFINITY] {
        assert_eq!(s.set_track_setting(synth, TrackSetting::Volume(bad)), Err(CommandError::BadVolume));
    }
    assert_eq!(
        s.set_track_setting(TrackId(99), TrackSetting::Muted(true)),
        Err(CommandError::UnknownTrack(TrackId(99)))
    );
    assert_eq!(levels_in_list_order(&s), [1.0, 1.0, 1.0]);
    assert_eq!(s.save_point(), before, "a refusal is not a change to save");
}

#[test]
fn a_setting_is_not_an_undo_step_and_undo_does_not_touch_it() {
    let (mut s, [synth, bass, _]) = synth_bass_and_lead();
    let steps = s.done_step_ids();
    s.edit(vec![Command::AddNote { track: synth, pitch: C4, start_tick: 0, duration_ticks: SIXTEENTH, velocity: 100, lyric: Lyric::NONE }])
        .unwrap();

    set(&mut s, bass, TrackSetting::Muted(true));
    set(&mut s, bass, TrackSetting::Volume(HALF_WAY_UP_THE_FADER));
    s.set_others_shown(false);
    assert_eq!(s.done_step_ids().len(), steps.len() + 1, "only the note is a step");

    s.undo().unwrap();
    assert!(s.project().timeline_notes().is_empty(), "undo takes the note back");
    assert!(s.project().tracks()[1].strip.muted, "undo does not take the mute back");
    assert_eq!(s.project().tracks()[1].strip.volume, 0.5);
    assert!(!s.project().others_shown());
}

#[test]
fn a_setting_marks_the_project_unsaved_until_it_is_saved_and_undo_cannot_clear_it() {
    let (mut s, [_, bass, _]) = synth_bass_and_lead();
    let saved = s.save_point();
    s.mark_saved(saved);
    assert!(!s.has_unsaved_changes());

    assert!(set(&mut s, bass, TrackSetting::Soloed(true)));
    assert!(s.has_unsaved_changes());
    s.undo().unwrap();
    s.redo().unwrap();
    assert!(
        s.has_unsaved_changes(),
        "undoing and redoing a step comes back to the saved step, but the solo is still not on disk"
    );

    let saved = s.save_point();
    s.mark_saved(saved);
    assert!(!s.has_unsaved_changes());
}

#[test]
fn turning_off_other_tracks_notes_marks_the_project_unsaved() {
    let (mut s, _) = synth_bass_and_lead();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert!(s.set_others_shown(false));

    assert!(s.has_unsaved_changes());
}

#[test]
fn a_setting_that_changes_nothing_is_not_a_change_to_save() {
    let (mut s, [_, bass, _]) = synth_bass_and_lead();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert!(!set(&mut s, bass, TrackSetting::Muted(false)));
    assert!(!set(&mut s, bass, TrackSetting::Volume(REST_VOLUME)));
    assert!(!s.set_others_shown(true));

    assert!(!s.has_unsaved_changes());
}

#[test]
fn a_change_made_while_a_save_is_being_written_is_still_to_be_saved() {
    let (mut s, [_, bass, _]) = synth_bass_and_lead();
    let point_taken_before_the_file_is_written = s.save_point();
    set(&mut s, bass, TrackSetting::Muted(true));
    s.mark_saved(point_taken_before_the_file_is_written);

    assert!(s.has_unsaved_changes());
}

#[test]
fn a_setting_leaves_an_open_proposal_alone() {
    let (mut s, [_, bass, _]) = synth_bass_and_lead();
    let id = s.write_notes(NotesWrite::new("Bass", 1, 1, "1.1.000 C2 1/4 v100")).unwrap().id;

    set(&mut s, bass, TrackSetting::Muted(true));
    set(&mut s, bass, TrackSetting::ShownOnOthers(false));
    s.set_others_shown(false);

    assert_eq!(s.proposal().map(|p| p.id), Some(id));
}

#[test]
fn a_proposal_is_heard_through_the_same_mute_solo_and_volume() {
    let (mut s, [_, bass, _]) = synth_bass_and_lead();
    set(&mut s, bass, TrackSetting::Volume(0.4));
    s.write_notes(NotesWrite::new("Bass", 1, 1, "1.1.000 C2 1/4 v100")).unwrap();

    assert_eq!(
        s.audible().track_levels(),
        s.project().track_levels(),
        "what is heard while the proposal plays is the project with it applied, at the same levels"
    );
}

#[test]
fn a_deleted_track_comes_back_with_its_settings() {
    let (mut s, [_, bass, _]) = synth_bass_and_lead();
    set(&mut s, bass, TrackSetting::Muted(true));
    set(&mut s, bass, TrackSetting::Volume(0.3));
    set(&mut s, bass, TrackSetting::ShowsOthers(false));

    s.edit(vec![Command::RemoveTrack { track: bass }]).unwrap();
    s.undo().unwrap();

    let back = &s.project().tracks()[1];
    assert_eq!((back.strip.muted, back.strip.volume, back.shows_others), (true, 0.3, false));
}

#[test]
fn the_switches_for_other_tracks_notes_are_kept_for_each_track_and_for_the_project() {
    let (mut s, [synth, bass, _]) = synth_bass_and_lead();

    assert!(set(&mut s, bass, TrackSetting::ShownOnOthers(false)));
    assert!(set(&mut s, synth, TrackSetting::ShowsOthers(false)));
    assert!(s.set_others_shown(false));

    let tracks = s.project().tracks();
    assert_eq!((tracks[0].shown_on_others, tracks[0].shows_others), (true, false));
    assert_eq!((tracks[1].shown_on_others, tracks[1].shows_others), (false, true));
    assert!(!s.project().others_shown());
}

#[test]
fn every_setting_is_saved_with_the_project_and_comes_back() {
    let (mut s, [synth, bass, lead]) = synth_bass_and_lead();
    set(&mut s, synth, TrackSetting::Muted(true));
    set(&mut s, bass, TrackSetting::Soloed(true));
    set(&mut s, bass, TrackSetting::Volume(0.35));
    set(&mut s, lead, TrackSetting::ShownOnOthers(false));
    set(&mut s, lead, TrackSetting::ShowsOthers(false));
    s.set_others_shown(false);

    let back = Project::from_file_text(&s.project().to_file_text()).unwrap();

    assert_eq!(&back, s.project());
    assert_eq!(saved_json(s.project())["tracks"][1]["volume"], json!(0.35));
}

#[test]
fn a_project_saved_before_there_were_such_settings_opens_with_all_of_them_at_rest() {
    let demo = Project::demo();
    let mut file = saved_json(&demo);
    file.as_object_mut().unwrap().remove("others_shown");
    let track = file["tracks"][0].as_object_mut().unwrap();
    for setting in ["muted", "soloed", "volume", "shown_on_others", "shows_others"] {
        assert!(track.remove(setting).is_some(), "{setting} is written to the file");
    }

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert_eq!(opened, demo);
}

#[test]
fn a_file_with_a_volume_that_is_no_volume_is_damaged() {
    for bad in [json!(1.5), json!(-0.2), json!("loud")] {
        let mut file = saved_json(&Project::demo());
        file["tracks"][0]["volume"] = bad.clone();

        let refusal = Project::from_file_text(&file.to_string()).unwrap_err().to_string();

        assert!(refusal.starts_with("it is damaged"), "{bad}: {refusal}");
    }
}

fn asking_nothing_of(track: &'static str) -> MixChange<'static> {
    MixChange {
        track,
        muted: None,
        soloed: None,
        volume_percent: None,
    }
}

#[test]
fn the_model_mutes_solos_and_sets_the_volume_of_a_track_by_name_in_one_go() {
    let (mut s, _) = synth_bass_and_lead();

    let done = s.mix_track(MixChange { muted: Some(true), volume_percent: Some(60), ..asking_nothing_of("Bass") }).unwrap();

    let bass = &s.project().tracks()[1];
    assert!(bass.strip.muted && !bass.strip.soloed);
    assert_eq!(bass.strip.volume, 0.6 * REST_VOLUME);
    assert_eq!(done, ["Muted \"Bass\"", "Volume \"Bass\" 100% → 60%"]);

    let done = s.mix_track(MixChange { muted: Some(false), soloed: Some(true), ..asking_nothing_of("Bass") }).unwrap();
    assert_eq!(done, ["Unmuted \"Bass\"", "Soloed \"Bass\""]);
    assert_eq!(levels_in_list_order(&s), [0.0, 0.36, 0.0], "the bass alone, at its volume");
}

#[test]
fn what_the_model_sets_is_saved_with_the_project_and_is_not_an_undo_step() {
    let (mut s, _) = synth_bass_and_lead();
    let steps = s.done_step_ids().len();
    let saved = s.save_point();
    s.mark_saved(saved);

    s.mix_track(MixChange { soloed: Some(true), ..asking_nothing_of("Lead") }).unwrap();

    assert_eq!(s.done_step_ids().len(), steps);
    assert!(s.has_unsaved_changes());
}

#[test]
fn a_mix_change_that_cannot_be_made_changes_nothing_and_says_what_to_do() {
    let (mut s, _) = synth_bass_and_lead();
    let before = s.project().clone();

    let no_track = s.mix_track(MixChange { muted: Some(true), ..asking_nothing_of("Keys") }).unwrap_err();
    assert_eq!(
        no_track.to_string(),
        "nothing was changed: there is no track named \"Keys\". The tracks are: \"Synth\", \"Bass\", \"Lead\"."
    );

    let too_loud = s.mix_track(MixChange { muted: Some(true), volume_percent: Some(120), ..asking_nothing_of("Bass") }).unwrap_err();
    assert_eq!(too_loud, MixError::BadVolume { percent: 120 });
    assert!(!s.project().tracks()[1].strip.muted, "the mute asked beside a bad volume is not made either: all or nothing");
    assert!(too_loud.to_string().contains("0 (silent) to 100"), "{too_loud}");

    let nothing = s.mix_track(asking_nothing_of("Bass")).unwrap_err();
    assert!(nothing.to_string().contains("give at least one of muted, soloed and volume"), "{nothing}");

    let already = s.mix_track(MixChange { muted: Some(false), volume_percent: Some(100), ..asking_nothing_of("Bass") }).unwrap_err();
    assert_eq!(
        already.to_string(),
        "nothing was changed: the track is already set that way: it is not muted, not soloed, at volume 100. (If it \
         cannot be heard and is not muted, another track is soloed.)"
    );

    assert_eq!(s.project(), &before);
}

#[test]
fn only_what_changed_is_said() {
    let (mut s, _) = synth_bass_and_lead();
    s.mix_track(MixChange { muted: Some(true), ..asking_nothing_of("Bass") }).unwrap();

    let done = s.mix_track(MixChange { muted: Some(true), soloed: Some(true), ..asking_nothing_of("Bass") }).unwrap();

    assert_eq!(done, ["Soloed \"Bass\""]);
}

#[test]
fn a_mix_change_by_the_model_leaves_an_open_proposal_alone() {
    let (mut s, _) = synth_bass_and_lead();
    s.write_notes(NotesWrite::new("Synth", 1, 1, "1.1.000 C4 1/4 v100")).unwrap();

    s.mix_track(MixChange { muted: Some(true), ..asking_nothing_of("Bass") }).unwrap();

    assert!(s.proposal().is_some());
}

#[test]
fn the_context_tells_the_model_how_each_track_is_set_where_it_is_not_at_rest() {
    let (mut s, _) = synth_bass_and_lead();
    let at_rest = s.chat_context(&[], None);
    assert!(at_rest.contains("\"Bass\" (a synth): one clip, \"Bass\" every bar; no notes\n"), "nothing is said of a track at rest: {at_rest}");
    assert!(!at_rest.contains("soloed"), "{at_rest}");

    s.mix_track(MixChange { muted: Some(true), volume_percent: Some(60), ..asking_nothing_of("Bass") }).unwrap();
    s.mix_track(MixChange { soloed: Some(true), ..asking_nothing_of("Lead") }).unwrap();

    let context = s.chat_context(&[], None);
    assert!(context.contains("\"Bass\" (a synth; muted, volume 60%): one clip, \"Bass\" every bar; no notes\n"), "{context}");
    assert!(context.contains("\"Lead\" (a synth; soloed): one clip, \"Lead\" every bar; no notes\n"), "{context}");
    assert!(
        context.contains("\"Synth\" (a synth; silent while another track is soloed): one clip, \"Synth\" every bar; no notes\n"),
        "a track neither muted nor soloed is said to be silent all the same: {context}"
    );
    assert!(context.contains("While a track is soloed, only soloed tracks are heard."), "{context}");

    s.mix_track(MixChange { muted: Some(true), ..asking_nothing_of("Lead") }).unwrap();
    let context = s.chat_context(&[], None);
    assert!(
        context.contains("\"Lead\" (a synth; muted, so silent though soloed): one clip, \"Lead\" every bar; no notes\n"),
        "muted and soloed is told as silent, not as heard alone: {context}"
    );
}

#[test]
fn a_drum_tracks_mix_is_told_after_its_pads() {
    let (mut s, _) = synth_bass_and_lead();
    s.edit(vec![Command::AddTrack { name: "Drums".to_string(), kind: TrackKind::Instrument(Sound::DrumKit) }]).unwrap();
    s.mix_track(MixChange { muted: Some(true), volume_percent: Some(60), ..asking_nothing_of("Drums") }).unwrap();

    let context = s.chat_context(&[], None);

    assert!(context.contains("high-tom, closed-hat, open-hat, crash, ride, china, splash; muted, volume 60%): one clip, \"Drums\" every bar; no notes\n"), "{context}");
}

#[test]
fn setting_the_volume_a_track_is_told_to_have_is_no_change() {
    let (mut s, [_, bass, _]) = synth_bass_and_lead();
    let between_two_fader_steps_as_only_a_hand_made_file_has_it = 0.605 * REST_VOLUME;
    set(&mut s, bass, TrackSetting::Volume(between_two_fader_steps_as_only_a_hand_made_file_has_it));

    let same = s.mix_track(MixChange { volume_percent: Some(61), ..asking_nothing_of("Bass") }).unwrap_err();

    assert!(matches!(same, MixError::AlreadySo { volume_percent: 61, .. }), "{same}");
}

#[test]
fn the_context_tells_the_model_which_tracks_notes_are_not_drawn_behind_others() {
    let (mut s, [_, bass, lead]) = synth_bass_and_lead();
    let as_it_starts = s.chat_context(&[], None);
    assert!(!as_it_starts.contains("drawn behind"), "nothing is said while every switch is as it starts: {as_it_starts}");

    set(&mut s, bass, TrackSetting::ShownOnOthers(false));
    set(&mut s, lead, TrackSetting::ShowsOthers(false));
    s.set_others_shown(false);

    let context = s.chat_context(&[], None);
    assert!(context.contains("\"Bass\" (a synth; its notes are not drawn behind other tracks): one clip, \"Bass\" every bar; no notes\n"), "{context}");
    assert!(context.contains("\"Lead\" (a synth; other tracks' notes are not drawn behind it): one clip, \"Lead\" every bar; no notes\n"), "{context}");
    assert!(context.contains("No track's notes are drawn behind another's"), "{context}");
}

#[test]
fn unsoloing_a_track_says_it_is_unsoloed() {
    let (mut s, _) = synth_bass_and_lead();
    s.mix_track(MixChange { soloed: Some(true), ..asking_nothing_of("Bass") }).unwrap();

    let done = s.mix_track(MixChange { soloed: Some(false), ..asking_nothing_of("Bass") }).unwrap();

    assert_eq!(done, ["Unsoloed \"Bass\""]);
}

#[test]
fn a_track_that_is_not_there_is_said_before_nothing_asked() {
    let (mut s, _) = synth_bass_and_lead();

    let refused = s.mix_track(asking_nothing_of("Keys")).unwrap_err();

    assert!(matches!(refused, MixError::UnknownTrack { .. }), "{refused}");
}

#[test]
fn a_volume_past_the_top_is_said_before_settings_the_track_already_has() {
    let (mut s, _) = synth_bass_and_lead();

    let refused = s.mix_track(MixChange { muted: Some(false), volume_percent: Some(101), ..asking_nothing_of("Bass") }).unwrap_err();

    assert_eq!(refused, MixError::BadVolume { percent: 101 });
}

const TWO_OCTAVES: u8 = 24;
const HALF_WAY_UP_THE_FADER: f32 = 0.5;
const A_QUARTER_OF_FULL_LEVEL: f32 = 0.25;

fn bass_and_keys_each_with_a_note() -> (Project, TrackId, TrackId) {
    let mut p = four_four();
    let bass = p.add_track_playing("Bass", Sound::Bass);
    let keys = p.add_track_playing("Keys", Sound::ElectricPiano);
    for (track, pitch) in [(bass, C4 - TWO_OCTAVES), (keys, C4)] {
        let clip = p.add_clip(Clip::midi(SIXTEENTH, vec![Note::new(pitch, 0, SIXTEENTH, 100)]));
        p.place_clip(track, clip, 0);
    }
    (p, bass, keys)
}

fn set_on_project(p: &mut Project, track: TrackId, setting: TrackSetting) {
    p.set_track_setting(track, setting).expect("the setting is one a track can have");
}

#[test]
fn a_track_alone_is_the_project_with_only_that_track_and_its_notes_heard_at_its_volume_whatever_its_mute() {
    let (mut p, bass, keys) = bass_and_keys_each_with_a_note();
    set_on_project(&mut p, keys, TrackSetting::Muted(true));
    set_on_project(&mut p, keys, TrackSetting::Volume(HALF_WAY_UP_THE_FADER));

    let alone = p.track_alone(keys);

    assert_eq!(alone.track_levels(), vec![(keys, A_QUARTER_OF_FULL_LEVEL)], "a half-way fader plays at a quarter, as in playback");
    let notes = alone.timeline_notes();
    assert_eq!(notes.len(), 1);
    assert_eq!((notes[0].track, notes[0].pitch), (keys, C4));
    assert_eq!(alone.length_ticks(), p.length_ticks());
    assert_eq!(alone.tempo_bpm(), p.tempo_bpm());
    assert!(p.track_alone(bass).tracks().iter().all(|track| track.id == bass && track.name == "Bass"));
}

#[test]
fn a_track_alone_is_heard_when_another_track_is_soloed_and_when_it_is_soloed_itself() {
    let (mut p, bass, keys) = bass_and_keys_each_with_a_note();
    set_on_project(&mut p, bass, TrackSetting::Soloed(true));

    assert_eq!(p.track_alone(keys).track_levels(), vec![(keys, 1.0)]);
    assert_eq!(p.track_alone(bass).track_levels(), vec![(bass, 1.0)]);
    assert!(p.track_alone(bass).tracks().iter().all(|track| !track.strip.soloed && !track.strip.muted));
}

#[test]
fn a_track_not_in_the_project_alone_leaves_no_track_and_no_note() {
    let (p, _, _) = bass_and_keys_each_with_a_note();

    let alone = p.track_alone(TrackId(u32::MAX));

    assert!(alone.tracks().is_empty());
    assert!(alone.timeline_notes().is_empty());
}

#[test]
fn a_track_starts_open_and_folds_on_its_own_without_an_undo_step() {
    let (mut s, [_, bass, _]) = synth_bass_and_lead();
    assert!(s.project().tracks().iter().all(|track| !track.folded));
    let steps_before = s.done_step_ids().len();

    assert!(set(&mut s, bass, TrackSetting::Folded(true)));
    assert!(!set(&mut s, bass, TrackSetting::Folded(true)), "folding a folded track changes nothing");

    let folded: Vec<bool> = s.project().tracks().iter().map(|track| track.folded).collect();
    assert_eq!(folded, [false, true, false]);
    assert!(s.has_unsaved_changes());
    assert_eq!(s.done_step_ids().len(), steps_before);
    assert!(set(&mut s, bass, TrackSetting::Folded(false)));
    assert!(!s.project().tracks().iter().any(|track| track.folded));
}

#[test]
fn a_folded_track_is_saved_folded_and_an_open_one_writes_nothing_of_it() {
    let (mut s, [_, bass, _]) = synth_bass_and_lead();
    assert!(saved_json(s.project())["tracks"][1].get("folded").is_none());

    set(&mut s, bass, TrackSetting::Folded(true));

    assert_eq!(saved_json(s.project())["tracks"][1]["folded"], json!(true));
    let back = Project::from_file_text(&s.project().to_file_text()).unwrap();
    assert_eq!(&back, s.project());
    assert!(back.tracks()[1].folded);
}
