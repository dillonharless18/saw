use std::path::PathBuf;

use saw_core::{AudioSource, Clip, Command, Project, TimeSignature, TrackKind};
use saw_engine::{AudioId, AudioPool, RENDER_SAMPLE_RATE, Sequence, Stereo, audio_files, audio_regions, create_engine, render_to_the_end, wav_file};

const FILE_RATE: u32 = 44_100;
const TAKE: &str = "audio/click.wav";
const BAR: u64 = 3_840;
const FRAMES_A_TICK: u64 = 25;
const CLICK_AT_SECONDS: f64 = 0.5;
const SOURCE_START_SECONDS: f64 = 0.1;
const FILE_SECONDS: f64 = 1.0;
const CLICK: f32 = 0.9;
const WITHIN_FRAMES: u64 = 2;
const HEARD: f32 = 1e-4;

fn file_frames(seconds: f64) -> usize {
    (seconds * f64::from(FILE_RATE)) as usize
}

fn a_click_half_a_second_in() -> Vec<Stereo> {
    let mut frames = vec![Stereo::SILENCE; file_frames(FILE_SECONDS)];
    frames[file_frames(CLICK_AT_SECONDS)] = Stereo { left: CLICK, right: CLICK };
    frames
}

fn written_in_a_folder_of_its_own(test: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("audio_clips_in_sync-{test}.saw"));
    std::fs::create_dir_all(folder.join("audio")).unwrap();
    std::fs::write(folder.join(TAKE), wav_file(&a_click_half_a_second_in(), FILE_RATE)).unwrap();
    folder
}

fn a_take_from_bar_3() -> Project {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: 8 }).unwrap();
    let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
    let source = AudioSource {
        file: TAKE.to_string(),
        start_frame: file_frames(SOURCE_START_SECONDS) as u64,
        frames: (file_frames(FILE_SECONDS) - file_frames(SOURCE_START_SECONDS)) as u64,
        rate: FILE_RATE,
    };
    let take = project.add_clip(Clip::audio(2 * BAR, source));
    project.place_clip(vocals, take, 2 * BAR);
    project
}

fn loudest_frame(frames: &[Stereo]) -> u64 {
    let loudness = |frame: &Stereo| frame.left.abs().max(frame.right.abs());
    frames.iter().enumerate().max_by(|a, b| loudness(a.1).total_cmp(&loudness(b.1))).map(|(at, _)| at as u64).unwrap()
}

#[test]
fn a_44_1_khz_wav_in_a_48_khz_session_plays_in_time_from_its_bar() {
    let folder = written_in_a_folder_of_its_own("in-time");
    let project = a_take_from_bar_3();
    let pool = AudioPool::new(RENDER_SAMPLE_RATE);
    assert_eq!(audio_files(&project), vec![TAKE]);
    pool.read(AudioId::new(TAKE), folder.join(TAKE)).finished().unwrap();

    let regions = audio_regions(&project, RENDER_SAMPLE_RATE, |id| pool.buffer(id));
    let render = render_to_the_end(&project, &regions);

    let bar_3 = 2 * BAR * FRAMES_A_TICK;
    let click_after_the_source_start = ((CLICK_AT_SECONDS - SOURCE_START_SECONDS) * f64::from(RENDER_SAMPLE_RATE)) as u64;
    assert!(loudest_frame(&render.frames).abs_diff(bar_3 + click_after_the_source_start) <= WITHIN_FRAMES);
    assert!(render.frames[..bar_3 as usize].iter().all(|frame| frame.left.abs() < HEARD && frame.right.abs() < HEARD));
}

#[test]
fn an_audio_clip_moved_to_bar_6_plays_from_bar_6_and_is_silent_where_it_was() {
    let folder = written_in_a_folder_of_its_own("moved");
    let mut project = a_take_from_bar_3();
    let take = project.tracks()[0].placements[0].clip;
    project.apply(Command::MoveClip { clip: take, start_tick: 5 * BAR, to_track: None }).unwrap();
    let pool = AudioPool::new(RENDER_SAMPLE_RATE);
    pool.read(AudioId::new(TAKE), folder.join(TAKE)).finished().unwrap();

    let regions = audio_regions(&project, RENDER_SAMPLE_RATE, |id| pool.buffer(id));
    let render = render_to_the_end(&project, &regions);

    let bar_6 = 5 * BAR * FRAMES_A_TICK;
    let click_after_the_source_start = ((CLICK_AT_SECONDS - SOURCE_START_SECONDS) * f64::from(RENDER_SAMPLE_RATE)) as u64;
    assert!(loudest_frame(&render.frames).abs_diff(bar_6 + click_after_the_source_start) <= WITHIN_FRAMES);
    assert!(render.frames[..bar_6 as usize].iter().all(|frame| frame.left.abs() < HEARD && frame.right.abs() < HEARD));
}

const TONE: &str = "audio/tone.wav";
const TONE_SECONDS: usize = 6;
const EDGE_FADE_FRAMES: usize = (0.003 * RENDER_SAMPLE_RATE as f64) as usize;

