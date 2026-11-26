//! A track's mute, solo and volume, and the switches for other tracks'
//! notes: settings that are saved with the project but are not undo steps.
//! Observed through `Session` and `Project`.

mod common;

use common::{C4, SIXTEENTH};
use saw_core::{
    Command, CommandError, MixChange, MixError, NotesWrite, Project, REST_VOLUME, Session, Sound, TimeSignature, TrackId, TrackSetting,
};
use serde_json::{Value, json};

/// A session over a project with three tracks: Synth, Bass and Lead.
fn session() -> (Session, [TrackId; 3]) {
    let mut s = Session::new(Project::empty(TimeSignature::new(4, 4)));
    for name in ["Bass", "Lead"] {
        s.edit(vec![Command::AddTrack { name: name.to_string(), sound: Sound::Synth }]).unwrap();
    }
    let ids = [0, 1, 2].map(|i| s.project().tracks()[i].id);
    (s, ids)
}

/// How loud each track plays, in the order of the list: 1 is as loud as a track plays at rest.
fn levels(s: &Session) -> Vec<f32> {
    s.project().track_levels().iter().map(|(_, level)| *level).collect()
}

fn set(s: &mut Session, track: TrackId, setting: TrackSetting) -> bool {
    s.set_track_setting(track, setting).expect("the setting is one a track can have")
}

#[test]
fn a_track_starts_unmuted_unsoloed_at_rest_and_showing_both_ways() {
    let (s, _) = session();

    for track in s.project().tracks() {
        assert!(!track.muted && !track.soloed);
        assert_eq!(track.volume, REST_VOLUME);
        assert!(track.shown_on_others && track.shows_others);
    }
    assert!(s.project().others_shown());
    assert_eq!(levels(&s), [1.0, 1.0, 1.0], "every track plays as it always has");
}

#[test]
fn a_muted_track_is_silent_and_the_others_are_not() {
    let (mut s, [_, bass, _]) = session();

    assert!(set(&mut s, bass, TrackSetting::Muted(true)));

    assert_eq!(levels(&s), [1.0, 0.0, 1.0]);
}

#[test]
fn soloing_silences_every_track_that_is_not_soloed() {
    let (mut s, [synth, bass, _]) = session();

    set(&mut s, bass, TrackSetting::Soloed(true));
    assert_eq!(levels(&s), [0.0, 1.0, 0.0]);

    // Several tracks can be soloed together.
    set(&mut s, synth, TrackSetting::Soloed(true));
    assert_eq!(levels(&s), [1.0, 1.0, 0.0]);

    set(&mut s, synth, TrackSetting::Soloed(false));
    set(&mut s, bass, TrackSetting::Soloed(false));
    assert_eq!(levels(&s), [1.0, 1.0, 1.0]);
}

#[test]
fn a_track_that_is_both_muted_and_soloed_is_silent() {
    let (mut s, [_, bass, _]) = session();

    set(&mut s, bass, TrackSetting::Soloed(true));
    set(&mut s, bass, TrackSetting::Muted(true));

    assert_eq!(levels(&s), [0.0, 0.0, 0.0]);
}

#[test]
fn volume_only_turns_a_track_down_from_silent_up_to_as_written_at_the_top_of_the_fader() {
    let (mut s, [synth, bass, lead]) = session();
    assert_eq!(REST_VOLUME, 1.0, "a fader rests at its top");

    set(&mut s, synth, TrackSetting::Volume(0.0));
    set(&mut s, bass, TrackSetting::Volume(0.5));
    set(&mut s, lead, TrackSetting::Volume(0.9));
    set(&mut s, lead, TrackSetting::Volume(1.0));

    let [silent, half_way, full] = levels(&s)[..] else { panic!("three tracks") };
    assert_eq!(silent, 0.0);
    // Half the fader's travel is a quarter of the level: the lower part of the fader is not all near-silence.
    assert!((half_way - 0.25).abs() < 1e-6, "{half_way}");
    // No louder than the notes were written: nothing a fader does can make the sum distort.
    assert_eq!(full, 1.0);
}

#[test]
fn a_volume_outside_the_fader_or_a_track_that_is_not_there_is_refused() {
    let (mut s, [synth, _, _]) = session();
    let before = s.save_point();

    for bad in [-0.1, 1.1, f32::NAN, f32::INFINITY] {
        assert_eq!(s.set_track_setting(synth, TrackSetting::Volume(bad)), Err(CommandError::BadVolume));
    }
    assert_eq!(
        s.set_track_setting(TrackId(99), TrackSetting::Muted(true)),
        Err(CommandError::UnknownTrack(TrackId(99)))
    );
    assert_eq!(levels(&s), [1.0, 1.0, 1.0]);
    // A refusal is not a change to save: the save point is where it was.
    assert_eq!(s.save_point(), before);
}

