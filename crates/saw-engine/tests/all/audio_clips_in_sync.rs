use std::path::{Path, PathBuf};

use saw_core::{AudioSource, Clip, ClipPlacement, Command, Project, TimeSignature, TrackId, TrackKind};
use saw_engine::{AudioId, AudioPool, EDGE_FADE_SECONDS, RENDER_SAMPLE_RATE, Render, Sequence, Stereo, audio_files, audio_regions, create_engine, render_stem, render_to_the_end, wav_file};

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
        trimmed_frames: 0,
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
const EDGE_FADE_FRAMES: usize = (EDGE_FADE_SECONDS * RENDER_SAMPLE_RATE as f32) as usize;

fn a_rise_that_never_repeats() -> Vec<Stereo> {
    let frames = TONE_SECONDS * RENDER_SAMPLE_RATE as usize;
    (0..frames)
        .map(|frame| {
            let level = 0.1 + 0.8 * frame as f32 / frames as f32;
            Stereo { left: level, right: level }
        })
        .collect()
}

fn a_tone_over_bars_1_to_2(folder: &Path) -> (Project, AudioPool) {
    std::fs::write(folder.join(TONE), wav_file(&a_rise_that_never_repeats(), RENDER_SAMPLE_RATE)).unwrap();
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: 4 }).unwrap();
    let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
    let source = AudioSource { file: TONE.to_string(), start_frame: 0, frames: (TONE_SECONDS * RENDER_SAMPLE_RATE as usize) as u64, rate: RENDER_SAMPLE_RATE, trimmed_frames: 0 };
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

const BAR_FRAMES: usize = (BAR * FRAMES_A_TICK) as usize;
const LEVEL: f32 = 0.3;
const LOOP_FILE_SECONDS: usize = 3;
const LOOP_TAKE: &str = "audio/loop.wav";
const ONE_BAR_LOOPED_TO_BAR_8: u64 = 8 * BAR;

fn a_take_of(folder: &Path, frames: &[Stereo]) -> AudioPool {
    std::fs::write(folder.join(LOOP_TAKE), wav_file(frames, RENDER_SAMPLE_RATE)).unwrap();
    let pool = AudioPool::new(RENDER_SAMPLE_RATE);
    pool.read(AudioId::new(LOOP_TAKE), folder.join(LOOP_TAKE)).finished().unwrap();
    pool
}

fn one_bar_of_the_take_from_bar_1(frames: usize, loop_ticks: u64) -> Project {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: 8 }).unwrap();
    let loops = project.add_track_of_kind("Loops", TrackKind::Audio);
    let source = AudioSource { file: LOOP_TAKE.to_string(), start_frame: 0, frames: frames as u64, rate: RENDER_SAMPLE_RATE, trimmed_frames: 0 };
    let take = project.add_clip(Clip::audio(BAR, source));
    project.place(loops, ClipPlacement::at(take, 0).looping_over(loop_ticks));
    project
}

fn a_steady_level() -> Vec<Stereo> {
    vec![Stereo { left: LEVEL, right: LEVEL }; LOOP_FILE_SECONDS * RENDER_SAMPLE_RATE as usize]
}

fn a_click_half_a_second_into_a_long_take() -> Vec<Stereo> {
    let mut frames = vec![Stereo::SILENCE; LOOP_FILE_SECONDS * RENDER_SAMPLE_RATE as usize];
    frames[RENDER_SAMPLE_RATE as usize / 2] = Stereo { left: CLICK, right: CLICK };
    frames
}

#[test]
fn a_one_bar_audio_loop_to_bar_8_plays_its_bar_eight_times() {
    let folder = written_in_a_folder_of_its_own("loop-eight-times");
    let take = a_click_half_a_second_into_a_long_take();
    let pool = a_take_of(&folder, &take);
    let project = one_bar_of_the_take_from_bar_1(take.len(), ONE_BAR_LOOPED_TO_BAR_8);

    let heard = rendered(&project, &pool);

    let clicks: Vec<usize> = (0..heard.len()).filter(|frame| heard[*frame].left > CLICK / 2.0).collect();
    let each_bar_half_a_second_in: Vec<usize> = (0..8).map(|bar| bar * BAR_FRAMES + RENDER_SAMPLE_RATE as usize / 2).collect();
    assert_eq!(clicks, each_bar_half_a_second_in);
}

