use saw_core::{
    Automated, Clip, ClipContent, Command, CurveEdit, NothingToBounce, Note, Output, Pan, PickedAudio, PluginRef, Project, REST_VOLUME, Session, Sound, StripKey, TimeSignature, TrackColour,
    TrackId, TrackKind, TrackSetting,
};

const BAR: u64 = 3_840;
const RATE: u32 = 48_000;
const TWO_SECONDS: u64 = 2 * RATE as u64;
const A4: u8 = 69;
const MODERATE: u8 = 64;
const HALF_WAY: f32 = 0.5;
const A_LITTLE_RIGHT: i8 = 30;

struct Song {
    project: Project,
    bass: TrackId,
    vocal: TrackId,
    keys: TrackId,
}

fn effect(id: &str) -> PluginRef {
    PluginRef { id: id.to_string(), state: Vec::new() }
}

fn bounced_file() -> PickedAudio {
    PickedAudio { file: "audio/Vocal (audio).wav".to_string(), frames: TWO_SECONDS, rate: RATE }
}

fn a_song_with_a_mixed_vocal() -> Song {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: 4 }).unwrap();
    let mut on_a_track = |name: &str| {
        let clip = project.add_clip(Clip::midi(4 * BAR, vec![Note::new(A4, BAR, BAR, MODERATE)]));
        let track = project.add_track_playing(name, Sound::Synth);
        project.place_clip(track, clip, 0);
        track
    };
    let (bass, vocal, keys) = (on_a_track("Bass"), on_a_track("Vocal"), on_a_track("Keys"));
    project.apply(Command::AddBus { name: "Verb".to_string() }).unwrap();
    let verb = project.buses()[0].id;
    project.apply(Command::AddBus { name: "Vocals".to_string() }).unwrap();
    let vocals = project.buses()[1].id;
    for command in [
        Command::SetTrackSetting { track: vocal, setting: TrackSetting::Volume(HALF_WAY) },
        Command::SetTrackPan { track: vocal, pan: A_LITTLE_RIGHT },
        Command::SetTrackColour { track: vocal, colour: TrackColour::FIRST.after().after() },
        Command::AddEffect { strip: StripKey::Track(vocal), effect: effect("saw:filter") },
        Command::AddSend { strip: StripKey::Track(vocal), place: 0, bus: verb, amount: 40 },
        Command::RouteTrack { track: vocal, output: Output::Bus(vocals) },
        Command::EditCurve { of: Automated::Volume(vocal), edit: CurveEdit::Add { tick: BAR, value: 0.25 } },
        Command::EditCurve { of: Automated::Pan(vocal), edit: CurveEdit::Add { tick: 2 * BAR, value: -20.0 } },
        Command::EditCurve { of: Automated::Send { from: StripKey::Track(vocal), to: verb }, edit: CurveEdit::Add { tick: BAR, value: 10.0 } },
    ] {
        project.apply(command).unwrap();
    }
    Song { project, bass, vocal, keys }
}

fn bounced(song: &Song) -> Session {
    let mut session = Session::new(song.project.clone());
    let commands = song.project.bounce_placed(song.vocal, &bounced_file()).unwrap();
    session.edit(commands).unwrap();
    session
}

fn names(project: &Project) -> Vec<&str> {
    project.tracks().iter().map(|track| track.name.as_str()).collect()
}

#[test]
fn the_bounce_is_an_audio_track_straight_under_the_original_named_for_it_with_one_clip_from_bar_1() {
    let song = a_song_with_a_mixed_vocal();

    let session = bounced(&song);

    let project = session.project();
    assert_eq!(names(project), ["Bass", "Vocal", "Vocal (audio)", "Keys"]);
    let new = &project.tracks()[2];
    assert_eq!(new.kind, TrackKind::Audio);
    assert_eq!(new.placements.len(), 1);
    assert_eq!(new.placements[0].start_tick, 0);
    let clip = project.clip(new.placements[0].clip).unwrap();
    assert_eq!(clip.name(), "Vocal (audio)");
    let ClipContent::Audio(source) = &clip.content else { panic!("an audio clip") };
    assert_eq!((source.file.as_str(), source.start_frame, source.frames, source.rate), ("audio/Vocal (audio).wav", 0, TWO_SECONDS, RATE));
    assert_eq!(clip.length_ticks, BAR, "two seconds at 120 bpm in 4/4 is one bar");
}

