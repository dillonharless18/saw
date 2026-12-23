use std::f32::consts::TAU;

use saw_core::{Clip, Note, Project, Sound, TimeSignature, TrackId};
use saw_engine::{
    Effect, Filter, FilterMode, FilterSetting, LEAST_CUTOFF_HZ, MOST_CUTOFF_HZ, MOST_FRAMES_A_BLOCK, PlayingThrough, RENDER_SAMPLE_RATE, Render, Sequence, Stereo, Wobble, create_engine, render_stem_playing_through_into, render_to_the_end,
    render_to_the_end_through,
};

const RATE: u32 = RENDER_SAMPLE_RATE;
const A_SECOND: usize = RATE as usize;
const A_THOUSAND_HZ: f32 = 1_000.0;
const TWO_OCTAVES_BELOW: f32 = 250.0;
const TWO_OCTAVES_ABOVE: f32 = 4_000.0;
const TONE: f32 = 0.25;
const FAR_BELOW_DB: f32 = -20.0;
const WITHIN_DB: f32 = 1.0;
const INAUDIBLE_DB: f32 = 0.1;
const LOUDEST_SWEPT: f32 = 1.5;
const RUNS_SWEPT: usize = 400;
const CUTOFFS_HELD: usize = 60;
const RUNS_A_SWEEP: usize = 16;
const A_BAR: u64 = 3_840;
const SOFT: u8 = 70;
const A2: u8 = 45;
const CHANNELS: usize = 2;

fn sine(hz: f32, frames: usize) -> Vec<Stereo> {
    (0..frames).map(|frame| Stereo::centred(TONE * (TAU * hz * frame as f32 / RATE as f32).sin())).collect()
}

fn loudness(frames: &[Stereo]) -> f32 {
    (frames.iter().map(|frame| frame.left * frame.left).sum::<f32>() / frames.len() as f32).sqrt()
}

fn decibels(ratio: f32) -> f32 {
    20.0 * ratio.log10()
}

fn through(effect: &mut dyn Effect, mut audio: Vec<Stereo>) -> Vec<Stereo> {
    for run in audio.chunks_mut(MOST_FRAMES_A_BLOCK) {
        effect.process(run);
    }
    audio
}

fn gain_db(setting: FilterSetting, hz: f32) -> f32 {
    let heard = through(&mut Filter::at(RATE, setting), sine(hz, A_SECOND));
    let settled = A_SECOND / 2..;
    decibels(loudness(&heard[settled.clone()]) / loudness(&sine(hz, A_SECOND)[settled]))
}

fn at_a_thousand_hz(mode: FilterMode, resonance: f32) -> FilterSetting {
    FilterSetting { mode, cutoff_hz: A_THOUSAND_HZ, resonance, wobble: Wobble::AS_ADDED }
}

#[test]
fn a_low_pass_removes_the_highs_above_its_cutoff_and_keeps_the_lows() {
    let low_pass = at_a_thousand_hz(FilterMode::LowPass, 0.0);
    assert!(gain_db(low_pass, TWO_OCTAVES_ABOVE) < FAR_BELOW_DB, "{} dB", gain_db(low_pass, TWO_OCTAVES_ABOVE));
    assert!(gain_db(low_pass, TWO_OCTAVES_BELOW).abs() < WITHIN_DB, "{} dB", gain_db(low_pass, TWO_OCTAVES_BELOW));
}

#[test]
fn a_high_pass_removes_the_lows_below_its_cutoff_and_keeps_the_highs() {
    let high_pass = at_a_thousand_hz(FilterMode::HighPass, 0.0);
    assert!(gain_db(high_pass, TWO_OCTAVES_BELOW) < FAR_BELOW_DB, "{} dB", gain_db(high_pass, TWO_OCTAVES_BELOW));
    assert!(gain_db(high_pass, TWO_OCTAVES_ABOVE).abs() < WITHIN_DB, "{} dB", gain_db(high_pass, TWO_OCTAVES_ABOVE));
}

#[test]
fn a_band_pass_keeps_its_cutoff_and_lowers_both_the_lows_and_the_highs() {
    let band_pass = at_a_thousand_hz(FilterMode::BandPass, 0.0);
    let centre = gain_db(band_pass, A_THOUSAND_HZ);
    for away in [TWO_OCTAVES_BELOW, TWO_OCTAVES_ABOVE] {
        assert!(gain_db(band_pass, away) < centre - 9.0, "{away} Hz: {} dB against {centre} dB at the cutoff", gain_db(band_pass, away));
    }
}

