use saw_core::{Clip, Note, Pad, Project, Sound, TimeSignature, TrackId};
use saw_engine::{Effect, EngineHandle, HeardLater, Sequence, create_engine};

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const BAR: u64 = 3_840;
const A_CALL: usize = 700;
const CALLS: usize = 30;
const HEARD: f32 = 1e-3;
const KICKED_SOFTLY: u8 = 40;
const STRUCK: u64 = 40;
const STRUCK_AGAIN: u64 = 100;
const STOPPED_AT_CALL: usize = 7;
const STOPPED_AT: usize = STOPPED_AT_CALL * A_CALL;
const THE_FADE: usize = 960;
const A_SMALL_MARGIN: usize = 480;
const A_LONG_LATENCY: usize = 8_192;

struct Song {
    project: Project,
    other: TrackId,
    drums: TrackId,
}

fn kicks_beside_another_track() -> Song {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let other = project.add_track_playing("Other", Sound::Synth);
    let kicks = [STRUCK, STRUCK_AGAIN].iter().map(|tick| Note::new(Pad::Kick.pitch(), *tick, BAR / 4, KICKED_SOFTLY)).collect();
    let clip = project.add_clip(Clip::midi(BAR, kicks));
    let drums = project.add_track_playing("Drums", Sound::DrumKit);
    project.place_clip(drums, clip, 0);
    Song { project, other, drums }
}

fn later_by(frames: usize) -> Vec<Box<dyn Effect>> {
    vec![Box::new(HeardLater::by(frames))]
}

fn stopped_at_call_seven(song: &Song, put_on: impl Fn(&mut EngineHandle)) -> Vec<f32> {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    put_on(&mut handle);
    handle.load(Sequence::from_project(&song.project, SAMPLE_RATE));
    handle.play();
    let mut heard = vec![f32::NAN; CALLS * A_CALL * CHANNELS];
    for (call, samples) in heard.chunks_mut(A_CALL * CHANNELS).enumerate() {
        if call == STOPPED_AT_CALL {
            handle.stop();
        }
        processor.process(samples, CHANNELS);
    }
    heard
}

fn sounds(samples: &[f32]) -> bool {
    samples.iter().any(|sample| sample.abs() > HEARD)
}

fn frames(from: usize, to: usize) -> std::ops::Range<usize> {
    from * CHANNELS..to * CHANNELS
}

fn after_stop(frames: usize) -> std::ops::RangeFrom<usize> {
    (STOPPED_AT + frames) * CHANNELS..
}

#[test]
fn with_an_effect_reporting_a_long_latency_in_the_song_a_plain_track_is_silent_within_the_fade_and_a_small_margin_after_stop() {
    let song = kicks_beside_another_track();

    let heard = stopped_at_call_seven(&song, |handle| handle.put_effects_on(song.other, later_by(A_LONG_LATENCY)));

    assert!(sounds(&heard[frames(STOPPED_AT, STOPPED_AT + A_CALL)]), "the kick rings as Stop is pressed");
    assert!(!sounds(&heard[after_stop(THE_FADE + A_SMALL_MARGIN)]));
}

#[test]
fn a_track_through_an_effect_reporting_a_long_latency_rings_on_through_its_delay_after_stop_then_falls_silent() {
    let song = kicks_beside_another_track();

    let heard = stopped_at_call_seven(&song, |handle| handle.put_effects_on(song.drums, later_by(A_LONG_LATENCY)));

    assert!(sounds(&heard[frames(STOPPED_AT + THE_FADE + A_SMALL_MARGIN, STOPPED_AT + A_LONG_LATENCY)]), "what was in its delay as Stop was pressed");
    assert!(!sounds(&heard[after_stop(A_LONG_LATENCY + THE_FADE + A_SMALL_MARGIN)]));
}
