use std::io::Cursor;

use saw_core::{Automated, Cycling, Clip, Command, CurveEdit, Note, Output, PickedAudio, Project, Sound, StripKey, TimeSignature, TrackId, TrackSetting};
use saw_engine::{
    AudioId, Effect, HeardLater, PlayingThrough, RENDER_SAMPLE_RATE, SampleBuffer, ScaledAndRaised, Stereo, audio_regions, float_wav_file, render_bounce_playing_through_into,
    render_stem_playing_through_into, render_to_the_end_through, wav_frames, create_engine, Sequence, Reverb, ReverbSetting,
};

const BEAT: u64 = 960;
const BAR: u64 = 4 * BEAT;
const LOUD: u8 = 110;
const C4: u8 = 60;
const A2: u8 = 45;
const KICK: u8 = 36;
const LATENCY: usize = 480;
const HOT: f32 = 20.0;
const HALVED: ScaledAndRaised = ScaledAndRaised { scaled_by: 0.5, then_raised_by: 0.0 };
const ONE_24_BIT_STEP: f32 = 1.0 / 8_388_608.0;
const BOUNCED: &str = "audio/Vocal (audio).wav";
const SONG_END: usize = 4 * 2 * 48_000;
const EDGE_FADE: usize = 144;
const BLOCK: usize = 512;
const RINGING_ON_PAST_THE_FADE: usize = 48_000 / 10;

struct Song {
    project: Project,
    vocal: TrackId,
    verb: saw_core::BusId,
    vocals: saw_core::BusId,
}

fn track_of(project: &mut Project, name: &str, sound: Sound, notes: Vec<Note>) -> TrackId {
    let clip = project.add_clip(Clip::midi(4 * BAR, notes));
    let track = project.add_track_playing(name, sound);
    project.place_clip(track, clip, 0);
    track
}

fn phrase(pitch: u8) -> Vec<Note> {
    vec![Note::new(pitch, BEAT, BEAT, LOUD), Note::new(pitch + 4, 3 * BEAT, 2 * BEAT, LOUD), Note::new(pitch + 7, 2 * BAR, BAR + BEAT, LOUD), Note::new(pitch + 12, 4 * BAR - BEAT, BEAT, LOUD)]
}

fn a_song_with_a_mixed_vocal() -> Song {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: 4 }).unwrap();
    track_of(&mut project, "Bass", Sound::Bass, phrase(A2));
    let vocal = track_of(&mut project, "Vocal", Sound::Synth, phrase(C4));
    track_of(&mut project, "Kit", Sound::DrumKit, vec![Note::new(KICK, BEAT, BEAT / 4, LOUD), Note::new(KICK, 2 * BAR, BEAT / 4, LOUD)]);
    project.apply(Command::AddBus { name: "Verb".to_string() }).unwrap();
    project.apply(Command::AddBus { name: "Vocals".to_string() }).unwrap();
    let (verb, vocals) = (project.buses()[0].id, project.buses()[1].id);
    for command in [
        Command::SetMasterVolume { percent: 40 },
        Command::SetTrackSetting { track: vocal, setting: TrackSetting::Volume(0.3) },
        Command::SetTrackPan { track: vocal, pan: 35 },
        Command::AddSend { strip: StripKey::Track(vocal), place: 0, bus: verb, amount: 45 },
        Command::RouteTrack { track: vocal, output: Output::Bus(vocals) },
        Command::EditCurve { of: Automated::Volume(vocal), edit: CurveEdit::Add { tick: BAR, value: 0.3 } },
        Command::EditCurve { of: Automated::Volume(vocal), edit: CurveEdit::Add { tick: 3 * BAR, value: 0.1 } },
        Command::EditCurve { of: Automated::Pan(vocal), edit: CurveEdit::Add { tick: 2 * BAR, value: -60.0 } },
        Command::EditCurve { of: Automated::Send { from: StripKey::Track(vocal), to: verb }, edit: CurveEdit::Add { tick: 2 * BAR, value: 80.0 } },
    ] {
        project.apply(command).unwrap();
    }
    Song { project, vocal, verb, vocals }
}

