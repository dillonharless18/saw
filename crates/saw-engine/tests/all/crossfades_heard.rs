use std::f32::consts::TAU;
use std::path::PathBuf;

use saw_core::{AudioSource, Clip, ClipId, Command, Project, TimeSignature, TrackId, TrackKind};
use saw_engine::{AudioId, AudioPool, RENDER_SAMPLE_RATE, Sequence, Stereo, audio_regions, create_engine, render_to_the_end, wav_file};

const RATE: usize = RENDER_SAMPLE_RATE as usize;
const SECOND: usize = RATE;
const BAR: u64 = 3_840;
const BAR_FRAMES: usize = 2 * SECOND;
const TAKE_SECONDS: usize = 5;
const LOW: &str = "audio/low.wav";
const HIGH: &str = "audio/high.wav";
const TWENTY_MS: usize = SECOND / 50;
const EVEN_WITHIN_DB: f32 = 0.5;
const AS_IT_WAS_WITHIN: f32 = 1e-3;

fn tone(hz: f32, level: f32) -> Vec<Stereo> {
    (0..TAKE_SECONDS * SECOND).map(|frame| Stereo::centred(level * (TAU * hz * frame as f32 / RATE as f32).sin())).collect()
}

fn two_tones_in_a_folder_of_their_own(test: &str, level: f32) -> AudioPool {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("crossfades_heard-{test}.saw"));
    std::fs::create_dir_all(folder.join("audio")).unwrap();
    let pool = AudioPool::new(RENDER_SAMPLE_RATE);
    for (file, hz) in [(LOW, 400.0), (HIGH, 600.0)] {
        std::fs::write(folder.join(file), wav_file(&tone(hz, level), RENDER_SAMPLE_RATE)).unwrap();
        pool.read(AudioId::new(file), folder.join(file)).finished().unwrap();
    }
    pool
}

fn take(file: &str) -> AudioSource {
    AudioSource::new(file, 0, (TAKE_SECONDS * SECOND) as u64, RENDER_SAMPLE_RATE)
}

fn four_bars() -> Project {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: 4 }).unwrap();
    project
}

fn placed(project: &mut Project, track: TrackId, at: u64, length: u64, source: AudioSource) -> ClipId {
    let clip = project.add_clip(Clip::audio(length, source));
    project.place_clip(track, clip, at);
    clip
}

fn the_low_tone_then_the_high_one_trimmed_by_a_second() -> (Project, ClipId) {
    let mut project = four_bars();
    let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
    let low = placed(&mut project, vocals, 0, BAR, take(LOW));
    placed(&mut project, vocals, BAR, BAR, take(HIGH).trimmed(SECOND as u64));
    (project, low)
}

fn crossfaded(project: &mut Project, first: ClipId, seconds: f32) {
    project.apply(Command::CrossfadeClips { clip: first, frames: (seconds * SECOND as f32) as u64 }).unwrap();
}

fn rendered(project: &Project, pool: &AudioPool) -> Vec<f32> {
    render_to_the_end(project, &audio_regions(project, RENDER_SAMPLE_RATE, |id| pool.buffer(id))).frames.iter().map(|frame| frame.left).collect()
}

fn loudness_db(frames: &[f32]) -> f32 {
    let mean_square = frames.iter().map(|sample| sample * sample).sum::<f32>() / frames.len() as f32;
    10.0 * mean_square.log10()
}

#[test]
fn through_a_crossfade_of_two_different_sounds_the_loudness_stays_even() {
    let pool = two_tones_in_a_folder_of_their_own("two-sounds", 0.3);
    let (mut project, low) = the_low_tone_then_the_high_one_trimmed_by_a_second();
    crossfaded(&mut project, low, 1.0);

    let heard = rendered(&project, &pool);

    let steady = loudness_db(&heard[SECOND / 4..SECOND / 4 + TWENTY_MS]);
    let across_the_join = (BAR_FRAMES - SECOND)..(BAR_FRAMES + SECOND);
    for window in across_the_join.step_by(TWENTY_MS) {
        let loudness = loudness_db(&heard[window..window + TWENTY_MS]);
        assert!((loudness - steady).abs() < EVEN_WITHIN_DB, "{loudness:.2} dB at frame {window}, steady at {steady:.2} dB");
    }
    let half_way = loudness_db(&heard[BAR_FRAMES - TWENTY_MS / 2..BAR_FRAMES + TWENTY_MS / 2]);
    assert!((half_way - steady).abs() < EVEN_WITHIN_DB);
}

