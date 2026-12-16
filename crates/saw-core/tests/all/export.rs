use crate::common::track_names;
use saw_core::export::{ReverbStemToWrite, SilentTracks, StemToWrite, export_of, midi_file_name, mix_file_name, stem_file_name, track_export, track_named};
use saw_core::{Automated, Command, CurveEdit, PluginRef, Project, Sound, TimeSignature, TrackId, TrackKind, TrackSetting, track_midi_file};

#[test]
fn a_name_a_file_cannot_hold_is_made_safe_and_an_empty_one_is_untitled() {
    assert_eq!(midi_file_name("Song"), "Song.mid");
    assert_eq!(midi_file_name("Untitled"), "Untitled.mid");
    assert_eq!(midi_file_name("A/B: C\\D"), "A-B- C-D.mid");
    assert_eq!(midi_file_name("tab\there"), "tab-here.mid");
    assert_eq!(midi_file_name("..hidden"), "hidden.mid");
    assert_eq!(midi_file_name("  "), "Untitled.mid");
    assert_eq!(midi_file_name("..."), "Untitled.mid");
}

#[test]
fn a_stem_is_named_with_its_tracks_number_in_two_digits_and_its_name_made_safe() {
    assert_eq!(stem_file_name(1, "Bass"), "01 Bass.wav");
    assert_eq!(stem_file_name(12, "Keys"), "12 Keys.wav");
    assert_eq!(stem_file_name(123, "Lead"), "123 Lead.wav");
    assert_eq!(stem_file_name(3, "Verse: Pad/2"), "03 Verse- Pad-2.wav");
    assert_eq!(stem_file_name(4, " "), "04 Untitled.wav");
}

#[test]
fn every_track_instrument_or_audio_has_a_stem_numbered_by_its_place_in_the_track_list() {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let synth = project.add_track_playing("Keys", Sound::Synth);
    let vox = project.add_track_of_kind("Vox", TrackKind::Audio);
    let bass = project.add_track_playing("Bass", Sound::Bass);
    let drums = project.add_track_playing("Kit", Sound::DrumKit);

    assert_eq!(
        export_of(&project, SilentTracks::Include).stems,
        [
            StemToWrite { track: synth, file_name: "01 Keys.wav".to_string() },
            StemToWrite { track: vox, file_name: "02 Vox.wav".to_string() },
            StemToWrite { track: bass, file_name: "03 Bass.wav".to_string() },
            StemToWrite { track: drums, file_name: "04 Kit.wav".to_string() },
        ]
    );
}

fn keys_vox_and_kit() -> Project {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    project.add_track_playing("Keys", Sound::Synth);
    project.add_track_of_kind("Vox", TrackKind::Audio);
    project.add_track_playing("Kit", Sound::DrumKit);
    project
}

#[test]
fn with_no_send_turned_up_there_is_no_reverb_stem() {
    assert_eq!(export_of(&keys_vox_and_kit(), SilentTracks::Include).reverb, None);
}

#[test]
fn with_a_send_turned_up_and_silent_tracks_included_the_reverb_stem_is_numbered_after_the_tracks_stems_and_fed_by_every_track_muted_or_not() {
    let mut project = keys_vox_and_kit();
    let every_track: Vec<_> = project.tracks().iter().map(|track| track.id).collect();
    project.apply(Command::SetTrackSend { track: every_track[1], send: 1 }).unwrap();
    project.set_track_setting(every_track[0], TrackSetting::Muted(true)).unwrap();
    project.set_track_setting(every_track[2], TrackSetting::Soloed(true)).unwrap();

    assert_eq!(export_of(&project, SilentTracks::Include).reverb, Some(ReverbStemToWrite { sending: every_track, file_name: "04 Reverb.wav".to_string() }));
}

fn keys_vox_bass_kit() -> (Project, [TrackId; 4]) {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let keys = project.add_track_playing("Keys", Sound::Synth);
    let vox = project.add_track_of_kind("Vox", TrackKind::Audio);
    let bass = project.add_track_playing("Bass", Sound::Bass);
    let kit = project.add_track_playing("Kit", Sound::DrumKit);
    (project, [keys, vox, bass, kit])
}

fn set(project: &mut Project, track: TrackId, setting: TrackSetting) {
    project.apply(Command::SetTrackSetting { track, setting }).unwrap();
}

fn stem_names(project: &Project, silent: SilentTracks) -> Vec<String> {
    export_of(project, silent).stems.into_iter().map(|stem| stem.file_name).collect()
}

#[test]
fn a_muted_track_left_out_has_no_stem_and_the_stems_left_keep_their_track_list_numbers() {
    let (mut project, [_, vox, ..]) = keys_vox_bass_kit();
    set(&mut project, vox, TrackSetting::Muted(true));

    assert_eq!(stem_names(&project, SilentTracks::LeaveOut), ["01 Keys.wav", "03 Bass.wav", "04 Kit.wav"]);
    assert_eq!(track_names(&export_of(&project, SilentTracks::LeaveOut).project), ["Keys", "Bass", "Kit"]);
}