fn the_vocals_chain() -> Vec<Box<dyn Effect>> {
    vec![Box::new(ScaledAndRaised { scaled_by: HOT, then_raised_by: 0.0 }), Box::new(HeardLater::by(LATENCY))]
}

fn the_songs_effects(song: &Song) -> PlayingThrough {
    PlayingThrough {
        effects: vec![(song.vocal, the_vocals_chain())],
        bus_effects: vec![(saw_engine::BusId(song.verb.0), vec![Box::new(HALVED)]), (saw_engine::BusId(song.vocals.0), vec![Box::new(HALVED)])],
        ..PlayingThrough::default()
    }
}

fn the_bounce_of(song: &Song) -> Vec<Stereo> {
    let mut frames = Vec::new();
    let through = PlayingThrough { effects: vec![(song.vocal, the_vocals_chain())], ..PlayingThrough::default() };
    let Ok(_) = render_bounce_playing_through_into(&song.project, song.vocal, &[], through, |block| {
        frames.extend_from_slice(block);
        Ok::<(), std::convert::Infallible>(())
    });
    frames
}

fn read_back_as_written(frames: &[Stereo]) -> Vec<Stereo> {
    wav_frames(Cursor::new(float_wav_file(frames, RENDER_SAMPLE_RATE))).unwrap().frames
}

fn bounced_into(song: &Song, bounce: &[Stereo]) -> (Project, Vec<saw_engine::AudioRegion>) {
    bounced_into_named(song, bounce, BOUNCED)
}

fn bounced_into_named(song: &Song, bounce: &[Stereo], named: &str) -> (Project, Vec<saw_engine::AudioRegion>) {
    let mut after = song.project.clone();
    let file = PickedAudio { file: named.to_string(), frames: bounce.len() as u64, rate: RENDER_SAMPLE_RATE };
    for command in song.project.bounce_placed(song.vocal, &file).unwrap() {
        after.apply(command).unwrap();
    }
    let buffer = SampleBuffer::new(read_back_as_written(bounce));
    let regions = audio_regions(&after, RENDER_SAMPLE_RATE, |id| (*id == AudioId::new(named)).then(|| buffer.clone()));
    (after, regions)
}

fn loudest(frames: &[Stereo]) -> f32 {
    frames.iter().map(|frame| frame.left.abs().max(frame.right.abs())).fold(0.0, f32::max)
}

fn furthest_apart(one: &[Stereo], other: &[Stereo]) -> f32 {
    let longest = one.len().max(other.len());
    let at = |frames: &[Stereo], place: usize| frames.get(place).copied().unwrap_or(Stereo::SILENCE);
    (0..longest).map(|place| (at(one, place).left - at(other, place).left).abs().max((at(one, place).right - at(other, place).right).abs())).fold(0.0, f32::max)
}

fn stem_of(project: &Project, track: TrackId, regions: &[saw_engine::AudioRegion], through: PlayingThrough) -> Vec<Stereo> {
    let mut frames = Vec::new();
    let Ok(_) = render_stem_playing_through_into(project, track, regions, through, |block| {
        frames.extend_from_slice(block);
        Ok::<(), std::convert::Infallible>(())
    });
    frames
}

fn the_track_named(project: &Project, name: &str) -> TrackId {
    project.tracks().iter().find(|track| track.name == name).map(|track| track.id).unwrap()
}

const KICK_SONG_END: usize = 2 * 2 * 48_000;

fn a_reverb() -> Box<dyn Effect> {
    Box::new(Reverb::at(RENDER_SAMPLE_RATE, ReverbSetting { size: 0.7, mix: 0.6 }))
}