#[test]
fn a_setting_is_not_an_undo_step_and_undo_does_not_touch_it() {
    let (mut s, [synth, bass, _]) = session();
    let steps = s.done_step_ids();
    s.edit(vec![Command::AddNote { track: synth, pitch: C4, start_tick: 0, duration_ticks: SIXTEENTH, velocity: 100 }])
        .unwrap();

    set(&mut s, bass, TrackSetting::Muted(true));
    set(&mut s, bass, TrackSetting::Volume(0.5));
    s.set_others_shown(false);
    assert_eq!(s.done_step_ids().len(), steps.len() + 1, "only the note is a step");

    // Undo takes the note back, not the mute.
    s.undo().unwrap();
    assert!(s.project().timeline_notes().is_empty());
    assert!(s.project().tracks()[1].muted);
    assert_eq!(s.project().tracks()[1].volume, 0.5);
    assert!(!s.project().others_shown());
}

#[test]
fn a_setting_marks_the_project_unsaved_until_it_is_saved_and_undo_cannot_clear_it() {
    let (mut s, [_, bass, _]) = session();
    let saved = s.save_point();
    s.mark_saved(saved);
    assert!(!s.has_unsaved_changes());

    assert!(set(&mut s, bass, TrackSetting::Soloed(true)));
    assert!(s.has_unsaved_changes());
    // Undoing something else and redoing it comes back to the saved step, but the solo is still not on disk.
    s.undo().unwrap();
    s.redo().unwrap();
    assert!(s.has_unsaved_changes());

    let saved = s.save_point();
    s.mark_saved(saved);
    assert!(!s.has_unsaved_changes());
}

#[test]
fn turning_off_other_tracks_notes_marks_the_project_unsaved() {
    let (mut s, _) = session();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert!(s.set_others_shown(false));

    assert!(s.has_unsaved_changes());
}

#[test]
fn a_setting_that_changes_nothing_is_not_a_change_to_save() {
    let (mut s, [_, bass, _]) = session();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert!(!set(&mut s, bass, TrackSetting::Muted(false)));
    assert!(!set(&mut s, bass, TrackSetting::Volume(REST_VOLUME)));
    assert!(!s.set_others_shown(true));

    assert!(!s.has_unsaved_changes());
}

#[test]
fn a_change_made_while_a_save_is_being_written_is_still_to_be_saved() {
    let (mut s, [_, bass, _]) = session();
    // The point is taken, the file is written, and meanwhile the user mutes a track.
    let point = s.save_point();
    set(&mut s, bass, TrackSetting::Muted(true));
    s.mark_saved(point);

    assert!(s.has_unsaved_changes());
}

#[test]
fn a_setting_leaves_an_open_proposal_alone() {
    let (mut s, [_, bass, _]) = session();
    let id = s.write_notes(NotesWrite::new("Bass", 1, 1, "1.1.000 C2 1/4 v100")).unwrap().id;

    set(&mut s, bass, TrackSetting::Muted(true));
    set(&mut s, bass, TrackSetting::ShownOnOthers(false));
    s.set_others_shown(false);

    assert_eq!(s.proposal().map(|p| p.id), Some(id));
}

#[test]
fn a_proposal_is_heard_through_the_same_mute_solo_and_volume() {
    let (mut s, [_, bass, _]) = session();
    set(&mut s, bass, TrackSetting::Volume(0.4));
    s.write_notes(NotesWrite::new("Bass", 1, 1, "1.1.000 C2 1/4 v100")).unwrap();

    // What is heard while the proposal plays is the project with it applied: its tracks' levels are the same.
    assert_eq!(s.audible().track_levels(), s.project().track_levels());
}

#[test]
fn a_deleted_track_comes_back_with_its_settings() {
    let (mut s, [_, bass, _]) = session();
    set(&mut s, bass, TrackSetting::Muted(true));
    set(&mut s, bass, TrackSetting::Volume(0.3));
    set(&mut s, bass, TrackSetting::ShowsOthers(false));

    s.edit(vec![Command::RemoveTrack { track: bass }]).unwrap();
    s.undo().unwrap();

    let back = &s.project().tracks()[1];
    assert_eq!((back.muted, back.volume, back.shows_others), (true, 0.3, false));
}

#[test]
fn the_switches_for_other_tracks_notes_are_kept_for_each_track_and_for_the_project() {
    let (mut s, [synth, bass, _]) = session();

    assert!(set(&mut s, bass, TrackSetting::ShownOnOthers(false)));
    assert!(set(&mut s, synth, TrackSetting::ShowsOthers(false)));
    assert!(s.set_others_shown(false));

    let tracks = s.project().tracks();
    assert_eq!((tracks[0].shown_on_others, tracks[0].shows_others), (true, false));
    assert_eq!((tracks[1].shown_on_others, tracks[1].shows_others), (false, true));
    assert!(!s.project().others_shown());
}