fn a_rise_that_never_repeats() -> Vec<Stereo> {
    let frames = TONE_SECONDS * RENDER_SAMPLE_RATE as usize;
    (0..frames)
        .map(|frame| {
            let level = 0.1 + 0.8 * frame as f32 / frames as f32;
            Stereo { left: level, right: level }
        })
        .collect()
}

fn a_tone_over_bars_1_to_2(folder: &std::path::Path) -> (Project, AudioPool) {
    std::fs::write(folder.join(TONE), wav_file(&a_rise_that_never_repeats(), RENDER_SAMPLE_RATE)).unwrap();
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: 4 }).unwrap();
    let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
    let source = AudioSource { file: TONE.to_string(), start_frame: 0, frames: (TONE_SECONDS * RENDER_SAMPLE_RATE as usize) as u64, rate: RENDER_SAMPLE_RATE };
    let tone = project.add_clip(Clip::audio(2 * BAR, source));
    project.place_clip(vocals, tone, 0);
    let pool = AudioPool::new(RENDER_SAMPLE_RATE);
    pool.read(AudioId::new(TONE), folder.join(TONE)).finished().unwrap();
    (project, pool)
}

fn rendered(project: &Project, pool: &AudioPool) -> Vec<Stereo> {
    render_to_the_end(project, &audio_regions(project, RENDER_SAMPLE_RATE, |id| pool.buffer(id))).frames
}

#[test]
fn a_split_audio_clip_plays_its_file_on_from_the_cut_as_it_did_whole_fading_out_and_in_over_three_ms_at_the_cut() {
    let folder = written_in_a_folder_of_its_own("split");
    let (mut project, pool) = a_tone_over_bars_1_to_2(&folder);
    let whole = rendered(&project, &pool);
    let tone = project.tracks()[0].placements[0].clip;

    project.apply(Command::SplitClip { clip: tone, bar: 2 }).unwrap();
    let split = rendered(&project, &pool);

    let cut = (BAR * FRAMES_A_TICK) as usize;
    let around_the_cut = cut - EDGE_FADE_FRAMES..cut + EDGE_FADE_FRAMES;
    assert_eq!(split.len(), whole.len());
    let differs = (0..whole.len()).filter(|frame| split[*frame] != whole[*frame]).collect::<Vec<_>>();
    assert!(differs.iter().all(|frame| around_the_cut.contains(frame)), "differs outside the fades: {:?}", differs.iter().find(|frame| !around_the_cut.contains(frame)));
    let gain = |frame: usize| split[frame].left / whole[frame].left;
    let halfway = EDGE_FADE_FRAMES / 2;
    assert!(gain(cut) < HEARD && gain(cut - 1) < 2.0 / EDGE_FADE_FRAMES as f32, "silent at the cut");
    assert!((gain(cut - halfway) - 0.5).abs() < 0.02, "half way through the fade out: {}", gain(cut - halfway));
    assert!((gain(cut + halfway) - 0.5).abs() < 0.02, "half way through the fade in: {}", gain(cut + halfway));
    assert!(whole[cut].left > 0.3, "the whole clip is heard at the cut");
}

const PART_WAY_INTO_BAR_2: u64 = 30_000;
const A_TENTH_OF_A_SECOND: usize = RENDER_SAMPLE_RATE as usize / 10;
const PAST_THE_PLAY_FADE: usize = RENDER_SAMPLE_RATE as usize / 10;

fn heard_after_a_seek(project: &Project, pool: &AudioPool, frame: u64) -> Vec<Stereo> {
    let regions = audio_regions(project, RENDER_SAMPLE_RATE, |id| pool.buffer(id));
    let (mut handle, mut processor) = create_engine(RENDER_SAMPLE_RATE);
    handle.load(Sequence::from_project_with_audio(project, RENDER_SAMPLE_RATE, &regions));
    handle.seek(frame);
    let mut render = |frames: usize| {
        let mut interleaved = vec![f32::NAN; frames * 2];
        processor.process(&mut interleaved, 2);
        interleaved.chunks(2).map(|frame| Stereo { left: frame[0], right: frame[1] }).collect::<Vec<_>>()
    };
    render(A_TENTH_OF_A_SECOND);
    handle.play();
    render(PAST_THE_PLAY_FADE);
    render(A_TENTH_OF_A_SECOND)
}

#[test]
fn a_seek_into_a_clip_trimmed_to_start_at_bar_2_plays_the_sample_the_whole_clip_played_there() {
    let folder = written_in_a_folder_of_its_own("trimmed-seek");
    let (mut project, pool) = a_tone_over_bars_1_to_2(&folder);
    let seek_to = BAR * FRAMES_A_TICK + PART_WAY_INTO_BAR_2;
    let whole = heard_after_a_seek(&project, &pool, seek_to);
    let tone = project.tracks()[0].placements[0].clip;

    project.apply(Command::ResizeClip { clip: tone, start_tick: BAR, end_tick: 2 * BAR }).unwrap();
    let trimmed = heard_after_a_seek(&project, &pool, seek_to);

    assert!(whole[0].left > 0.3, "the whole clip is heard after the seek");
    assert_eq!(trimmed, whole);
}