fn a_kick_through_a_reverb_ringing_past_the_end(cycling: Cycling) -> (Project, TrackId) {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: 2 }).unwrap();
    if cycling == Cycling::Off {
        project.apply(Command::SetCycling { cycling }).unwrap();
    }
    let kit = track_of(&mut project, "Kit", Sound::DrumKit, vec![Note::new(KICK, BAR + 2 * BEAT, BEAT / 4, LOUD)]);
    (project, kit)
}

fn bounced_through(project: &Project, track: TrackId, effect: fn() -> Box<dyn Effect>) -> Vec<Stereo> {
    let mut frames = Vec::new();
    let through = PlayingThrough { effects: vec![(track, vec![effect()])], ..PlayingThrough::default() };
    let Ok(_) = render_bounce_playing_through_into(project, track, &[], through, |block| {
        frames.extend_from_slice(block);
        Ok::<(), std::convert::Infallible>(())
    });
    frames
}

fn placed_as_the_bounce_of(project: &Project, track: TrackId, bounce: &[Stereo], named: &str) -> (Project, Vec<saw_engine::AudioRegion>) {
    let song = Song { project: project.clone(), vocal: track, verb: saw_core::BusId(0), vocals: saw_core::BusId(0) };
    bounced_into_named(&song, bounce, named)
}

fn played_to_its_end(project: &Project, regions: &[saw_engine::AudioRegion], through: PlayingThrough, frames: usize) -> Vec<Stereo> {
    let (mut handle, mut processor) = create_engine(RENDER_SAMPLE_RATE);
    through.handed_to(&mut handle, &mut processor);
    handle.load(Sequence::from_project_with_audio(project, RENDER_SAMPLE_RATE, regions));
    handle.play();
    let mut call = vec![0.0; BLOCK * 2];
    let mut heard = Vec::new();
    while heard.len() < frames {
        processor.process(&mut call, 2);
        heard.extend(call.chunks(2).map(|frame| Stereo { left: frame[0], right: frame[1] }));
    }
    heard.truncate(frames);
    heard
}

#[test]
fn the_song_renders_the_same_with_the_original_muted_and_its_bounce_playing_from_the_first_frame_to_the_end_of_its_ring_out() {
    let song = a_song_with_a_mixed_vocal();
    let before = render_to_the_end_through(&song.project, &[], the_songs_effects(&song)).frames;
    let bounce = the_bounce_of(&song);

    let (after_project, regions) = bounced_into(&song, &bounce);
    let after = render_to_the_end_through(&after_project, &regions, the_songs_effects(&song)).frames;

    assert!(loudest(&before) > 0.05, "the song is heard");
    assert!(loudest(&before[SONG_END..]) > 0.01, "and rings out past its end");
    let apart = furthest_apart(&before, &after);
    assert!(apart <= ONE_24_BIT_STEP, "within one step of a 24-bit file: {apart}");
}

#[test]
fn a_bounce_rings_on_past_the_songs_end_as_its_track_did_and_the_song_ends_its_ring_out_when_it_did() {
    let song = a_song_with_a_mixed_vocal();
    let before = render_to_the_end_through(&song.project, &[], the_songs_effects(&song)).frames;
    let bounce = the_bounce_of(&song);

    let (after_project, regions) = bounced_into(&song, &bounce);
    let after = render_to_the_end_through(&after_project, &regions, the_songs_effects(&song)).frames;

    assert!(loudest(&bounce[SONG_END..]) > 0.01, "the file holds the ring-out");
    assert!(furthest_apart(&before[SONG_END - EDGE_FADE..], &after[SONG_END - EDGE_FADE..]) <= ONE_24_BIT_STEP, "the song's last 3 ms and its ring-out are as they were");
    assert_eq!(after.len(), before.len(), "the song with the bounce rings out for as long");
}