/// The saved text of `p`, as JSON.
fn saved(p: &Project) -> Value {
    serde_json::from_str(&p.to_file_text()).unwrap()
}

#[test]
fn every_setting_is_saved_with_the_project_and_comes_back() {
    let (mut s, [synth, bass, lead]) = session();
    set(&mut s, synth, TrackSetting::Muted(true));
    set(&mut s, bass, TrackSetting::Soloed(true));
    set(&mut s, bass, TrackSetting::Volume(0.35));
    set(&mut s, lead, TrackSetting::ShownOnOthers(false));
    set(&mut s, lead, TrackSetting::ShowsOthers(false));
    s.set_others_shown(false);

    let back = Project::from_file_text(&s.project().to_file_text()).unwrap();

    assert_eq!(&back, s.project());
    assert_eq!(saved(s.project())["tracks"][1]["volume"], json!(0.35));
}

#[test]
fn a_project_saved_before_there_were_such_settings_opens_with_all_of_them_at_rest() {
    let demo = Project::demo();
    let mut file = saved(&demo);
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
        let mut file = saved(&Project::demo());
        file["tracks"][0]["volume"] = bad.clone();

        let refusal = Project::from_file_text(&file.to_string()).unwrap_err().to_string();

        assert!(refusal.starts_with("it is damaged"), "{bad}: {refusal}");
    }
}

// --- The mix as the model sets it: a track by its name, the volume as a percentage of the fader. ---

