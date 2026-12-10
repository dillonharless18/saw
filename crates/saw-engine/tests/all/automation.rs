use saw_core::{AudioSource, Automated, Clip, Command, CurveEdit, Note, Pad, Project, Sound, TimeSignature, TrackId, TrackKind, TrackSetting, level_of_the_fader};
use saw_engine::{AudioRegion, Cycling, RENDER_SAMPLE_RATE, SampleBuffer, Sequence, Stereo, audio_regions, create_engine, render_offline, render_stem, render_to_the_end};

const RATE: u32 = RENDER_SAMPLE_RATE;
const BAR: u64 = 3_840;
const FRAMES_A_TICK: u64 = 25;
const BAR_FRAMES: usize = (BAR * FRAMES_A_TICK) as usize;
const BARS: u64 = 4;
const TONE: f32 = 0.5;
const TONE_HZ: f32 = 440.0;
const WINDOW: usize = 480;
const NEAR_ENOUGH: f32 = 0.03;
const QUIET: f32 = 1e-3;
const BLOCK: usize = 512;
const GLIDE_SETTLED_FRAMES: usize = RATE as usize / 20;
const READABLE: f32 = 0.1;
const LARGEST_STEP_WITHOUT_A_CLICK: f32 = 0.05;

struct Song {
    project: Project,
    track: TrackId,
}

fn a_tone_for_four_bars() -> Song {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: BARS as u32 }).unwrap();
    let track = project.add_track_of_kind("Tone", TrackKind::Audio);
    let source = AudioSource { file: "audio/tone.wav".to_string(), start_frame: 0, frames: BARS * BAR * FRAMES_A_TICK, rate: RATE };
    let clip = project.add_clip(Clip::audio(BARS * BAR, source));
    project.place_clip(track, clip, 0);
    Song { project, track }
}

fn a_tone() -> SampleBuffer {
    let frames: Vec<Stereo> =
        (0..(BARS as usize + 1) * BAR_FRAMES).map(|frame| Stereo::centred(TONE * (std::f32::consts::TAU * TONE_HZ * frame as f32 / RATE as f32).sin())).collect();
    SampleBuffer::new(frames)
}

impl Song {
    fn regions(&self) -> Vec<AudioRegion> {
        let tone = a_tone();
        audio_regions(&self.project, RATE, |_| Some(tone.clone()))
    }

    fn with_volume_curve(mut self, points: &[(u64, f32)]) -> Song {
        for &(tick, value) in points {
            let edit = CurveEdit::Add { tick, value };
            self.project.apply(Command::EditCurve { of: Automated::Volume(self.track), edit }).unwrap();
        }
        self
    }

    fn exported(&self) -> Vec<f32> {
        lefts(&render_to_the_end(&self.project, &self.regions()).frames)
    }

    fn stem(&self) -> Vec<f32> {
        lefts(&render_stem(&self.project, self.track, &self.regions()).frames)
    }

    fn cycled(&self, frames: usize) -> Vec<f32> {
        render_offline(Sequence::from_project_cycling(&self.project, RATE, &self.regions(), Cycling::On), RATE, frames)
    }

    fn first_block_played_from(&self, tick: u64) -> Vec<f32> {
        let (mut handle, mut processor) = create_engine(RATE);
        handle.load(Sequence::from_project_cycling(&self.project, RATE, &self.regions(), Cycling::Off));
        handle.seek(tick * FRAMES_A_TICK);
        handle.play();
        let mut block = vec![0.0; BLOCK];
        processor.process(&mut block, 1);
        block
    }
}

fn lefts(frames: &[Stereo]) -> Vec<f32> {
    frames.iter().map(|frame| frame.left).collect()
}