#[test]
fn the_bounced_tracks_stem_is_the_originals_stem_to_the_end_of_its_ring_out() {
    let song = a_song_with_a_mixed_vocal();
    let before = stem_of(&song.project, song.vocal, &[], PlayingThrough { effects: vec![(song.vocal, the_vocals_chain())], ..PlayingThrough::default() });
    let bounce = the_bounce_of(&song);

    let (after_project, regions) = bounced_into(&song, &bounce);
    let after = stem_of(&after_project, the_track_named(&after_project, "Vocal (audio)"), &regions, PlayingThrough::default());

    assert!(loudest(&before[SONG_END..]) > 0.01, "the stem rings out past the song's end");
    let apart = furthest_apart(&before, &after);
    assert!(apart <= ONE_24_BIT_STEP, "within one step of a 24-bit file: {apart}");
}

#[test]
fn played_up_to_its_end_the_bounced_song_is_heard_as_before() {
    let song = a_song_with_a_mixed_vocal();
    let bounce = the_bounce_of(&song);
    let (after_project, regions) = bounced_into(&song, &bounce);

    let before = played_to_its_end(&song.project, &[], the_songs_effects(&song), SONG_END);
    let after = played_to_its_end(&after_project, &regions, the_songs_effects(&song), SONG_END);

    assert!(loudest(&before) > 0.05, "the song is heard");
    let apart = furthest_apart(&before, &after);
    assert!(apart <= ONE_24_BIT_STEP, "within one step of a 24-bit file: {apart}");
}

#[test]
fn played_on_round_the_whole_song_a_bounces_ring_out_carries_on_into_the_next_time_round_as_its_tracks_did() {
    let (project, kit) = a_kick_through_a_reverb_ringing_past_the_end(Cycling::On);
    let bounce = bounced_through(&project, kit, a_reverb);
    let (after, regions) = placed_as_the_bounce_of(&project, kit, &bounce, "audio/Kit (audio).wav");
    let twice_round = 2 * KICK_SONG_END + KICK_SONG_END / 2;

    let before = played_to_its_end(&project, &[], PlayingThrough { effects: vec![(kit, vec![a_reverb()])], ..PlayingThrough::default() }, twice_round);
    let with_the_bounce = played_to_its_end(&after, &regions, PlayingThrough { effects: vec![(kit, vec![a_reverb()])], ..PlayingThrough::default() }, twice_round);

    assert!(loudest(&before[KICK_SONG_END..KICK_SONG_END + EDGE_FADE]) > 0.001, "the reverb rings into the next time round");
    let apart = furthest_apart(&before, &with_the_bounce);
    assert!(apart <= 2.0 * ONE_24_BIT_STEP, "within two steps of a 24-bit file, the tail and the next time round summed in another order: {apart}");
}

#[test]
fn played_to_its_end_a_bounce_rings_on_after_playback_stops_as_it_does_in_the_export() {
    let (project, kit) = a_kick_through_a_reverb_ringing_past_the_end(Cycling::Off);
    let bounce = bounced_through(&project, kit, a_reverb);
    let (after, regions) = placed_as_the_bounce_of(&project, kit, &bounce, "audio/Kit (audio).wav");
    let exported = render_to_the_end_through(&after, &regions, PlayingThrough { effects: vec![(kit, vec![a_reverb()])], ..PlayingThrough::default() }).frames;

    let played = played_to_its_end(&after, &regions, PlayingThrough { effects: vec![(kit, vec![a_reverb()])], ..PlayingThrough::default() }, exported.len());

    assert!(loudest(&played[KICK_SONG_END + EDGE_FADE..]) > 0.001, "the ring-out is heard after playback stops at the end");
    let apart = furthest_apart(&played, &exported);
    assert!(apart <= ONE_24_BIT_STEP, "within one step of a 24-bit file: {apart}");
}