#[test]
fn the_bounce_has_the_originals_volume_pan_sends_bus_colour_and_their_curves_and_no_effects() {
    let song = a_song_with_a_mixed_vocal();

    let session = bounced(&song);

    let (original, new) = (&song.project.tracks()[1], &session.project().tracks()[2]);
    assert_eq!(new.strip.volume, original.strip.volume);
    assert_eq!(new.strip.pan, original.strip.pan);
    assert_eq!(new.strip.sends, original.strip.sends);
    assert!(!new.strip.sends[0].curve.is_empty(), "the send's curve came with it");
    assert_eq!(new.output, original.output);
    assert_eq!(new.colour, original.colour);
    assert_eq!(new.automation, original.automation);
    assert!(!new.automation.volume.is_empty() && !new.automation.pan.is_empty());
    assert!(new.strip.effects.is_empty() && new.strip.effects_on.is_empty() && new.strip.effect_slots.is_empty());
    assert_eq!(new.instrument, None);
}

#[test]
fn the_original_is_muted_and_otherwise_untouched_and_one_undo_takes_it_all_back() {
    let song = a_song_with_a_mixed_vocal();
    let mut session = bounced(&song);

    let original = &session.project().tracks()[1];
    let was = &song.project.tracks()[1];
    assert_eq!(*original, saw_core::Track { strip: saw_core::Strip { muted: true, ..was.strip.clone() }, ..was.clone() });
    assert_eq!(session.done_step_ids().len(), 1);

    session.undo().unwrap();

    assert_eq!(session.project().tracks(), song.project.tracks());
    assert!(session.done_step_ids().is_empty());
    assert_eq!(saw_core::storage::audio_files_named(session.project()), Vec::<&str>::new(), "the bounced clip went with its track");
}

#[test]
fn a_soloed_original_hands_its_solo_to_the_bounce_and_a_muted_one_its_mute() {
    let mut song = a_song_with_a_mixed_vocal();
    song.project.apply(Command::SetTrackSetting { track: song.vocal, setting: TrackSetting::Soloed(true) }).unwrap();

    let session = bounced(&song);

    let (original, new) = (&session.project().tracks()[1], &session.project().tracks()[2]);
    assert!(original.strip.muted && !original.strip.soloed);
    assert!(new.strip.soloed && !new.strip.muted);
    let silent = session.project().silent_tracks();
    assert!(silent.contains(&song.vocal) && silent.contains(&song.bass) && silent.contains(&song.keys) && !silent.contains(&new.id));

    let mut muted = a_song_with_a_mixed_vocal();
    muted.project.apply(Command::SetTrackSetting { track: muted.vocal, setting: TrackSetting::Muted(true) }).unwrap();
    let session = bounced(&muted);
    assert!(session.project().tracks()[2].strip.muted, "a muted original stays unheard after its bounce");
}

#[test]
fn a_name_taken_already_is_numbered() {
    let mut song = a_song_with_a_mixed_vocal();
    song.project.add_track_of_kind("Vocal (audio)", TrackKind::Audio);

    assert_eq!(song.project.bounce_name(song.vocal).as_deref(), Some("Vocal (audio) 2"));
    let session = bounced(&song);
    assert_eq!(session.project().tracks()[2].name, "Vocal (audio) 2");
}

#[test]
fn what_is_rendered_is_the_track_alone_before_its_fader_with_its_effects() {
    let song = a_song_with_a_mixed_vocal();

    let rendered = song.project.track_bounced(song.vocal);

    assert_eq!(names(&rendered), ["Vocal"]);
    assert!(rendered.buses().is_empty());
    let track = &rendered.tracks()[0];
    assert_eq!((track.strip.volume, track.strip.pan, track.output), (REST_VOLUME, Pan::CENTRE, Output::Master));
    assert!(track.strip.sends.is_empty());
    assert!(track.automation.volume.is_empty() && track.automation.pan.is_empty());
    assert_eq!(track.strip.effects, song.project.tracks()[1].strip.effects);
    assert_eq!(track.placements, song.project.tracks()[1].placements);
}

#[test]
fn the_source_changes_with_what_is_in_the_audio_and_not_with_the_mix() {
    let song = a_song_with_a_mixed_vocal();
    let source = song.project.bounce_source(song.vocal).unwrap();
    let after = |command: Command| {
        let mut project = song.project.clone();
        project.apply(command).unwrap();
        project.bounce_source(song.vocal).unwrap()
    };

    for mix_only in [
        Command::SetTrackSetting { track: song.vocal, setting: TrackSetting::Volume(0.9) },
        Command::SetTrackSetting { track: song.vocal, setting: TrackSetting::Muted(true) },
        Command::SetTrackPan { track: song.vocal, pan: -50 },
        Command::RenameTrack { track: song.vocal, name: "Lead".to_string() },
        Command::RouteTrack { track: song.vocal, output: Output::Master },
        Command::EditCurve { of: Automated::Volume(song.vocal), edit: CurveEdit::Clear },
        Command::SetTrackSetting { track: song.bass, setting: TrackSetting::Volume(0.1) },
    ] {
        assert_eq!(after(mix_only.clone()), source, "{mix_only:?}");
    }
    for heard in [
        Command::SetTempo { bpm: 90.0 },
        Command::AddEffect { strip: StripKey::Track(song.vocal), effect: effect("saw:reverb") },
        Command::SetTrackSound { track: song.vocal, sound: Sound::Bass },
        Command::SetLength { bars: 8 },
    ] {
        assert_ne!(after(heard.clone()), source, "{heard:?}");
    }
}