/// A change to the track `track` that asks for nothing yet.
fn mix(track: &'static str) -> MixChange<'static> {
    MixChange {
        track,
        muted: None,
        soloed: None,
        volume_percent: None,
    }
}

#[test]
fn the_model_mutes_solos_and_sets_the_volume_of_a_track_by_name_in_one_go() {
    let (mut s, _) = session();

    let done = s.mix_track(MixChange { muted: Some(true), volume_percent: Some(60), ..mix("Bass") }).unwrap();

    let bass = &s.project().tracks()[1];
    assert!(bass.muted && !bass.soloed);
    assert_eq!(bass.volume, 0.6 * REST_VOLUME);
    assert_eq!(done, ["\"Bass\" muted", "\"Bass\" volume 100% → 60%"]);

    let done = s.mix_track(MixChange { muted: Some(false), soloed: Some(true), ..mix("Bass") }).unwrap();
    assert_eq!(done, ["\"Bass\" unmuted", "\"Bass\" soloed"]);
    assert_eq!(levels(&s), [0.0, 0.36, 0.0], "the bass alone, at its volume");
}

#[test]
fn what_the_model_sets_is_saved_with_the_project_and_is_not_an_undo_step() {
    let (mut s, _) = session();
    let steps = s.done_step_ids().len();
    s.mark_saved(s.save_point());

    s.mix_track(MixChange { soloed: Some(true), ..mix("Lead") }).unwrap();

    assert_eq!(s.done_step_ids().len(), steps);
    assert!(s.has_unsaved_changes());
}

#[test]
fn a_mix_change_that_cannot_be_made_changes_nothing_and_says_what_to_do() {
    let (mut s, _) = session();
    let before = s.project().clone();

    let no_track = s.mix_track(MixChange { muted: Some(true), ..mix("Keys") }).unwrap_err();
    assert_eq!(
        no_track.to_string(),
        "nothing was changed: there is no track named \"Keys\". The tracks are: \"Synth\", \"Bass\", \"Lead\"."
    );

    // The mute is not made either: all or nothing.
    let too_loud = s.mix_track(MixChange { muted: Some(true), volume_percent: Some(120), ..mix("Bass") }).unwrap_err();
    assert_eq!(too_loud, MixError::BadVolume { percent: 120 });
    assert!(too_loud.to_string().contains("0 (silent) to 100"), "{too_loud}");

    let nothing = s.mix_track(mix("Bass")).unwrap_err();
    assert!(nothing.to_string().contains("give at least one of muted, soloed and volume"), "{nothing}");

    let already = s.mix_track(MixChange { muted: Some(false), volume_percent: Some(100), ..mix("Bass") }).unwrap_err();
    assert_eq!(
        already.to_string(),
        "nothing was changed: the track is already set that way: it is not muted, not soloed, at volume 100. (If it \
         cannot be heard and is not muted, another track is soloed.)"
    );

    assert_eq!(s.project(), &before);
}

#[test]
fn only_what_changed_is_said() {
    let (mut s, _) = session();
    s.mix_track(MixChange { muted: Some(true), ..mix("Bass") }).unwrap();

    let done = s.mix_track(MixChange { muted: Some(true), soloed: Some(true), ..mix("Bass") }).unwrap();

    assert_eq!(done, ["\"Bass\" soloed"]);
}

#[test]
fn a_mix_change_by_the_model_leaves_an_open_proposal_alone() {
    let (mut s, _) = session();
    s.write_notes(NotesWrite::new("Synth", 1, 1, "1.1.000 C4 1/4 v100")).unwrap();

    s.mix_track(MixChange { muted: Some(true), ..mix("Bass") }).unwrap();

    assert!(s.proposal().is_some());
}

#[test]
fn the_context_tells_the_model_how_each_track_is_set_where_it_is_not_at_rest() {
    let (mut s, _) = session();
    let at_rest = s.chat_context(&[], None);
    assert!(at_rest.contains("\"Bass\" (a synth): no notes\n"), "nothing is said of a track at rest: {at_rest}");
    assert!(!at_rest.contains("soloed"), "{at_rest}");

    s.mix_track(MixChange { muted: Some(true), volume_percent: Some(60), ..mix("Bass") }).unwrap();
    s.mix_track(MixChange { soloed: Some(true), ..mix("Lead") }).unwrap();

    let context = s.chat_context(&[], None);
    assert!(context.contains("\"Bass\" (a synth; muted, volume 60%): no notes\n"), "{context}");
    assert!(context.contains("\"Lead\" (a synth; soloed): no notes\n"), "{context}");
    // The synth is neither muted nor soloed, and is silent all the same: that is said of it.
    assert!(context.contains("\"Synth\" (a synth; silent while another track is soloed): no notes\n"), "{context}");
    assert!(context.contains("While a track is soloed, only soloed tracks are heard."), "{context}");

    // Muted and soloed is silent, and is not told as if it were heard alone.
    s.mix_track(MixChange { muted: Some(true), ..mix("Lead") }).unwrap();
    let context = s.chat_context(&[], None);
    assert!(context.contains("\"Lead\" (a synth; muted, so silent though soloed): no notes\n"), "{context}");
}

#[test]
fn a_drum_tracks_mix_is_told_after_its_pads() {
    let (mut s, _) = session();
    s.edit(vec![Command::AddTrack { name: "Drums".to_string(), sound: Sound::DrumKit }]).unwrap();
    s.mix_track(MixChange { muted: Some(true), volume_percent: Some(60), ..mix("Drums") }).unwrap();

    let context = s.chat_context(&[], None);

    assert!(context.contains("high-tom, closed-hat, open-hat; muted, volume 60%): no notes\n"), "{context}");
}

#[test]
fn setting_the_volume_a_track_is_told_to_have_is_no_change() {
    let (mut s, [_, bass, _]) = session();
    // Between two steps of the fader, as only a file made by hand could leave it: told as 61%.
    set(&mut s, bass, TrackSetting::Volume(0.605 * REST_VOLUME));

    let same = s.mix_track(MixChange { volume_percent: Some(61), ..mix("Bass") }).unwrap_err();

    assert!(matches!(same, MixError::AlreadySo { volume_percent: 61, .. }), "{same}");
}

#[test]
fn the_context_tells_the_model_which_tracks_notes_are_not_drawn_behind_others() {
    let (mut s, [_, bass, lead]) = session();
    let as_it_starts = s.chat_context(&[], None);
    assert!(!as_it_starts.contains("drawn behind"), "nothing is said while every switch is as it starts: {as_it_starts}");

    set(&mut s, bass, TrackSetting::ShownOnOthers(false));
    set(&mut s, lead, TrackSetting::ShowsOthers(false));
    s.set_others_shown(false);

    let context = s.chat_context(&[], None);
    assert!(context.contains("\"Bass\" (a synth; its notes are not drawn behind other tracks): no notes\n"), "{context}");
    assert!(context.contains("\"Lead\" (a synth; other tracks' notes are not drawn behind it): no notes\n"), "{context}");
    assert!(context.contains("No track's notes are drawn behind another's"), "{context}");
}

#[test]
fn unsoloing_a_track_says_it_is_no_longer_soloed() {
    let (mut s, _) = session();
    s.mix_track(MixChange { soloed: Some(true), ..mix("Bass") }).unwrap();

    let done = s.mix_track(MixChange { soloed: Some(false), ..mix("Bass") }).unwrap();

    assert_eq!(done, ["\"Bass\" no longer soloed"]);
}

#[test]
fn a_track_that_is_not_there_is_said_before_nothing_asked() {
    let (mut s, _) = session();

    let refused = s.mix_track(mix("Keys")).unwrap_err();

    assert!(matches!(refused, MixError::UnknownTrack { .. }), "{refused}");
}

#[test]
fn a_volume_past_the_top_is_said_before_settings_the_track_already_has() {
    let (mut s, _) = session();

    let refused = s.mix_track(MixChange { muted: Some(false), volume_percent: Some(101), ..mix("Bass") }).unwrap_err();

    assert_eq!(refused, MixError::BadVolume { percent: 101 });
}