fn heard_for(processor: &mut saw_engine::AudioProcessor, frames: usize) -> Vec<Stereo> {
    let mut call = vec![0.0; BLOCK * 2];
    let mut heard = Vec::new();
    while heard.len() < frames {
        processor.process(&mut call, 2);
        heard.extend(call.chunks(2).map(|frame| Stereo { left: frame[0], right: frame[1] }));
    }
    heard
}

fn ringing_out_after_playback_stopped() -> (saw_engine::EngineHandle, saw_engine::AudioProcessor) {
    let (project, kit) = a_kick_through_a_reverb_ringing_past_the_end(Cycling::Off);
    let bounce = bounced_through(&project, kit, a_reverb);
    let (after, regions) = placed_as_the_bounce_of(&project, kit, &bounce, "audio/Kit (audio).wav");
    let (mut handle, mut processor) = create_engine(RENDER_SAMPLE_RATE);
    handle.load(Sequence::from_project_with_audio(&after, RENDER_SAMPLE_RATE, &regions));
    handle.play();
    let heard = heard_for(&mut processor, KICK_SONG_END + BLOCK);
    assert!(loudest(&heard[heard.len() - BLOCK..]) > 0.001, "ringing out");
    (handle, processor)
}

#[test]
fn a_seek_once_playback_has_stopped_lets_the_bounces_ring_out_go() {
    let (mut handle, mut processor) = ringing_out_after_playback_stopped();

    handle.seek(0);
    let after_the_seek = heard_for(&mut processor, 4 * BLOCK);

    assert_eq!(loudest(&after_the_seek[EDGE_FADE + 1..]), 0.0, "gone 3 ms after the seek");
}

#[test]
fn playing_again_once_playback_has_stopped_lets_the_bounces_ring_out_go() {
    let (mut handle, mut processor) = ringing_out_after_playback_stopped();

    handle.play();
    let played_again = heard_for(&mut processor, 4 * BLOCK);

    assert_eq!(loudest(&played_again[EDGE_FADE + 1..]), 0.0, "gone 3 ms after play, before the kick comes round");
}

#[test]
fn an_edit_loaded_while_the_song_rings_out_after_playback_stopped_leaves_the_ring_out_as_it_was() {
    let (project, kit) = a_kick_through_a_reverb_ringing_past_the_end(Cycling::Off);
    let bounce = bounced_through(&project, kit, a_reverb);
    let (after, regions) = placed_as_the_bounce_of(&project, kit, &bounce, "audio/Kit (audio).wav");
    let heard_loading_again = |again: bool| {
        let (mut handle, mut processor) = create_engine(RENDER_SAMPLE_RATE);
        handle.load(Sequence::from_project_with_audio(&after, RENDER_SAMPLE_RATE, &regions));
        handle.play();
        let mut heard = heard_for(&mut processor, KICK_SONG_END + BLOCK);
        if again {
            handle.load(Sequence::from_project_with_audio(&after, RENDER_SAMPLE_RATE, &regions));
        }
        heard.extend(heard_for(&mut processor, 8 * BLOCK));
        heard
    };

    let loaded_again = heard_loading_again(true);

    assert!(loudest(&loaded_again[KICK_SONG_END + BLOCK..]) > 0.001, "ringing out");
    assert_eq!(furthest_apart(&loaded_again, &heard_loading_again(false)), 0.0);
}

#[test]
fn a_bounce_faded_out_falls_to_nothing_at_the_songs_end_and_its_ring_out_with_it() {
    let (project, kit) = a_kick_through_a_reverb_ringing_past_the_end(Cycling::Off);
    let bounce = bounced_through(&project, kit, a_reverb);
    let (mut after, regions) = placed_as_the_bounce_of(&project, kit, &bounce, "audio/Kit (audio).wav");
    let clip = after.tracks().iter().find(|track| track.name == "Kit (audio)").unwrap().placements[0].clip;
    after.apply(Command::FadeClip { clip, fades: saw_core::Fades { in_frames: 0, out_frames: 12_000 } }).unwrap();
    let buffer = regions[0].buffer.clone();
    let regions = audio_regions(&after, RENDER_SAMPLE_RATE, |_| Some(buffer.clone()));

    let exported = render_to_the_end_through(&after, &regions, PlayingThrough::default()).frames;

    assert!(loudest(&exported[KICK_SONG_END - 12_000..KICK_SONG_END - 6_000]) > 0.001, "heard as it fades");
    assert!(loudest(&exported[KICK_SONG_END..]) <= ONE_24_BIT_STEP, "nothing past the end");
}

