use saw_core::{Clip, Command, Note, Project, Sound, SoundSettings, TimeSignature, TrackId};
use saw_engine::{AudioProcessor, EngineHandle, Sequence, create_engine};

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const SECOND: usize = SAMPLE_RATE as usize;
const TWO_BARS: u64 = 7_680;
const A4: u8 = 69;
const VELOCITY: u8 = 100;
const HALF: f32 = 0.5;
const ABOUT_HALF: std::ops::Range<f32> = 0.45..0.55;
const DARK_HZ: f32 = 400.0;
const AS_BRIGHT: std::ops::Range<f32> = 0.8..1.25;

fn a4_held_on_a_synth() -> (Project, TrackId) {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.set_loop(0, TWO_BARS);
    let clip = p.add_clip(Clip::midi(TWO_BARS, vec![Note::new(A4, 0, TWO_BARS, VELOCITY)]));
    let track = p.add_track_playing("Track", Sound::Synth);
    p.place_clip(track, clip, 0);
    (p, track)
}

fn tweaked(mut p: Project, track: TrackId, settings: SoundSettings) -> Project {
    p.apply(Command::SetSoundSettings { track, settings: Some(settings) }).unwrap();
    p
}

fn synth() -> SoundSettings {
    Sound::Synth.default_settings().unwrap()
}

fn half_as_loud() -> SoundSettings {
    SoundSettings { gain: synth().gain * HALF, ..synth() }
}

fn half_as_loud_and_dark() -> SoundSettings {
    SoundSettings { settled_cutoff_hz: DARK_HZ, opening_cutoff_hz: DARK_HZ, ..half_as_loud() }
}

fn engine_with(project: &Project) -> (EngineHandle, AudioProcessor) {
    let (mut handle, processor) = create_engine(SAMPLE_RATE);
    handle.load(Sequence::from_project(project, SAMPLE_RATE));
    (handle, processor)
}

fn render_left(processor: &mut AudioProcessor, frames: usize) -> Vec<f32> {
    let mut buffer = vec![f32::NAN; frames * CHANNELS];
    processor.process(&mut buffer, CHANNELS);
    buffer.iter().step_by(CHANNELS).copied().collect()
}

fn played_from_its_start(project: &Project, frames: usize) -> Vec<f32> {
    let (mut handle, mut processor) = engine_with(project);
    handle.play();
    render_left(&mut processor, frames)
}

fn rms(samples: impl Iterator<Item = f32>) -> f32 {
    let (sum, count) = samples.fold((0.0, 0usize), |(sum, count), s| (sum + s * s, count + 1));
    (sum / count as f32).sqrt()
}

fn brightness(samples: &[f32]) -> f32 {
    rms(samples.windows(2).map(|w| w[1] - w[0])) / rms(samples.iter().copied())
}

fn max_step(samples: &[f32]) -> f32 {
    samples.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max)
}

fn steady(samples: &[f32]) -> &[f32] {
    &samples[samples.len() / 2..]
}

#[test]
fn a_track_plays_with_its_own_settings() {
    let (p, track) = a4_held_on_a_synth();
    let as_it_was = played_from_its_start(&p, SECOND);

    let as_tweaked = played_from_its_start(&tweaked(p, track, half_as_loud()), SECOND);

    let loudness = rms(steady(&as_tweaked).iter().copied()) / rms(steady(&as_it_was).iter().copied());
    assert!(ABOUT_HALF.contains(&loudness), "half the gain is about half as loud ({loudness})");
}

#[test]
fn a_change_of_settings_is_heard_while_its_note_is_held_without_a_click() {
    let (p, track) = a4_held_on_a_synth();
    let changed = tweaked(p.clone(), track, half_as_loud_and_dark());
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    let before = render_left(&mut processor, SECOND / 2);

    handle.load(Sequence::from_project(&changed, SAMPLE_RATE));
    let change = render_left(&mut processor, SECOND / 2);
    let after = render_left(&mut processor, SECOND / 4);

    let as_changed = played_from_its_start(&changed, SECOND);
    let ratio = brightness(&after) / brightness(steady(&as_changed));
    assert!(AS_BRIGHT.contains(&ratio), "after the change it is as dark as its new settings ({ratio})");
    let louder_of_the_two = max_step(&before) + max_step(&as_changed);
    assert!(max_step(&change) < louder_of_the_two, "the change did not click ({} against {louder_of_the_two})", max_step(&change));
}