#[test]
fn a_track_with_no_notes_or_clips_has_nothing_to_bounce_and_a_track_gone_is_unknown() {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let empty = project.add_track_playing("Keys", Sound::Synth);
    let no_clips = project.add_track_of_kind("Audio", TrackKind::Audio);
    let room = project.add_clip(Clip::midi(BAR, Vec::new()));
    project.place_clip(empty, room, 0);

    assert_eq!(project.bounce_source(empty), Err(NothingToBounce::Empty));
    assert_eq!(project.bounce_source(no_clips), Err(NothingToBounce::Empty));
    assert_eq!(project.bounce_source(TrackId(999)), Err(NothingToBounce::UnknownTrack));
}

#[test]
fn a_bounced_instrument_and_a_bounce_of_its_bounce_keep_panning_as_an_instrument_after_saving_and_opening() {
    let song = a_song_with_a_mixed_vocal();
    let mut session = bounced(&song);
    let vox = session.project().tracks()[2].id;
    let again = session.project().bounce_placed(vox, &PickedAudio { file: "audio/Vocal (audio) (audio).wav".to_string(), ..bounced_file() }).unwrap();
    session.edit(again).unwrap();

    let opened = Project::from_file_text(&session.project().to_file_text()).unwrap();

    let pans_as_an_instrument: Vec<bool> = opened.tracks().iter().map(|track| track.pans_as_an_instrument).collect();
    assert_eq!(pans_as_an_instrument, [false, false, true, true, false]);
    assert!(!song.project.to_file_text().contains("pans_as_an_instrument"), "a song with no bounce is written as before");
}

const SONG_END_FRAME: u64 = 8 * RATE as u64;
const A_SECOND_OF_RING_OUT: u64 = RATE as u64;

fn rung_out_file() -> PickedAudio {
    PickedAudio { file: "audio/Vocal (audio).wav".to_string(), frames: SONG_END_FRAME + A_SECOND_OF_RING_OUT, rate: RATE }
}

fn bounced_with_its_ring_out(song: &Song) -> (Project, TrackId, saw_core::ClipId) {
    let mut project = song.project.clone();
    for command in song.project.bounce_placed(song.vocal, &rung_out_file()).unwrap() {
        project.apply(command).unwrap();
    }
    let bounce = project.tracks()[2].id;
    let clip = project.tracks()[2].placements[0].clip;
    (project, bounce, clip)
}

fn heard_on(project: &Project, track: TrackId) -> Vec<std::ops::Range<u64>> {
    let track = project.tracks().iter().find(|t| t.id == track).unwrap();
    project.clips_on(track).into_iter().map(|on| on.heard.start..on.rings_out_until).collect()
}

fn the_one_heard(project: &Project, track: TrackId) -> std::ops::Range<u64> {
    let heard = heard_on(project, track);
    assert_eq!(heard.len(), 1, "{heard:?}");
    heard[0].clone()
}

fn edited(mut project: Project, commands: impl IntoIterator<Item = Command>) -> Project {
    for command in commands {
        project.apply(command).unwrap();
    }
    project
}

#[test]
fn a_bounces_file_is_marked_as_ringing_out_from_where_the_song_ended_and_an_imported_file_is_not() {
    let song = a_song_with_a_mixed_vocal();
    let (project, _, clip) = bounced_with_its_ring_out(&song);

    let source = project.clip(clip).unwrap().audio_source().unwrap();

    assert_eq!(source.rings_out_from, Some(SONG_END_FRAME));
    assert_eq!(saw_core::AudioSource::from(rung_out_file()).rings_out_from, None);
}

#[test]
fn a_bounce_still_sounding_at_the_songs_end_is_heard_to_its_own_end_where_imported_audio_is_cut() {
    let song = a_song_with_a_mixed_vocal();
    let (project, bounce, _) = bounced_with_its_ring_out(&song);
    let imported = edited(project.clone(), [project.audio_placed(None, 1, &rung_out_file()).unwrap()]);
    let import = imported.tracks().last().unwrap().id;

    assert_eq!(the_one_heard(&project, bounce), 0..5 * BAR, "the clip holds five bars and all five are heard");
    assert_eq!(the_one_heard(&imported, import), 0..4 * BAR, "the same file imported stops at the song's end");
}