#[test]
fn the_same_file_imported_running_past_the_songs_end_still_stops_there() {
    let (project, kit) = a_kick_through_a_reverb_ringing_past_the_end(Cycling::Off);
    let bounce = bounced_through(&project, kit, a_reverb);
    let mut imported = project.clone();
    imported.apply(Command::SetTrackSetting { track: kit, setting: TrackSetting::Muted(true) }).unwrap();
    let picked = PickedAudio { file: "audio/Kit (audio).wav".to_string(), frames: bounce.len() as u64, rate: RENDER_SAMPLE_RATE };
    let placed = imported.audio_placed(None, 1, &picked).unwrap();
    imported.apply(placed).unwrap();
    let buffer = SampleBuffer::new(read_back_as_written(&bounce));
    let regions = audio_regions(&imported, RENDER_SAMPLE_RATE, |_| Some(buffer.clone()));

    let exported = render_to_the_end_through(&imported, &regions, PlayingThrough::default()).frames;
    let played = played_to_its_end(&imported, &regions, PlayingThrough::default(), KICK_SONG_END + RINGING_ON_PAST_THE_FADE);

    assert!(loudest(&bounce[KICK_SONG_END + EDGE_FADE..]) > 0.001, "the file runs on past the end");
    assert!(loudest(&exported[KICK_SONG_END..]) <= ONE_24_BIT_STEP, "the import stops at the end");
    assert!(loudest(&played[KICK_SONG_END..]) <= ONE_24_BIT_STEP, "and in playback");
}

#[test]
fn a_hot_track_is_bounced_past_full_scale_unclipped_and_a_float_file_keeps_it_exactly() {
    let song = a_song_with_a_mixed_vocal();

    let bounce = the_bounce_of(&song);

    assert!(loudest(&bounce) > 1.5, "the effects drive the vocal past full scale: {}", loudest(&bounce));
    assert_eq!(read_back_as_written(&bounce), bounce);
}

#[test]
fn the_bounce_is_before_the_tracks_fader_pan_sends_and_bus() {
    let song = a_song_with_a_mixed_vocal();
    let mut dry = song.project.track_bounced(song.vocal);
    dry.apply(Command::SetMasterVolume { percent: 100 }).unwrap();

    let bounce = the_bounce_of(&song);
    let quiet: Vec<Stereo> = bounce.iter().map(|frame| Stereo { left: frame.left / HOT, right: frame.right / HOT }).collect();
    let quiet_alone = render_to_the_end_through(
        &dry,
        &[],
        PlayingThrough { effects: vec![(song.vocal, vec![Box::new(HeardLater::by(LATENCY)) as Box<dyn Effect>])], ..PlayingThrough::default() },
    )
    .frames;
    assert!(furthest_apart(&quiet, &quiet_alone) <= 1e-6, "the bounce is the track at rest, centred, with no curves: {}", furthest_apart(&quiet, &quiet_alone));
}

#[test]
fn a_latent_effects_delay_is_not_in_the_bounce_so_its_clip_sits_in_time() {
    let song = a_song_with_a_mixed_vocal();
    let first_note = (BEAT as usize) * 24_000 / 960;

    let bounce = the_bounce_of(&song);

    assert!(bounce[..first_note].iter().all(|frame| *frame == Stereo::SILENCE), "nothing before the first note");
    assert!(loudest(&bounce[first_note..first_note + LATENCY]) > 0.01, "the first note is heard from its own frame, not {LATENCY} frames later");
}