#[test]
fn a_one_bar_audio_loop_to_bar_8_has_no_dip_at_any_seam_between_its_repeats() {
    let folder = written_in_a_folder_of_its_own("loop-no-dip");
    let take = a_steady_level();
    let pool = a_take_of(&folder, &take);
    let project = one_bar_of_the_take_from_bar_1(take.len(), ONE_BAR_LOOPED_TO_BAR_8);

    let heard = rendered(&project, &pool);

    let steady = heard[BAR_FRAMES / 2].left;
    let between_the_first_fade_in_and_the_last_fade_out = EDGE_FADE_FRAMES..8 * BAR_FRAMES - EDGE_FADE_FRAMES;
    assert!(steady > 0.1);
    let dips: Vec<usize> = between_the_first_fade_in_and_the_last_fade_out.filter(|frame| (heard[*frame].left - steady).abs() > 1e-6).collect();
    assert_eq!(dips, Vec::<usize>::new());
    assert!(heard[8 * BAR_FRAMES - 1].left < steady / 10.0, "the loop's last repeat fades out at its end");
}

#[test]
fn a_seek_into_the_third_time_through_an_audio_loop_plays_the_file_from_as_far_into_its_bar() {
    let folder = written_in_a_folder_of_its_own("loop-seek");
    let take = a_rise_that_never_repeats();
    let pool = a_take_of(&folder, &take);
    let looped = one_bar_of_the_take_from_bar_1(take.len(), ONE_BAR_LOOPED_TO_BAR_8);
    let once = one_bar_of_the_take_from_bar_1(take.len(), 0);

    let in_the_third_time_through = heard_after_a_seek(&looped, &pool, 2 * BAR_FRAMES as u64 + PART_WAY_INTO_BAR_2);
    let in_the_first = heard_after_a_seek(&once, &pool, PART_WAY_INTO_BAR_2);

    assert!(in_the_first[0].left > 0.1, "the take is heard after the seek");
    assert_eq!(in_the_third_time_through, in_the_first);
}

#[test]
fn the_cycle_wrapping_back_into_an_audio_loops_second_time_through_plays_its_second_bar() {
    const CYCLE_START: u64 = 3 * BAR;
    const CYCLE_END: u64 = 5 * BAR;
    let folder = written_in_a_folder_of_its_own("loop-cycle");
    let take = a_rise_that_never_repeats();
    let pool = a_take_of(&folder, &take);
    let mut looped = one_bar_of_the_take_from_bar_1(take.len(), 0);
    let clip = looped.tracks()[0].placements[0].clip;
    looped.apply(Command::ResizeClip { clip, start_tick: 0, end_tick: 2 * BAR }).unwrap();
    looped.apply(Command::LoopClip { clip, end_tick: ONE_BAR_LOOPED_TO_BAR_8 }).unwrap();
    looped.apply(Command::SetLoop { start_tick: CYCLE_START, end_tick: CYCLE_END }).unwrap();
    let mut once = looped.clone();
    once.apply(Command::LoopClip { clip, end_tick: 2 * BAR }).unwrap();

    let regions = audio_regions(&looped, RENDER_SAMPLE_RATE, |id| pool.buffer(id));
    let (mut handle, mut processor) = create_engine(RENDER_SAMPLE_RATE);
    handle.load(Sequence::from_project_with_audio(&looped, RENDER_SAMPLE_RATE, &regions));
    handle.seek(CYCLE_START * FRAMES_A_TICK);
    handle.play();
    let mut interleaved = vec![f32::NAN; 2 * 2 * 2 * BAR_FRAMES];
    processor.process(&mut interleaved, 2);
    let cycled: Vec<f32> = interleaved.chunks(2).map(|frame| frame[0]).collect();
    let whole_once = rendered(&once, &pool);

    let into_a_cycle = A_TENTH_OF_A_SECOND..BAR_FRAMES / 2;
    let after_the_wrap = |frame: usize| cycled[2 * BAR_FRAMES + frame];
    let the_clips_second_bar = |frame: usize| whole_once[BAR_FRAMES + frame].left;
    assert!(the_clips_second_bar(into_a_cycle.start) > 0.1);
    let differs: Vec<usize> = into_a_cycle.filter(|frame| (after_the_wrap(*frame) - the_clips_second_bar(*frame)).abs() > 1e-6).collect();
    assert_eq!(differs, Vec::<usize>::new());
}