#[test]
fn a_bounce_rings_on_past_the_end_only_when_the_song_ends_in_its_ring_out() {
    let song = a_song_with_a_mixed_vocal();
    let (project, bounce, clip) = bounced_with_its_ring_out(&song);

    let moved_later = edited(project.clone(), [Command::MoveClip { clip, start_tick: BAR, to_track: None }]);
    let trimmed_and_moved_earlier = edited(project.clone(), [Command::ResizeClip { clip, start_tick: BAR / 2, end_tick: 5 * BAR }, Command::MoveClip { clip, start_tick: 0, to_track: None }]);
    let longer = edited(project.clone(), [Command::SetLength { bars: 6 }]);
    let shorter = edited(project.clone(), [Command::SetLength { bars: 3 }]);

    assert_eq!(the_one_heard(&moved_later, bounce), BAR..4 * BAR, "music would be cut, not ring-out: cut as any audio");
    assert_eq!(the_one_heard(&trimmed_and_moved_earlier, bounce), 0..4 * BAR + BAR / 2, "into its ring-out by the end: heard to its own end");
    assert_eq!(the_one_heard(&longer, bounce), 0..5 * BAR, "all inside the song");
    assert_eq!(the_one_heard(&shorter, bounce), 0..3 * BAR, "the end falls in the music: cut there");
}

#[test]
fn a_split_or_copied_bounce_and_one_saved_and_opened_keep_ringing_on() {
    let song = a_song_with_a_mixed_vocal();
    let (project, bounce, clip) = bounced_with_its_ring_out(&song);

    let split = edited(project.clone(), [Command::SplitClip { clip, bar: 3 }]);
    let mut copied = project.clone();
    let other = copied.add_track_of_kind("Copy", TrackKind::Audio);
    let copied = edited(copied, [Command::DuplicateClip { clip, start_tick: 0, to_track: Some(other) }]);
    let opened = Project::from_file_text(&project.to_file_text()).unwrap();

    assert_eq!(heard_on(&split, bounce), [0..2 * BAR, 2 * BAR..5 * BAR]);
    assert_eq!(the_one_heard(&copied, other), 0..5 * BAR);
    assert_eq!(the_one_heard(&opened, bounce), 0..5 * BAR);
    assert_eq!(opened.clip(clip).unwrap().audio_source(), project.clip(clip).unwrap().audio_source());
}

#[test]
fn a_bounce_of_a_bounce_rings_out_from_where_the_song_ended_in_its_own_file() {
    let song = a_song_with_a_mixed_vocal();
    let (project, bounce, _) = bounced_with_its_ring_out(&song);
    let again = PickedAudio { file: "audio/Vocal (audio) (audio).wav".to_string(), ..rung_out_file() };

    let twice = edited(project.clone(), project.bounce_placed(bounce, &again).unwrap());

    let its_clip = twice.tracks()[3].placements[0].clip;
    assert_eq!(twice.clip(its_clip).unwrap().audio_source().unwrap().rings_out_from, Some(SONG_END_FRAME));
    assert_eq!(the_one_heard(&twice, twice.tracks()[3].id), 0..5 * BAR);
}

#[test]
fn a_song_saved_before_bounces_rang_out_opens_with_its_audio_cut_at_the_end_as_before() {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: 4 }).unwrap();
    let imported = edited(project.clone(), [project.audio_placed(None, 1, &rung_out_file()).unwrap()]);
    let text = imported.to_file_text();

    let opened = Project::from_file_text(&text).unwrap();

    assert!(!text.contains("rings_out_from"), "written as before");
    assert_eq!(the_one_heard(&opened, opened.tracks()[0].id), 0..4 * BAR);
}

#[test]
fn a_saved_ring_out_past_the_last_frame_there_can_be_is_refused_as_damaged() {
    let song = a_song_with_a_mixed_vocal();
    let (project, _, _) = bounced_with_its_ring_out(&song);
    let text = project.to_file_text().replace(&format!("\"rings_out_from\": {SONG_END_FRAME}"), &format!("\"rings_out_from\": {}", u64::MAX));

    let refused = Project::from_file_text(&text).unwrap_err();

    assert!(refused.to_string().contains("rings out from past the last frame there can be"), "{refused}");
}

#[test]
fn what_claude_and_the_page_are_told_a_bounce_plays_stops_at_the_songs_end_and_only_its_sound_rings_on() {
    let song = a_song_with_a_mixed_vocal();
    let (project, bounce, _) = bounced_with_its_ring_out(&song);
    let track = project.tracks().iter().find(|t| t.id == bounce).unwrap();

    let on = project.clips_on(track).remove(0);

    assert_eq!((on.heard, on.rings_out_until), (0..4 * BAR, 5 * BAR));
    assert!(project.overview().contains("audio clip \"Vocal (audio)\" plays bars 1 to 4"), "{}", project.overview());
}
