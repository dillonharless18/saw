use saw_core::{Clip, Command, Note, Project, Sound, TimeSignature, TrackId, TrackSetting};
use saw_engine::{Effect, PlayingThrough, Render, ScaledAndRaised, Sequence, Stereo, create_engine, render_to_the_end, render_to_the_end_through};

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const BAR: u64 = 3_840;
const SOFT: u8 = 60;
const A3: u8 = 57;
const E4: u8 = 64;
const LONGER_THAN_A_RUN: usize = 700;
const CALLS: usize = 40;
const HALVED: ScaledAndRaised = ScaledAndRaised { scaled_by: 0.5, then_raised_by: 0.0 };
const HALVED_AND_RAISED: ScaledAndRaised = ScaledAndRaised { scaled_by: 0.5, then_raised_by: 0.125 };
const DOUBLED: ScaledAndRaised = ScaledAndRaised { scaled_by: 2.0, then_raised_by: 0.0 };
const RAISED_BY_A_QUARTER: ScaledAndRaised = ScaledAndRaised { scaled_by: 1.0, then_raised_by: 0.25 };
const RAISED_BY_AN_EIGHTH: ScaledAndRaised = ScaledAndRaised { scaled_by: 1.0, then_raised_by: 0.125 };
const AS_IT_WAS: ScaledAndRaised = ScaledAndRaised { scaled_by: 1.0, then_raised_by: 0.0 };
const ONLY_A_QUARTER: ScaledAndRaised = ScaledAndRaised { scaled_by: 0.0, then_raised_by: 0.25 };
const SENT_ALL: u8 = 100;
const LOWER_ON_THE_FADER: f32 = 0.3;

fn a_bar_of(sound: Sound, pitch: u8) -> (Project, TrackId) {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    let clip = p.add_clip(Clip::midi(BAR, vec![Note::new(pitch, 0, BAR, SOFT)]));
    let track = p.add_track_playing("Track", sound);
    p.place_clip(track, clip, 0);
    (p, track)
}

fn chain(effects: &[ScaledAndRaised]) -> Vec<Box<dyn Effect>> {
    effects.iter().map(|&effect| Box::new(effect) as Box<dyn Effect>).collect()
}

fn played(project: &Project, effects: Option<(TrackId, Vec<Box<dyn Effect>>)>) -> Vec<f32> {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    if let Some((track, effects)) = effects {
        handle.put_effects_on(track, effects);
    }
    handle.load(Sequence::from_project(project, SAMPLE_RATE));
    handle.play();
    let mut heard = Vec::new();
    let mut call = vec![f32::NAN; LONGER_THAN_A_RUN * CHANNELS];
    for _ in 0..CALLS {
        processor.process(&mut call, CHANNELS);
        heard.extend_from_slice(&call);
    }
    heard
}

fn rendered_through(project: &Project, track: TrackId, effects: &[ScaledAndRaised]) -> Render {
    render_to_the_end_through(project, &[], PlayingThrough { instruments: Vec::new(), effects: vec![(track, chain(effects))], ..PlayingThrough::default() })
}

fn halved(frames: &[Stereo]) -> Vec<Stereo> {
    frames.iter().map(|&frame| frame * 0.5).collect()
}

fn sounds(frames: &[f32]) -> bool {
    frames.iter().any(|&sample| sample.abs() > 1e-3)
}

#[test]
fn a_track_with_the_test_effect_is_heard_through_it_while_playing() {
    let (project, track) = a_bar_of(Sound::Synth, A3);

    let dry = played(&project, None);
    let through_it = played(&project, Some((track, chain(&[HALVED]))));

    assert!(sounds(&dry));
    assert_eq!(through_it, dry.iter().map(|&sample| sample * 0.5).collect::<Vec<_>>());
}

#[test]
fn a_track_with_the_test_effect_is_heard_through_it_in_an_offline_render() {
    let (project, track) = a_bar_of(Sound::Bass, E4);

    let dry = render_to_the_end(&project, &[]);
    let through_it = rendered_through(&project, track, &[HALVED]);

    assert!(sounds(&dry.frames.iter().map(|frame| frame.left).collect::<Vec<_>>()));
    assert_eq!(through_it.frames, halved(&dry.frames));
}

#[test]
fn an_effect_on_another_track_leaves_this_one_as_it_was() {
    let (project, _) = a_bar_of(Sound::Synth, A3);
    let not_in_the_project = TrackId(u32::MAX);

    assert_eq!(rendered_through(&project, not_in_the_project, &[HALVED]), render_to_the_end(&project, &[]));
}

#[test]
fn two_effects_on_a_track_run_in_the_order_added() {
    let (project, track) = a_bar_of(Sound::Synth, A3);

    let halved_then_doubled = rendered_through(&project, track, &[HALVED_AND_RAISED, DOUBLED]);
    let doubled_then_halved = rendered_through(&project, track, &[DOUBLED, HALVED_AND_RAISED]);

    assert_eq!(halved_then_doubled, rendered_through(&project, track, &[RAISED_BY_A_QUARTER]));
    assert_eq!(doubled_then_halved, rendered_through(&project, track, &[RAISED_BY_AN_EIGHTH]));
    assert_ne!(halved_then_doubled, doubled_then_halved);
}

#[test]
fn taking_a_tracks_effects_off_leaves_it_dry() {
    let (project, track) = a_bar_of(Sound::Synth, A3);
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.put_effects_on(track, chain(&[HALVED]));
    handle.put_effects_on(track, Vec::new());
    handle.load(Sequence::from_project(&project, SAMPLE_RATE));
    handle.play();
    let mut heard = vec![f32::NAN; LONGER_THAN_A_RUN * CHANNELS * CALLS];
    for call in heard.chunks_mut(LONGER_THAN_A_RUN * CHANNELS) {
        processor.process(call, CHANNELS);
    }

    assert_eq!(heard, played(&project, None));
}

#[test]
fn a_track_through_its_effects_still_feeds_the_reverb_at_its_send() {
    let (mut project, track) = a_bar_of(Sound::Synth, A3);
    let sending_nothing = render_to_the_end(&project, &[]);
    project.apply(Command::SetTrackSend { track, send: SENT_ALL }).expect("a send is 0 to 100");

    let dry = render_to_the_end(&project, &[]);

    assert_ne!(dry, sending_nothing);
    assert_eq!(rendered_through(&project, track, &[AS_IT_WAS]), dry);
}

#[test]
fn a_tracks_effects_come_before_its_fader() {
    let (mut project, track) = a_bar_of(Sound::Synth, A3);
    let at_rest = rendered_through(&project, track, &[ONLY_A_QUARTER]);
    project.set_track_setting(track, TrackSetting::Volume(LOWER_ON_THE_FADER)).expect("a volume is 0 to the top");

    let lower = rendered_through(&project, track, &[ONLY_A_QUARTER]);

    let last = |render: &Render| render.frames[render.frames.len() - 1];
    assert!(last(&lower).left < last(&at_rest).left, "the effect's own sound is turned down by the fader");
}