const QUARTER: u64 = BAR / 4;
const QUARTER_FRAMES: usize = (QUARTER * FRAMES_A_TICK) as usize;
const CD_TAKE: &str = "audio/cd take.wav";
const CD_TAKE_SECONDS: f64 = 3.0;
const TRIMMED_AWAY_CLICK_SECONDS: f64 = 0.1;
const KEPT_CLICK_SECONDS: f64 = 0.75;
const TRIMMED_BY: u64 = QUARTER;
const BEAT_SECONDS: f64 = 0.5;
const PASS_FRAMES: usize = 3 * QUARTER_FRAMES;
const AT_THE_CD_TAKES_EDGES: f32 = 1e-3;
const TEN_WHOLE_PASSES_OF_THREE_BEATS_AND_ONE_OF_A_BEAT: usize = 11;

fn a_cd_take(folder: &Path, frames: &[Stereo]) -> AudioPool {
    std::fs::write(folder.join(CD_TAKE), wav_file(frames, FILE_RATE)).unwrap();
    let pool = AudioPool::new(RENDER_SAMPLE_RATE);
    pool.read(AudioId::new(CD_TAKE), folder.join(CD_TAKE)).finished().unwrap();
    pool
}

fn a_cd_take_trimmed_by_a_beat_and_looped_to_bar_8(frames: usize) -> (Project, TrackId) {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: 8 }).unwrap();
    let loops = project.add_track_of_kind("Loops", TrackKind::Audio);
    let source = AudioSource { file: CD_TAKE.to_string(), start_frame: 0, frames: frames as u64, rate: FILE_RATE, trimmed_frames: 0 };
    let take = project.add_clip(Clip::audio(BAR, source));
    project.place_clip(loops, take, 0);
    project.apply(Command::ResizeClip { clip: take, start_tick: TRIMMED_BY, end_tick: BAR }).unwrap();
    project.apply(Command::LoopClip { clip: take, end_tick: ONE_BAR_LOOPED_TO_BAR_8 }).unwrap();
    (project, loops)
}

fn stem_of(project: &Project, track: TrackId, pool: &AudioPool) -> Render {
    render_stem(project, track, &audio_regions(project, RENDER_SAMPLE_RATE, |id| pool.buffer(id)))
}

fn passes_until_bar_8() -> impl Iterator<Item = usize> {
    (0..).map(|pass| QUARTER_FRAMES + pass * PASS_FRAMES).take_while(|start| *start < BAR_FRAMES * 8)
}

#[test]
fn a_44_1_khz_take_trimmed_and_looped_to_bar_8_renders_in_its_48_khz_stem_with_each_pass_in_place() {
    let folder = written_in_a_folder_of_its_own("cd-take-passes");
    let mut take = vec![Stereo::SILENCE; (CD_TAKE_SECONDS * f64::from(FILE_RATE)) as usize];
    for seconds in [TRIMMED_AWAY_CLICK_SECONDS, KEPT_CLICK_SECONDS] {
        take[(seconds * f64::from(FILE_RATE)) as usize] = Stereo { left: CLICK, right: CLICK };
    }
    let pool = a_cd_take(&folder, &take);
    let (project, loops) = a_cd_take_trimmed_by_a_beat_and_looped_to_bar_8(take.len());

    let stem = stem_of(&project, loops, &pool);

    assert_eq!(stem.sample_rate, 48_000);
    let into_each_pass = ((KEPT_CLICK_SECONDS - BEAT_SECONDS) * f64::from(RENDER_SAMPLE_RATE)) as usize;
    let clicks_heard: Vec<usize> = (0..stem.frames.len()).filter(|frame| stem.frames[*frame].left > CLICK / 2.0).collect();
    let passes: Vec<usize> = passes_until_bar_8().collect();
    assert_eq!(passes.len(), TEN_WHOLE_PASSES_OF_THREE_BEATS_AND_ONE_OF_A_BEAT);
    let mut passes_with_a_click = 0;
    for (pass, start) in passes.iter().enumerate() {
        let in_this_pass: Vec<usize> = clicks_heard.iter().copied().filter(|frame| (*start..start + PASS_FRAMES).contains(frame)).collect();
        assert!(in_this_pass.iter().all(|frame| frame.abs_diff(start + into_each_pass) <= WITHIN_FRAMES as usize), "pass {pass}: {in_this_pass:?}");
        passes_with_a_click += usize::from(!in_this_pass.is_empty());
    }
    assert_eq!(passes_with_a_click, passes.len());
    assert!(clicks_heard.iter().all(|frame| *frame >= passes[0]), "nothing is heard before the trimmed start");
}

