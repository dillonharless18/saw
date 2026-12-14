use saw_core::{AudioSource, HARD_SIDE, MASTER_AT_REST, MOST_SENT, Automated, Clip, Command, CurveEdit, Note, Pad, Project, Sound, TimeSignature, TrackId, TrackKind, TrackSetting, Which, level_of_the_fader, level_of_the_master};
use saw_engine::{AudioRegion, Cycling, RENDER_SAMPLE_RATE, SampleBuffer, Sequence, Stereo, audio_regions, create_engine, render_offline, render_reverb_stem, render_stem, render_to_the_end};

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
const ROUNDING: f32 = 1e-3;

struct Song {
    project: Project,
    track: TrackId,
}

fn a_tone_for_four_bars() -> Song {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: BARS as u32 }).unwrap();
    let track = project.add_track_of_kind("Tone", TrackKind::Audio);
    let source = AudioSource { file: "audio/tone.wav".to_string(), start_frame: 0, frames: BARS * BAR * FRAMES_A_TICK, rate: RATE, trimmed_frames: 0 };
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

    fn with_volume_curve(self, points: &[(u64, f32)]) -> Song {
        let track = self.track;
        self.with_curve(Automated::Volume(track), points)
    }

    fn with_curve(mut self, of: Automated, points: &[(u64, f32)]) -> Song {
        for &(tick, value) in points {
            let edit = CurveEdit::Add { tick, value };
            self.project.apply(Command::EditCurve { of, edit }).unwrap();
        }
        self
    }

    fn sending(mut self, send: u8) -> Song {
        self.project.apply(Command::SetTrackSend { track: self.track, send }).unwrap();
        self
    }

    fn exported(&self) -> Vec<f32> {
        lefts(&self.exported_in_stereo())
    }

    fn exported_in_stereo(&self) -> Vec<Stereo> {
        render_to_the_end(&self.project, &self.regions()).frames
    }

    fn stem(&self) -> Vec<f32> {
        lefts(&render_stem(&self.project, self.track, &self.regions()).frames)
    }

    fn reverb_stem(&self) -> Vec<f32> {
        lefts(&render_reverb_stem(&self.project, &[self.track], &self.regions()).frames)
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

fn rights(frames: &[Stereo]) -> Vec<f32> {
    frames.iter().map(|frame| frame.right).collect()
}

fn in_bar(samples: &[f32], bar: usize) -> &[f32] {
    &samples[(bar - 1) * BAR_FRAMES..bar * BAR_FRAMES]
}

fn tenths_along_bar_2(curved: &[f32], as_set: &[f32]) -> Vec<f32> {
    (1..10).map(|tenth| level_heard_around(curved, as_set, BAR_FRAMES + tenth * BAR_FRAMES / 10)).collect()
}

fn never_rising(levels: &[f32]) -> bool {
    levels.windows(2).all(|pair| pair[1] <= pair[0] + ROUNDING)
}

fn never_falling(levels: &[f32]) -> bool {
    levels.windows(2).all(|pair| pair[1] + ROUNDING >= pair[0])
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

impl Song {
    fn bent_at_bar_2(mut self, bend: f32) -> Song {
        let edit = CurveEdit::Bend { tick: BAR, which: Which::First, bend };
        self.project.apply(Command::EditCurve { of: Automated::Volume(self.track), edit }).unwrap();
        self
    }
}

fn a_ramp_over_bar_2_bent(bend: f32) -> Song {
    a_tone_for_four_bars().with_volume_curve(&a_ramp_over_bar_2()).bent_at_bar_2(bend)
}

fn the_curves_level_at_tenths(song: &Song) -> Vec<f32> {
    let curve = song.project.curve(Automated::Volume(song.track)).unwrap();
    (1..10).map(|tenth| level_of_the_fader(curve.value_at(BAR + tenth * BAR / 10).unwrap())).collect()
}

fn heard_as_the_curve_says(heard: &[f32], said: &[f32]) {
    for (tenth, (heard, said)) in (1..10).zip(heard.iter().zip(said)) {
        assert!((heard - said).abs() < NEAR_ENOUGH, "{tenth}/10 along heard at {heard}, the curve says {said}");
    }
}

#[test]
fn an_exported_ramp_bent_up_rises_early_and_one_bent_down_rises_late_as_the_curve_says() {
    let as_set = a_tone_for_four_bars().exported();
    for bend in [1.0, 0.4, -0.4, -1.0] {
        let bent = a_ramp_over_bar_2_bent(bend);
        let heard = tenths_along_bar_2(&bent.exported(), &as_set);
        heard_as_the_curve_says(&heard, &the_curves_level_at_tenths(&bent));
    }
    let up = tenths_along_bar_2(&a_ramp_over_bar_2_bent(0.6).exported(), &as_set);
    let down = tenths_along_bar_2(&a_ramp_over_bar_2_bent(-0.6).exported(), &as_set);
    let straight = tenths_along_bar_2(&a_tone_for_four_bars().with_volume_curve(&a_ramp_over_bar_2()).exported(), &as_set);
    assert!(up[4] > straight[4] + 0.1 && down[4] < straight[4] - 0.1, "half way: up {}, straight {}, down {}", up[4], straight[4], down[4]);
}

#[test]
fn starting_mid_way_through_a_bent_ramp_plays_the_bent_value_from_the_first_frame() {
    let bent = a_ramp_over_bar_2_bent(0.8);
    let expected = level_of_the_fader(bent.project.curve(Automated::Volume(bent.track)).unwrap().value_at(BAR + BAR / 2).unwrap());
    starts_half_way_through_bar_2_at(bent, expected);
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

fn starts_half_way_through_bar_2_at(curved: Song, expected: f32) {
    let half_way_through_bar_2 = BAR + BAR / 2;
    let as_set = a_tone_for_four_bars().first_block_played_from(half_way_through_bar_2);
    let heard = level_frame_by_frame(&curved.first_block_played_from(half_way_through_bar_2), &as_set);
    assert!(!heard.is_empty(), "the tone is heard in the first block");
    for (at, level) in heard {
        assert!((level - expected).abs() < 0.01, "frame {at} heard at {level}, the curve says {expected}");
    }
}

#[test]
fn starting_mid_ramp_plays_the_curves_value_there_from_the_first_frame() {
    starts_half_way_through_bar_2_at(a_tone_for_four_bars().with_volume_curve(&a_ramp_over_bar_2()), level_of_the_fader(0.5));
}

#[test]
fn starting_mid_way_through_a_master_fade_plays_the_masters_curve_value_there_from_the_first_frame() {
    starts_half_way_through_bar_2_at(a_master_fade_over_bar_2(), level_of_the_master(f32::from(MASTER_AT_REST) / 2.0));
}

#[test]
fn a_cycle_jump_from_full_back_to_silent_lands_on_the_curves_value_without_a_click() {
    wraps_from_full_back_to_silent_without_a_click(a_tone_for_four_bars().with_volume_curve(&a_ramp_over_bar_2()));
}

#[test]
fn a_cycle_jump_on_a_master_curve_from_full_back_to_silent_lands_on_its_value_without_a_click() {
    let master_ramp = a_ramp_over_bar_2().map(|(tick, value)| (tick, value * f32::from(MASTER_AT_REST)));
    wraps_from_full_back_to_silent_without_a_click(a_tone_for_four_bars().with_curve(Automated::MasterVolume, &master_ramp));
}

fn wraps_from_full_back_to_silent_without_a_click(curved: Song) {
    let looping_bar_2 = |song: Song| {
        let mut song = song;
        song.project.set_loop(BAR, 2 * BAR);
        song
    };
    let frames = 3 * BAR_FRAMES;
    let as_set = looping_bar_2(a_tone_for_four_bars()).cycled(frames);
    let curved = looping_bar_2(curved).cycled(frames);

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

#[test]
fn a_pan_curve_from_hard_left_to_hard_right_moves_the_sound_across_the_bar() {
    let as_set = a_tone_for_four_bars().exported_in_stereo();
    let song = a_tone_for_four_bars();
    let track = song.track;
    let panned = song.with_curve(Automated::Pan(track), &[(BAR, -f32::from(HARD_SIDE)), (2 * BAR, f32::from(HARD_SIDE))]).exported_in_stereo();
    let (left, right, as_set) = (lefts(&panned), rights(&panned), lefts(&as_set));

    assert!(loudness(in_bar(&right, 1)) < QUIET && (loudness(in_bar(&left, 1)) / loudness(in_bar(&as_set, 1)) - 1.0).abs() < NEAR_ENOUGH, "hard left before the curve's first point");
    assert!(loudness(in_bar(&left, 3)) < QUIET && (loudness(in_bar(&right, 3)) / loudness(in_bar(&as_set, 3)) - 1.0).abs() < NEAR_ENOUGH, "hard right after its last");
    let (lefts_along, rights_along) = (tenths_along_bar_2(&left, &as_set), tenths_along_bar_2(&right, &as_set));
    assert!(never_rising(&lefts_along) && never_falling(&rights_along), "left {lefts_along:?}, right {rights_along:?}");
    assert!(lefts_along[0] > rights_along[0] && rights_along[8] > lefts_along[8], "left {lefts_along:?}, right {rights_along:?}");
    assert!((lefts_along[4] - 1.0).abs() < NEAR_ENOUGH && (rights_along[4] - 1.0).abs() < NEAR_ENOUGH, "centred half way: {} and {}", lefts_along[4], rights_along[4]);
}

fn a_send_turned_up_over_bar_2() -> Song {
    let song = a_tone_for_four_bars();
    let track = song.track;
    song.with_curve(Automated::ReverbSend(track), &[(BAR, 0.0), (2 * BAR, f32::from(MOST_SENT))])
}

#[test]
fn a_send_curve_turned_up_over_a_bar_sends_nothing_before_it_and_more_and_more_into_the_reverb_stem_across_it() {
    let reverb = a_send_turned_up_over_bar_2().reverb_stem();

    assert!(loudness(in_bar(&reverb, 1)) < QUIET, "nothing sent before the first point");
    let quarters: Vec<f32> = (0..4).map(|quarter| loudness(&reverb[BAR_FRAMES + quarter * BAR_FRAMES / 4..BAR_FRAMES + (quarter + 1) * BAR_FRAMES / 4])).collect();
    assert!(quarters.windows(2).all(|pair| pair[0] < pair[1]), "rises across the bar: {quarters:?}");
    let all_along = a_tone_for_four_bars().sending(MOST_SENT).reverb_stem();
    let in_bar_4 = loudness(in_bar(&reverb, 4)) / loudness(in_bar(&all_along, 4));
    assert!((in_bar_4 - 1.0).abs() < 0.1, "all sent after the last point, heard at {in_bar_4} of a send held up throughout");
}

#[test]
fn a_send_curve_changes_how_much_reverb_the_mix_carries() {
    let dry = a_tone_for_four_bars().exported();
    let sending = a_send_turned_up_over_bar_2().exported();

    let reverb_heard = |bar| loudness(&in_bar(&sending, bar).iter().zip(in_bar(&dry, bar)).map(|(with, without)| with - without).collect::<Vec<f32>>());
    assert!(reverb_heard(1) < QUIET, "no reverb before the first point, heard at {}", reverb_heard(1));
    assert!(reverb_heard(3) > 10.0 * QUIET, "reverb after the last, heard at {}", reverb_heard(3));
}

fn a_master_fade_over_bar_2() -> Song {
    a_tone_for_four_bars().with_curve(Automated::MasterVolume, &[(BAR, f32::from(MASTER_AT_REST)), (2 * BAR, 0.0)])
}

#[test]
fn a_master_curve_fades_the_whole_mix_out() {
    let (heard, full) = (a_master_fade_over_bar_2().exported(), a_tone_for_four_bars().exported());

    let in_bar_1 = level_heard_around(&heard, &full, BAR_FRAMES / 2);
    assert!((in_bar_1 - 1.0).abs() < NEAR_ENOUGH, "full before the first point, heard at {in_bar_1}");
    let along_bar_2 = tenths_along_bar_2(&heard, &full);
    for (tenth, level) in (1..10).zip(&along_bar_2) {
        let expected = level_of_the_master(f32::from(MASTER_AT_REST) * (10 - tenth) as f32 / 10.0);
        assert!((level - expected).abs() < NEAR_ENOUGH, "{tenth}/10 along heard at {level}, the curve says {expected}");
    }
    assert!(loudness(in_bar(&heard, 3)) < QUIET, "silent after the last point");
}

#[test]
fn a_master_curve_leaves_the_stems_as_they_are() {
    assert_eq!(a_master_fade_over_bar_2().stem(), a_tone_for_four_bars().stem());
}

#[test]
fn a_tracks_stem_stays_dry_whatever_its_send_curve() {
    assert_eq!(a_send_turned_up_over_bar_2().stem(), a_tone_for_four_bars().stem());
}

#[test]
fn the_reverb_stem_carries_no_dry_sound_whatever_a_pan_curve() {
    let sending = a_tone_for_four_bars().sending(MOST_SENT);
    let track = sending.track;
    let panned = a_tone_for_four_bars().sending(MOST_SENT).with_curve(Automated::Pan(track), &[(0, -f32::from(HARD_SIDE))]);

    assert_eq!(panned.reverb_stem(), sending.reverb_stem());
}

fn jumps_from_silent_to_full_at_bar_2_without_a_click(curved: &[f32], as_set: &[f32]) {
    let heard = level_frame_by_frame(curved, as_set);
    let jump = BAR_FRAMES;
    let level_in = |frames: std::ops::Range<usize>| heard.iter().filter(move |(at, _)| frames.contains(at)).map(|(_, level)| *level).collect::<Vec<f32>>();
    let just_before = level_in(jump - WINDOW..jump);
    assert!(!just_before.is_empty() && just_before.iter().all(|level| *level < 0.01), "silent up to the jump: {just_before:?}");
    let landed = level_in(jump + GLIDE_SETTLED_FRAMES..jump + 2 * GLIDE_SETTLED_FRAMES);
    assert!(!landed.is_empty() && landed.iter().all(|level| *level > 0.99), "full one glide after the jump: {landed:?}");
    let around = level_in(jump - WINDOW..jump + GLIDE_SETTLED_FRAMES);
    let largest = around.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max);
    assert!(largest < LARGEST_STEP_WITHOUT_A_CLICK, "the level steps by {largest} between frames");
}

fn a_jump_from_silent_to_full_at_bar_2() -> Song {
    a_tone_for_four_bars().with_volume_curve(&[(BAR, 0.0), (BAR, 1.0)])
}

#[test]
fn an_exported_jump_from_silent_to_full_reaches_full_within_one_glide_without_a_click() {
    jumps_from_silent_to_full_at_bar_2_without_a_click(&a_jump_from_silent_to_full_at_bar_2().exported(), &a_tone_for_four_bars().exported());
}

#[test]
fn a_played_jump_from_silent_to_full_reaches_full_within_one_glide_without_a_click() {
    let frames = 3 * BAR_FRAMES;
    jumps_from_silent_to_full_at_bar_2_without_a_click(&a_jump_from_silent_to_full_at_bar_2().cycled(frames), &a_tone_for_four_bars().cycled(frames));
}