fn loudness(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

fn level_heard_around(curved: &[f32], as_set: &[f32], frame: usize) -> f32 {
    let window = frame - WINDOW / 2..frame + WINDOW / 2;
    loudness(&curved[window.clone()]) / loudness(&as_set[window])
}

fn level_frame_by_frame(curved: &[f32], as_set: &[f32]) -> Vec<(usize, f32)> {
    curved.iter().zip(as_set).enumerate().filter(|(_, (_, set))| set.abs() > READABLE).map(|(at, (curved, set))| (at, curved / set)).collect()
}

fn a_ramp_over_bar_2() -> [(u64, f32); 2] {
    [(BAR, 0.0), (2 * BAR, 1.0)]
}

fn follows_a_ramp_over_bar_2(curved: &[f32], as_set: &[f32]) {
    assert!(loudness(as_set) > READABLE, "the tone is heard");
    let in_bar_1 = loudness(&curved[BAR_FRAMES / 4..3 * BAR_FRAMES / 4]);
    assert!(in_bar_1 < QUIET, "flat at the first point's value before it, heard at {in_bar_1}");
    let along_bar_2: Vec<f32> = (1..10).map(|tenth| level_heard_around(curved, as_set, BAR_FRAMES + tenth * BAR_FRAMES / 10)).collect();
    assert!(along_bar_2.windows(2).all(|pair| pair[0] < pair[1]), "rises across the bar: {along_bar_2:?}");
    for (tenth, heard) in (1..10).zip(&along_bar_2) {
        let expected = level_of_the_fader(tenth as f32 / 10.0);
        assert!((heard - expected).abs() < NEAR_ENOUGH, "{tenth}/10 along heard at {heard}, the curve says {expected}");
    }
    let in_bar_3 = level_heard_around(curved, as_set, 2 * BAR_FRAMES + BAR_FRAMES / 2);
    assert!((in_bar_3 - 1.0).abs() < NEAR_ENOUGH, "flat at the last point's value after it, heard at {in_bar_3}");
}

#[test]
fn an_exported_track_ramped_from_silent_to_full_over_a_bar_rises_across_that_bar_as_the_curve_says() {
    let as_set = a_tone_for_four_bars();
    let curved = a_tone_for_four_bars().with_volume_curve(&a_ramp_over_bar_2());

    follows_a_ramp_over_bar_2(&curved.exported(), &as_set.exported());
}

#[test]
fn a_tracks_stem_follows_its_curve() {
    let as_set = a_tone_for_four_bars();
    let curved = a_tone_for_four_bars().with_volume_curve(&a_ramp_over_bar_2());

    follows_a_ramp_over_bar_2(&curved.stem(), &as_set.stem());
}

#[test]
fn a_track_with_no_curve_plays_at_its_slider() {
    let mut half_way = a_tone_for_four_bars();
    let track = half_way.track;
    half_way.project.set_track_setting(track, TrackSetting::Volume(0.5)).unwrap();
    let as_set = a_tone_for_four_bars().exported();
    let heard = level_heard_around(&half_way.exported(), &as_set, BAR_FRAMES + BAR_FRAMES / 2);
    assert!((heard - level_of_the_fader(0.5)).abs() < NEAR_ENOUGH, "heard at {heard}");
}

#[test]
fn a_muted_track_stays_silent_whatever_its_curve() {
    let mut muted = a_tone_for_four_bars().with_volume_curve(&[(0, 1.0)]);
    let track = muted.track;
    muted.project.set_track_setting(track, TrackSetting::Muted(true)).unwrap();
    assert!(loudness(&muted.exported()) < QUIET);
}

#[test]
fn starting_mid_ramp_plays_the_curves_value_there_from_the_first_frame() {
    let half_way_through_bar_2 = BAR + BAR / 2;
    let as_set = a_tone_for_four_bars().first_block_played_from(half_way_through_bar_2);
    let curved = a_tone_for_four_bars().with_volume_curve(&a_ramp_over_bar_2()).first_block_played_from(half_way_through_bar_2);

    let heard = level_frame_by_frame(&curved, &as_set);
    assert!(!heard.is_empty(), "the tone is heard in the first block");
    let expected = level_of_the_fader(0.5);
    for (at, level) in heard {
        assert!((level - expected).abs() < 0.01, "frame {at} heard at {level}, the curve says {expected}");
    }
}

#[test]
fn a_cycle_jump_from_full_back_to_silent_lands_on_the_curves_value_without_a_click() {
    let looping_bar_2 = |song: Song| {
        let mut song = song;
        song.project.set_loop(BAR, 2 * BAR);
        song
    };
    let frames = 3 * BAR_FRAMES;
    let as_set = looping_bar_2(a_tone_for_four_bars()).cycled(frames);
    let curved = looping_bar_2(a_tone_for_four_bars().with_volume_curve(&a_ramp_over_bar_2())).cycled(frames);

    let heard = level_frame_by_frame(&curved, &as_set);
    let wrap = 2 * BAR_FRAMES;
    let just_before: Vec<f32> = heard.iter().filter(|(at, _)| (wrap - WINDOW..wrap).contains(at)).map(|(_, level)| *level).collect();
    assert!(!just_before.is_empty() && just_before.iter().all(|level| *level > 0.95), "full at the end of the pass: {just_before:?}");
    let landed: Vec<f32> = heard.iter().filter(|(at, _)| (wrap + GLIDE_SETTLED_FRAMES..wrap + 2 * GLIDE_SETTLED_FRAMES).contains(at)).map(|(_, level)| *level).collect();
    assert!(!landed.is_empty() && landed.iter().all(|level| *level < 0.01), "silent again after the jump: {landed:?}");
    let around_the_wrap = heard.iter().filter(|(at, _)| (wrap - WINDOW..wrap + GLIDE_SETTLED_FRAMES).contains(at));
    let steps: Vec<f32> = around_the_wrap.clone().zip(around_the_wrap.skip(1)).map(|((_, a), (_, b))| (b - a).abs()).collect();
    let largest = steps.iter().copied().fold(0.0, f32::max);
    assert!(largest < LARGEST_STEP_WITHOUT_A_CLICK, "the level steps by {largest} between frames");
}

#[test]
fn a_drum_hit_where_a_fade_in_starts_from_silent_is_struck_and_swells_in_with_the_curve() {
    const A_QUARTER_BEAT: u64 = 240;
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let drums = project.add_track_playing("Drums", Sound::DrumKit);
    let clip = project.add_clip(Clip::midi(BAR, vec![Note::new(Pad::OpenHat.pitch(), 0, BAR, 110)]));
    project.place_clip(drums, clip, 0);
    for (tick, value) in [(0, 0.0), (A_QUARTER_BEAT, 1.0)] {
        project.apply(Command::EditCurve { of: Automated::Volume(drums), edit: CurveEdit::Add { tick, value } }).unwrap();
    }

    let render = lefts(&render_to_the_end(&project, &[]).frames);
    let after_the_fade_in = (A_QUARTER_BEAT * FRAMES_A_TICK) as usize;
    let heard = loudness(&render[after_the_fade_in..after_the_fade_in + BAR_FRAMES / 8]);
    assert!(heard > QUIET, "the hat swells in, heard at {heard}");
}