#[test]
fn both_sounds_are_heard_across_the_join_where_without_a_crossfade_one_stops_as_the_other_starts() {
    let pool = two_tones_in_a_folder_of_their_own("both-heard", 0.3);
    let (mut project, low) = the_low_tone_then_the_high_one_trimmed_by_a_second();
    let cut = rendered(&project, &pool);
    crossfaded(&mut project, low, 1.0);

    let heard = rendered(&project, &pool);

    let quarter_second = SECOND / 4;
    assert!(heard[BAR_FRAMES - quarter_second..BAR_FRAMES + quarter_second] != cut[BAR_FRAMES - quarter_second..BAR_FRAMES + quarter_second]);
    assert_eq!(heard[..BAR_FRAMES - SECOND / 2], cut[..BAR_FRAMES - SECOND / 2], "before the crossfade it is as it was");
    assert_eq!(heard[BAR_FRAMES + SECOND / 2..2 * BAR_FRAMES - SECOND / 10], cut[BAR_FRAMES + SECOND / 2..2 * BAR_FRAMES - SECOND / 10], "after it too");
}

fn the_low_tone_two_bars_long(project: &mut Project, track: TrackId) -> ClipId {
    placed(project, track, 0, 2 * BAR, take(LOW))
}

fn split_in_two_and_crossfaded_a_second(project: &mut Project, whole: ClipId) {
    project.apply(Command::SplitClip { clip: whole, bar: 2 }).unwrap();
    crossfaded(project, whole, 1.0);
}

#[test]
fn a_crossfade_between_a_splits_two_parts_neither_bumps_nor_dips() {
    let pool = two_tones_in_a_folder_of_their_own("split", 0.3);
    let mut project = four_bars();
    let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
    let whole = the_low_tone_two_bars_long(&mut project, vocals);
    let uncut = rendered(&project, &pool);
    split_in_two_and_crossfaded_a_second(&mut project, whole);

    let heard = rendered(&project, &pool);

    let worst = (BAR_FRAMES - SECOND..BAR_FRAMES + SECOND).map(|frame| (heard[frame] - uncut[frame]).abs()).fold(0.0, f32::max);
    assert!(worst < AS_IT_WAS_WITHIN, "the crossfade strays from the take by {worst}");
}

fn heard_after_a_seek(project: &Project, pool: &AudioPool, frame: u64) -> Vec<f32> {
    let regions = audio_regions(project, RENDER_SAMPLE_RATE, |id| pool.buffer(id));
    let (mut handle, mut processor) = create_engine(RENDER_SAMPLE_RATE);
    handle.load(Sequence::from_project_with_audio(project, RENDER_SAMPLE_RATE, &regions));
    handle.seek(frame);
    let mut render = |frames: usize| {
        let mut interleaved = vec![f32::NAN; frames * 2];
        processor.process(&mut interleaved, 2);
        interleaved.into_iter().step_by(2).collect::<Vec<f32>>()
    };
    render(SECOND / 10);
    handle.play();
    render(SECOND / 10);
    render(SECOND / 10)
}

#[test]
fn a_seek_into_the_middle_of_a_crossfade_hears_both_sounds_as_playing_through_does() {
    let pool = two_tones_in_a_folder_of_their_own("seek", 0.3);
    let (mut project, low) = the_low_tone_then_the_high_one_trimmed_by_a_second();
    crossfaded(&mut project, low, 1.0);
    let seek_to = BAR_FRAMES - SECOND / 4;

    let after_the_seek = heard_after_a_seek(&project, &pool, seek_to as u64);

    let heard_from = seek_to + SECOND / 10;
    let played_through = &rendered(&project, &pool)[heard_from..heard_from + SECOND / 10];
    assert!(loudness_db(played_through) > -20.0);
    let worst = after_the_seek.iter().zip(played_through).map(|(seeked, through)| (seeked - through).abs()).fold(0.0, f32::max);
    assert!(worst < AS_IT_WAS_WITHIN, "after the seek it strays from playing through by {worst}");
}

#[test]
fn crossfades_on_sixteen_tracks_at_once_are_all_heard_with_no_voice_taken_from_another() {
    let pool = two_tones_in_a_folder_of_their_own("many-tracks", 0.04);
    let mut project = four_bars();
    let tracks: Vec<TrackId> = (0..16).map(|n| project.add_track_of_kind(&format!("Take {n}"), TrackKind::Audio)).collect();
    let takes: Vec<ClipId> = tracks.iter().map(|track| the_low_tone_two_bars_long(&mut project, *track)).collect();
    let uncut = rendered(&project, &pool);
    for whole in takes {
        split_in_two_and_crossfaded_a_second(&mut project, whole);
    }

    let heard = rendered(&project, &pool);

    assert!(uncut[BAR_FRAMES + 30].abs() > 0.5, "the sixteen takes are loud enough together to miss one");
    let worst = (BAR_FRAMES - SECOND..BAR_FRAMES + SECOND).map(|frame| (heard[frame] - uncut[frame]).abs()).fold(0.0, f32::max);
    assert!(worst < 16.0 * AS_IT_WAS_WITHIN, "sixteen crossfades stray from the takes by {worst}");
}