#[test]
fn the_bounce_runs_on_past_the_songs_end_until_the_track_has_rung_out() {
    let song = a_song_with_a_mixed_vocal();
    let bounce = the_bounce_of(&song);

    assert!(bounce.len() > SONG_END, "{} frames", bounce.len());
    assert!(loudest(&bounce[SONG_END..SONG_END + 256]) > 0.0, "the last note rings past the end");
}

#[test]
fn a_bounce_sounding_from_the_songs_first_frame_starts_as_its_track_did_with_no_fade_in() {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: 1 }).unwrap();
    let kit = track_of(&mut project, "Kit", Sound::DrumKit, vec![Note::new(KICK, 0, BEAT / 4, LOUD)]);
    let song = Song { project, vocal: kit, verb: saw_core::BusId(0), vocals: saw_core::BusId(0) };
    let before = render_to_the_end_through(&song.project, &[], PlayingThrough::default()).frames;
    let mut bounce = Vec::new();
    let Ok(_) = render_bounce_playing_through_into(&song.project, kit, &[], PlayingThrough::default(), |block| {
        bounce.extend_from_slice(block);
        Ok::<(), std::convert::Infallible>(())
    });

    let (after_project, regions) = bounced_into_named(&song, &bounce, "audio/Kit (audio).wav");
    let after = render_to_the_end_through(&after_project, &regions, PlayingThrough::default()).frames;

    assert!(loudest(&before[..EDGE_FADE]) > 0.01, "the kick sounds in its first 3 ms");
    let apart = furthest_apart(&before, &after);
    assert!(apart <= ONE_24_BIT_STEP, "from its first frame to the end of its ring-out: {apart}");
}

#[test]
fn a_bounce_with_a_latent_effect_put_on_its_track_rings_out_past_the_end_as_it_does_without_one() {
    let (project, kit) = a_kick_through_a_reverb_ringing_past_the_end(Cycling::Off);
    let bounce = bounced_through(&project, kit, a_reverb);
    let (after, regions) = placed_as_the_bounce_of(&project, kit, &bounce, "audio/Kit (audio).wav");
    let bounced = the_track_named(&after, "Kit (audio)");
    let latent = || PlayingThrough { effects: vec![(bounced, vec![Box::new(HeardLater::by(LATENCY)) as Box<dyn Effect>])], ..PlayingThrough::default() };
    let without = render_to_the_end_through(&after, &regions, PlayingThrough::default()).frames;

    let exported = render_to_the_end_through(&after, &regions, latent()).frames;
    let played = played_to_its_end(&after, &regions, latent(), exported.len());

    assert!(loudest(&exported[KICK_SONG_END + LATENCY + EDGE_FADE..]) > 0.001, "it rings out in the export");
    assert!(furthest_apart(&exported[..without.len()], &without) <= ONE_24_BIT_STEP, "as it does without the latent effect");
    assert!(furthest_apart(&played, &exported) <= ONE_24_BIT_STEP, "and in playback");
}

#[test]
fn played_to_its_end_with_looping_off_the_songs_own_sounds_ring_out_past_it_as_in_the_export() {
    let (project, kit) = a_kick_through_a_reverb_ringing_past_the_end(Cycling::Off);
    let through = || PlayingThrough { effects: vec![(kit, vec![a_reverb()])], ..PlayingThrough::default() };
    let exported = render_to_the_end_through(&project, &[], through()).frames;

    let played = played_to_its_end(&project, &[], through(), exported.len());

    let apart = furthest_apart(&played, &exported);
    assert!(apart <= ONE_24_BIT_STEP, "within one step of a 24-bit file: {apart}");
}

const WITHIN_THE_EDGE_FADE_OF_THE_END: usize = KICK_SONG_END - EDGE_FADE / 2;