#[test]
fn resonance_raises_the_level_at_the_cutoff_in_every_mode() {
    for mode in FilterMode::ALL {
        let flat = gain_db(at_a_thousand_hz(mode, 0.0), A_THOUSAND_HZ);
        let singing = gain_db(at_a_thousand_hz(mode, 1.0), A_THOUSAND_HZ);
        assert!(singing > flat + 15.0, "{mode:?}: {singing} dB against {flat} dB");
    }
}

#[test]
fn a_new_filter_changes_no_tone_from_20_hz_to_10_khz_by_a_tenth_of_a_decibel() {
    for hz in [20.0, 100.0, 1_000.0, 5_000.0, 10_000.0] {
        let changed = gain_db(FilterSetting::AS_ADDED, hz);
        assert!(changed.abs() < INAUDIBLE_DB, "{hz} Hz changed by {changed} dB");
    }
}

fn a_low_tone_and_a_high_one(frames: usize) -> Vec<Stereo> {
    sine(110.0, frames).into_iter().zip(sine(3_300.0, frames)).map(|(low, high)| low + high).collect()
}

fn largest_step(frames: &[Stereo]) -> f32 {
    frames.windows(2).map(|pair| (pair[1].left - pair[0].left).abs()).fold(0.0, f32::max)
}

fn loudest(frames: &[Stereo]) -> f32 {
    frames.iter().map(|frame| frame.left.abs().max(frame.right.abs())).fold(0.0, f32::max)
}

fn across_the_range(share: f32) -> f32 {
    LEAST_CUTOFF_HZ * (MOST_CUTOFF_HZ / LEAST_CUTOFF_HZ).powf(share)
}

fn swept_cutoff(run: usize) -> f32 {
    let along = (run % RUNS_A_SWEEP) as f32 / (RUNS_A_SWEEP - 1) as f32;
    across_the_range(if run.is_multiple_of(2) { along } else { 1.0 - along })
}

fn swept(mode: FilterMode) -> Vec<Stereo> {
    let mut filter = Filter::at(RATE, FilterSetting { mode, cutoff_hz: 20.0, resonance: 1.0, wobble: Wobble::AS_ADDED });
    let dial = filter.dial();
    let mut audio = a_low_tone_and_a_high_one(RUNS_SWEPT * MOST_FRAMES_A_BLOCK);
    for (at, run) in audio.chunks_mut(MOST_FRAMES_A_BLOCK).enumerate() {
        dial.turn_to(FilterSetting { mode, cutoff_hz: swept_cutoff(at), resonance: 1.0, wobble: Wobble::AS_ADDED });
        filter.process(run);
    }
    audio
}

fn largest_step_held_still(mode: FilterMode) -> f32 {
    (0..=CUTOFFS_HELD).map(|step| across_the_range(step as f32 / CUTOFFS_HELD as f32)).map(|cutoff_hz| largest_step(&through(&mut Filter::at(RATE, FilterSetting { mode, cutoff_hz, resonance: 1.0, wobble: Wobble::AS_ADDED }), a_low_tone_and_a_high_one(A_SECOND / 4)))).fold(0.0, f32::max)
}

#[test]
fn swept_across_its_whole_range_every_run_at_full_resonance_it_stays_finite_within_its_level_and_makes_no_click() {
    for mode in FilterMode::ALL {
        let heard = swept(mode);
        let held = largest_step_held_still(mode);
        assert!(heard.iter().all(|frame| frame.left.is_finite() && frame.right.is_finite()), "{mode:?}");
        assert!(loudest(&heard) < LOUDEST_SWEPT, "{mode:?}: {}", loudest(&heard));
        assert!(largest_step(&heard) <= held, "{mode:?}: a step of {} where the filter held still at any cutoff steps {held} at most", largest_step(&heard));
    }
}

fn largest_step_held_at(setting: FilterSetting) -> f32 {
    largest_step(&through(&mut Filter::at(RATE, setting), a_low_tone_and_a_high_one(A_SECOND / 4)))
}