#[test]
fn tracks_silenced_by_another_tracks_solo_are_left_out_and_a_muted_soloed_one_too() {
    let (mut project, [keys, _, bass, _]) = keys_vox_bass_kit();
    set(&mut project, bass, TrackSetting::Soloed(true));
    set(&mut project, keys, TrackSetting::Soloed(true));
    set(&mut project, keys, TrackSetting::Muted(true));

    assert_eq!(project.silent_tracks().len(), 3);
    assert_eq!(stem_names(&project, SilentTracks::LeaveOut), ["03 Bass.wav"]);
    assert_eq!(track_names(&export_of(&project, SilentTracks::LeaveOut).project), ["Bass"]);
}

#[test]
fn with_silent_tracks_included_every_track_is_exported_as_before() {
    let (mut project, [keys, _, bass, _]) = keys_vox_bass_kit();
    set(&mut project, keys, TrackSetting::Muted(true));
    set(&mut project, bass, TrackSetting::Soloed(true));

    assert_eq!(stem_names(&project, SilentTracks::Include), ["01 Keys.wav", "02 Vox.wav", "03 Bass.wav", "04 Kit.wav"]);
    assert_eq!(export_of(&project, SilentTracks::Include).project, project);
}

#[test]
fn with_no_silent_track_leaving_them_out_leaves_out_nothing() {
    let (project, _) = keys_vox_bass_kit();

    assert!(project.silent_tracks().is_empty());
    assert_eq!(export_of(&project, SilentTracks::LeaveOut).project, project);
    assert_eq!(export_of(&project, SilentTracks::LeaveOut), export_of(&project, SilentTracks::Include));
}

#[test]
fn a_track_left_out_does_not_feed_the_reverb_stem_which_keeps_its_number_after_the_whole_track_list() {
    let (mut project, [keys, vox, bass, kit]) = keys_vox_bass_kit();
    project.apply(Command::SetTrackSend { track: keys, send: 1 }).unwrap();
    project.apply(Command::SetTrackSend { track: vox, send: 1 }).unwrap();
    set(&mut project, vox, TrackSetting::Muted(true));

    let reverb = export_of(&project, SilentTracks::LeaveOut).reverb;

    assert_eq!(reverb, Some(ReverbStemToWrite { sending: vec![keys, bass, kit], file_name: "05 Reverb.wav".to_string() }));
}

#[test]
fn with_the_only_send_up_on_a_track_left_out_there_is_no_reverb_stem() {
    let (mut project, [_, vox, ..]) = keys_vox_bass_kit();
    project.apply(Command::SetTrackSend { track: vox, send: 1 }).unwrap();
    set(&mut project, vox, TrackSetting::Muted(true));

    assert_eq!(export_of(&project, SilentTracks::LeaveOut).reverb, None);
    assert!(export_of(&project, SilentTracks::Include).reverb.is_some());
}

fn send_curve(project: &mut Project, track: TrackId, points: &[(u64, f32)]) {
    for &(tick, value) in points {
        project.apply(Command::EditCurve { of: Automated::ReverbSend(track), edit: CurveEdit::Add { tick, value } }).unwrap();
    }
}

#[test]
fn a_send_curve_that_turns_the_send_up_somewhere_gives_a_reverb_stem_though_the_slider_is_down() {
    let mut project = keys_vox_and_kit();
    let every_track: Vec<_> = project.tracks().iter().map(|track| track.id).collect();
    send_curve(&mut project, every_track[1], &[(0, 0.0), (3_840, 40.0)]);

    assert_eq!(export_of(&project, SilentTracks::Include).reverb, Some(ReverbStemToWrite { sending: every_track, file_name: "04 Reverb.wav".to_string() }));
}

#[test]
fn a_send_curve_held_at_nothing_gives_no_reverb_stem_though_the_slider_is_up() {
    let mut project = keys_vox_and_kit();
    let vox = project.tracks()[1].id;
    project.apply(Command::SetTrackSend { track: vox, send: 60 }).unwrap();
    send_curve(&mut project, vox, &[(0, 0.0), (3_840, 0.0)]);

    assert_eq!(export_of(&project, SilentTracks::Include).reverb, None);
}

#[test]
fn the_mix_is_named_for_the_project_made_safe() {
    assert_eq!(mix_file_name("Song"), "Song Mix.wav");
    assert_eq!(mix_file_name("A/B: C"), "A-B- C Mix.wav");
    assert_eq!(mix_file_name("  "), "Untitled Mix.wav");
}

#[test]
fn a_project_with_no_tracks_has_no_mix() {
    assert_eq!(export_of(&Project::new(120.0, TimeSignature::new(4, 4)), SilentTracks::Include).mix, None);
}