fn heard_exactly(processor: &mut saw_engine::AudioProcessor, frames: usize) -> Vec<Stereo> {
    let mut call = vec![0.0; frames * 2];
    processor.process(&mut call, 2);
    call.chunks(2).map(|frame| Stereo { left: frame[0], right: frame[1] }).collect()
}

fn played_through_a_latent_effect_changed_as_the_end_nears(
    project: &Project,
    regions: &[saw_engine::AudioRegion],
    bounced: TrackId,
    frames: usize,
    changed: impl FnOnce(&mut saw_engine::EngineHandle),
) -> Vec<Stereo> {
    let (mut handle, mut processor) = create_engine(RENDER_SAMPLE_RATE);
    let latent = PlayingThrough { effects: vec![(bounced, vec![Box::new(HeardLater::by(LATENCY)) as Box<dyn Effect>])], ..PlayingThrough::default() };
    latent.handed_to(&mut handle, &mut processor);
    handle.load(Sequence::from_project_with_audio(project, RENDER_SAMPLE_RATE, regions));
    handle.play();
    let mut heard = heard_for(&mut processor, WITHIN_THE_EDGE_FADE_OF_THE_END - BLOCK);
    heard.extend(heard_exactly(&mut processor, WITHIN_THE_EDGE_FADE_OF_THE_END - heard.len()));
    changed(&mut handle);
    heard.extend(heard_for(&mut processor, frames + BLOCK - heard.len()));
    heard.truncate(frames);
    heard
}

#[test]
fn a_bounce_whose_latent_effect_is_taken_off_as_the_end_nears_rings_out_past_it_as_with_no_effect() {
    let (project, kit) = a_kick_through_a_reverb_ringing_past_the_end(Cycling::Off);
    let bounce = bounced_through(&project, kit, a_reverb);
    let (after, regions) = placed_as_the_bounce_of(&project, kit, &bounce, "audio/Kit (audio).wav");
    let bounced = the_track_named(&after, "Kit (audio)");
    let without = render_to_the_end_through(&after, &regions, PlayingThrough::default()).frames;

    let played = played_through_a_latent_effect_changed_as_the_end_nears(&after, &regions, bounced, without.len(), |handle| handle.put_effects_on(bounced, Vec::new()));

    let past_the_end = KICK_SONG_END + LATENCY + EDGE_FADE;
    assert!(loudest(&without[past_the_end..]) > 0.001, "the bounce rings out past the end");
    assert!(furthest_apart(&played[past_the_end..], &without[past_the_end..]) <= ONE_24_BIT_STEP, "with its effect's chain leaving, as with no effect");
}

#[test]
fn a_bounce_whose_latent_track_is_deleted_as_the_end_nears_is_not_heard_past_it() {
    let (project, kit) = a_kick_through_a_reverb_ringing_past_the_end(Cycling::Off);
    let bounce = bounced_through(&project, kit, a_reverb);
    let (after, regions) = placed_as_the_bounce_of(&project, kit, &bounce, "audio/Kit (audio).wav");
    let bounced = the_track_named(&after, "Kit (audio)");
    let mut deleted = after.clone();
    deleted.apply(Command::RemoveTrack { track: bounced }).unwrap();
    let frames = KICK_SONG_END + RINGING_ON_PAST_THE_FADE;

    let played = played_through_a_latent_effect_changed_as_the_end_nears(&after, &regions, bounced, frames, |handle| {
        handle.load(Sequence::from_project_with_audio(&deleted, RENDER_SAMPLE_RATE, &regions));
    });

    assert!(loudest(&played[WITHIN_THE_EDGE_FADE_OF_THE_END - BLOCK..WITHIN_THE_EDGE_FADE_OF_THE_END]) > 0.001, "the bounce was heard until its track went");
    assert_eq!(loudest(&played[KICK_SONG_END + LATENCY + EDGE_FADE..]), 0.0, "past its chain's latency nothing of the bounce was left to hand over at the end");
}