#[test]
fn a_44_1_khz_take_trimmed_and_looped_to_bar_8_has_no_dip_at_any_seam_in_its_stem() {
    let folder = written_in_a_folder_of_its_own("cd-take-seams");
    let take = vec![Stereo { left: LEVEL, right: LEVEL }; (CD_TAKE_SECONDS * f64::from(FILE_RATE)) as usize];
    let pool = a_cd_take(&folder, &take);
    let (project, loops) = a_cd_take_trimmed_by_a_beat_and_looped_to_bar_8(take.len());

    let stem = stem_of(&project, loops, &pool).frames;

    let first = passes_until_bar_8().next().unwrap();
    let from_the_first_fade_in_to_the_last_fade_out = first + EDGE_FADE_FRAMES..8 * BAR_FRAMES - EDGE_FADE_FRAMES;
    let steady = stem[first + PASS_FRAMES / 2].left;
    assert!(steady > 0.1);
    let dips: Vec<usize> = from_the_first_fade_in_to_the_last_fade_out.filter(|frame| (stem[*frame].left - steady).abs() > AT_THE_CD_TAKES_EDGES).collect();
    assert_eq!(dips, Vec::<usize>::new());
    assert!(stem[8 * BAR_FRAMES - 1].left < steady / 10.0, "the last pass fades out at bar 8");
}

const SLOWER_BPM: f64 = 90.0;

fn the_tone_trimmed_to_start_at_bar_2(folder: &Path) -> (Project, AudioPool) {
    let (mut project, pool) = a_tone_over_bars_1_to_2(folder);
    let tone = project.tracks()[0].placements[0].clip;
    project.apply(Command::ResizeClip { clip: tone, start_tick: BAR, end_tick: 2 * BAR }).unwrap();
    (project, pool)
}

fn a_seek_part_way_into_bar_2(project: &Project) -> u64 {
    project.frame_at_tick(BAR, RENDER_SAMPLE_RATE) + PART_WAY_INTO_BAR_2
}

#[test]
fn a_clip_trimmed_to_start_at_bar_2_plays_from_the_same_place_in_its_file_at_a_slower_tempo() {
    let folder = written_in_a_folder_of_its_own("trimmed-slower");
    let (mut project, pool) = the_tone_trimmed_to_start_at_bar_2(&folder);
    let at_120 = heard_after_a_seek(&project, &pool, a_seek_part_way_into_bar_2(&project));

    project.apply(Command::SetTempo { bpm: SLOWER_BPM }).unwrap();
    let at_90 = heard_after_a_seek(&project, &pool, a_seek_part_way_into_bar_2(&project));

    assert!(at_120[0].left > 0.3, "the trimmed clip is heard after the seek");
    assert!(at_90 == at_120, "at 90 bpm it first differs at frame {:?}", at_90.iter().zip(&at_120).position(|(slower, at_first)| slower != at_first));
}

#[test]
fn a_clip_trimmed_to_start_at_bar_2_reads_on_with_no_jump_and_no_fade_through_a_load_at_a_slower_tempo() {
    let folder = written_in_a_folder_of_its_own("trimmed-tempo-load");
    let (mut project, pool) = the_tone_trimmed_to_start_at_bar_2(&folder);
    let regions = audio_regions(&project, RENDER_SAMPLE_RATE, |id| pool.buffer(id));
    let (mut handle, mut processor) = create_engine(RENDER_SAMPLE_RATE);
    handle.load(Sequence::from_project_with_audio(&project, RENDER_SAMPLE_RATE, &regions));
    handle.seek(a_seek_part_way_into_bar_2(&project));
    let mut render = |frames: usize| {
        let mut interleaved = vec![f32::NAN; frames * 2];
        processor.process(&mut interleaved, 2);
        interleaved.chunks(2).map(|frame| Stereo { left: frame[0], right: frame[1] }).collect::<Vec<_>>()
    };
    handle.play();
    let before = render(PAST_THE_PLAY_FADE);

    project.apply(Command::SetTempo { bpm: SLOWER_BPM }).unwrap();
    let regions = audio_regions(&project, RENDER_SAMPLE_RATE, |id| pool.buffer(id));
    handle.load(Sequence::from_project_with_audio(&project, RENDER_SAMPLE_RATE, &regions));
    let after = render(A_TENTH_OF_A_SECOND);

    let rise_a_frame = before[before.len() - 1].left - before[before.len() - 2].left;
    let steps: Vec<f32> = std::iter::once(after[0].left - before[before.len() - 1].left).chain(after.windows(2).map(|w| w[1].left - w[0].left)).collect();
    assert!(rise_a_frame > 0.0);
    assert!(steps.iter().all(|step| (step - rise_a_frame).abs() < rise_a_frame), "a jump or a fade at the load: {:?}", steps.iter().find(|step| (*step - rise_a_frame).abs() >= rise_a_frame));
}