#[test]
fn switched_from_one_mode_to_another_inside_a_run_at_full_resonance_it_makes_no_click() {
    for (from, to) in [(FilterMode::LowPass, FilterMode::HighPass), (FilterMode::HighPass, FilterMode::BandPass), (FilterMode::BandPass, FilterMode::LowPass)] {
        let at = |mode| FilterSetting { mode, cutoff_hz: A_THOUSAND_HZ, resonance: 1.0, wobble: Wobble::AS_ADDED };
        let mut filter = Filter::at(RATE, at(from));
        let mut audio = a_low_tone_and_a_high_one(A_SECOND / 4);
        let (before, after) = audio.split_at_mut(A_SECOND / 8 + MOST_FRAMES_A_BLOCK / 2);
        for run in before.chunks_mut(MOST_FRAMES_A_BLOCK) {
            filter.process(run);
        }
        filter.dial().turn_to(at(to));
        for run in after.chunks_mut(MOST_FRAMES_A_BLOCK) {
            filter.process(run);
        }

        let held = largest_step_held_at(at(from)).max(largest_step_held_at(at(to)));
        assert!(largest_step(&audio) <= held, "{from:?} to {to:?}: a step of {} where either mode held still steps {held} at most", largest_step(&audio));
    }
}

fn a_bass_note() -> (Project, TrackId) {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let clip = project.add_clip(Clip::midi(A_BAR, vec![Note::new(A2, 0, A_BAR, SOFT)]));
    let track = project.add_track_playing("Bass", Sound::Synth);
    project.place_clip(track, clip, 0);
    (project, track)
}

const DARK_AND_SINGING: FilterSetting = FilterSetting { mode: FilterMode::LowPass, cutoff_hz: 400.0, resonance: 0.6, wobble: Wobble::AS_ADDED };

fn saws_filter() -> Vec<Box<dyn Effect>> {
    vec![Box::new(Filter::at(RATE, DARK_AND_SINGING))]
}

fn played(project: &Project, effects: Option<(TrackId, Vec<Box<dyn Effect>>)>) -> Vec<Stereo> {
    let (mut handle, mut processor) = create_engine(RATE);
    if let Some((track, effects)) = effects {
        handle.put_effects_on(track, effects);
    }
    handle.load(Sequence::from_project(project, RATE));
    handle.play();
    let mut call = vec![0.0; MOST_FRAMES_A_BLOCK * CHANNELS];
    let mut heard = Vec::new();
    while heard.len() < A_SECOND {
        processor.process(&mut call, CHANNELS);
        heard.extend(call.chunks(CHANNELS).map(|frame| Stereo { left: frame[0], right: frame[1] }));
    }
    heard
}

fn stem(project: &Project, track: TrackId) -> Vec<Stereo> {
    let mut frames = Vec::new();
    render_stem_playing_through_into(project, track, &[], PlayingThrough { effects: vec![(track, saws_filter())], ..PlayingThrough::default() }, |run: &[Stereo]| {
        frames.extend_from_slice(run);
        Ok::<(), ()>(())
    })
    .expect("the stem renders");
    frames
}

fn apart(one: &[Stereo], other: &[Stereo]) -> f32 {
    one.iter().zip(other).map(|(one, other)| (one.left - other.left).abs().max((one.right - other.right).abs())).fold(0.0, f32::max)
}

fn the_dry_sound_through_saws_filter(dry: Vec<Stereo>) -> Vec<Stereo> {
    through(&mut Filter::at(RATE, DARK_AND_SINGING), dry)
}

#[test]
fn playback_a_stem_and_the_mix_file_each_hear_the_bass_through_the_same_filter() {
    let (project, track) = a_bass_note();
    let mix: Render = render_to_the_end_through(&project, &[], PlayingThrough { effects: vec![(track, saws_filter())], ..PlayingThrough::default() });
    let dry_mix = render_to_the_end(&project, &[]).frames;
    let heard = played(&project, Some((track, saws_filter())));
    let dry_heard = played(&project, None);

    assert!(loudest(&mix.frames) > 1e-2, "the filtered bass is heard");
    assert!(apart(&mix.frames, &dry_mix) > 1e-2, "the filter is heard");
    assert_eq!(stem(&project, track), mix.frames, "the stem and the mix file");
    assert!(apart(&mix.frames, &the_dry_sound_through_saws_filter(dry_mix)) < 1e-6, "the mix file");
    assert!(apart(&heard, &the_dry_sound_through_saws_filter(dry_heard)) < 1e-6, "playback");
}