#[test]
fn with_every_track_silent_and_left_out_there_is_no_mix_but_with_them_included_there_is() {
    let (mut project, tracks) = keys_vox_bass_kit();
    for track in tracks {
        set(&mut project, track, TrackSetting::Muted(true));
    }

    assert_eq!(export_of(&project, SilentTracks::LeaveOut).mix, None);
    assert!(export_of(&project, SilentTracks::Include).mix.is_some());
}

#[test]
fn with_silent_tracks_left_out_the_mix_is_the_exported_project_as_heard() {
    let (mut project, [keys, vox, bass, _]) = keys_vox_bass_kit();
    set(&mut project, vox, TrackSetting::Muted(true));
    set(&mut project, keys, TrackSetting::Soloed(true));
    set(&mut project, bass, TrackSetting::Soloed(true));

    let export = export_of(&project, SilentTracks::LeaveOut);

    assert_eq!(export.mix, Some(export.project.clone()));
    assert_eq!(track_names(&export.project), ["Keys", "Bass"]);
}

#[test]
fn with_silent_tracks_included_the_mix_hears_every_track_with_no_mute_or_solo_as_its_stem_does() {
    let (mut project, [keys, _, bass, _]) = keys_vox_bass_kit();
    set(&mut project, keys, TrackSetting::Muted(true));
    set(&mut project, bass, TrackSetting::Soloed(true));

    let mix = export_of(&project, SilentTracks::Include).mix.unwrap();

    assert_eq!(track_names(&mix), ["Keys", "Vox", "Bass", "Kit"]);
    assert!(mix.silent_tracks().is_empty());
    assert!(mix.tracks().iter().all(|track| !track.strip.muted && !track.strip.soloed));
    assert_eq!(mix.tracks().iter().map(|track| track.output).collect::<Vec<_>>(), project.tracks().iter().map(|track| track.output).collect::<Vec<_>>());
}

const SYNTHESIZER_V_ID: &str = "au:aumu:fake:test";

fn singing_through(project: &mut Project, track: TrackId, plugin: &str) {
    project.apply(Command::SetTrackInstrument { track, instrument: Some(PluginRef { id: plugin.to_string(), state: Vec::new() }) }).unwrap();
}

fn names_of_found_plugins(id: &str) -> String {
    if id == SYNTHESIZER_V_ID { "Synthesizer V Studio 2".to_string() } else { id.to_string() }
}

#[test]
fn a_track_exported_alone_is_named_after_the_track_and_follows_the_singer_its_plugin_is() {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let vocal = project.add_track("Vocal: Guide");
    let keys = project.add_track_playing("Keys", Sound::Synth);
    singing_through(&mut project, vocal, SYNTHESIZER_V_ID);

    let sung = track_export(&project, vocal, names_of_found_plugins).unwrap();
    let played = track_export(&project, keys, names_of_found_plugins).unwrap();

    assert_eq!(sung.file_name, "Vocal- Guide.mid");
    assert_eq!(sung.bytes, track_midi_file(&project, vocal).unwrap());
    assert_eq!(sung.singer.map(|singer| singer.singer.as_str()), Some("Synthesizer V"));
    assert_eq!(sung.panel_title(), "Export for Synthesizer V: “Vocal: Guide” as one MIDI file, with its notes, words, tempo and time signature.");
    assert!(sung.exported_words("Take 2.mid").starts_with("Exported “Take 2.mid” for Synthesizer V. Next,"));
    assert_eq!(played.singer, None);
    assert_eq!(played.panel_title(), "Export Track as MIDI: “Keys” as one MIDI file, with its notes, words, tempo and time signature.");
}

#[test]
fn a_track_playing_another_plugin_is_no_singer() {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let keys = project.add_track("Keys");
    singing_through(&mut project, keys, "au:aumu:dls :appl");

    assert_eq!(track_export(&project, keys, |_| "DLSMusicDevice".to_string()).unwrap().singer, None);
}

#[test]
fn an_audio_track_or_one_gone_is_not_exported_and_says_why() {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let vox = project.add_track_of_kind("Vox", TrackKind::Audio);

    assert_eq!(track_export(&project, vox, names_of_found_plugins), Err("“Vox” is an audio track, which holds no notes to export.".to_string()));
    assert_eq!(track_export(&project, TrackId(999), names_of_found_plugins), Err("That track is no longer in the song.".to_string()));
}

#[test]
fn a_track_is_found_by_its_exact_name_or_the_tracks_are_listed() {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let vocal = project.add_track("Vocal Guide");
    project.add_track("Keys");

    assert_eq!(track_named(&project, "Vocal Guide"), Ok(vocal));
    assert_eq!(track_named(&project, "vocal"), Err(r#"There is no track named "vocal". The tracks are: "Vocal Guide", "Keys"."#.to_string()));
}
