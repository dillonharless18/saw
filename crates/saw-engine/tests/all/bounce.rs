use std::io::Cursor;

use saw_core::{Automated, Clip, Command, CurveEdit, Note, Output, PickedAudio, Project, Sound, StripKey, TimeSignature, TrackId, TrackSetting};
use saw_engine::{
    AudioId, Effect, HeardLater, PlayingThrough, RENDER_SAMPLE_RATE, SampleBuffer, ScaledAndRaised, Stereo, audio_regions, float_wav_file, render_bounce_playing_through_into,
    render_to_the_end_through, wav_frames,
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
const BAR_FRAMES: usize = 2 * 48_000;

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

#[test]
fn the_song_renders_the_same_with_the_original_muted_and_its_bounce_playing() {
    let song = a_song_with_a_mixed_vocal();
    let before = render_to_the_end_through(&song.project, &[], the_songs_effects(&song)).frames;
    let bounce = the_bounce_of(&song);

    let (after_project, regions) = bounced_into(&song, &bounce);
    let after = render_to_the_end_through(&after_project, &regions, the_songs_effects(&song)).frames;

    assert!(loudest(&before) > 0.05, "the song is heard");
    let heard_alike = SONG_END - EDGE_FADE;
    let apart = furthest_apart(&before[..heard_alike], &after[..heard_alike]);
    assert!(apart <= ONE_24_BIT_STEP, "within one step of a 24-bit file: {apart}");
}

#[test]
fn known_bug_656_a_bounce_ringing_past_the_songs_end_is_faded_out_at_the_end_as_every_audio_clip_is() {
    let song = a_song_with_a_mixed_vocal();
    let before = render_to_the_end_through(&song.project, &[], the_songs_effects(&song)).frames;
    let bounce = the_bounce_of(&song);

    let (after_project, regions) = bounced_into(&song, &bounce);
    let after = render_to_the_end_through(&after_project, &regions, the_songs_effects(&song)).frames;

    assert!(loudest(&bounce[SONG_END..]) > 0.01, "the file holds the ring-out");
    assert!(furthest_apart(&before[SONG_END - EDGE_FADE..], &after[SONG_END - EDGE_FADE..]) > 0.001, "the song's last 3 ms and its ring-out differ");
    assert!(after.len() < before.len(), "the song with the bounce ends its ring-out sooner");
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
fn known_bug_657_a_bounce_sounding_from_the_songs_first_frame_fades_in_over_its_first_3_ms_as_every_audio_clip_does() {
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

    assert!(furthest_apart(&before[..EDGE_FADE], &after[..EDGE_FADE]) > 0.001, "the kick's first 3 ms are faded in");
    assert!(furthest_apart(&before[EDGE_FADE..BAR_FRAMES], &after[EDGE_FADE..BAR_FRAMES]) <= ONE_24_BIT_STEP, "and the rest is as it was");
}
