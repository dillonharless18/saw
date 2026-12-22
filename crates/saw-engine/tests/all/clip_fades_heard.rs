use std::f32::consts::FRAC_PI_2;
use std::path::PathBuf;

use saw_core::{AudioSource, Clip, ClipId, ClipPlacement, Command, Fades, Project, TimeSignature};
use saw_engine::{AudioId, AudioPool, RENDER_SAMPLE_RATE, Sequence, Stereo, audio_regions, create_engine, render_to_the_end, wav_file};

const RATE: usize = RENDER_SAMPLE_RATE as usize;
const SECOND: usize = RATE;
const BAR: u64 = 3_840;
const BAR_FRAMES: usize = 2 * SECOND;
const LEVEL: f32 = 0.3;
const TAKE: &str = "audio/steady.wav";
const TAKE_SECONDS: usize = 5;
const CLOSE: f32 = 1e-3;

fn a_steady_take_in_a_folder_of_its_own(test: &str) -> AudioPool {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("clip_fades_heard-{test}.saw"));
    std::fs::create_dir_all(folder.join("audio")).unwrap();
    std::fs::write(folder.join(TAKE), wav_file(&vec![Stereo { left: LEVEL, right: LEVEL }; TAKE_SECONDS * SECOND], RENDER_SAMPLE_RATE)).unwrap();
    let pool = AudioPool::new(RENDER_SAMPLE_RATE);
    pool.read(AudioId::new(TAKE), folder.join(TAKE)).finished().unwrap();
    pool
}

fn the_take_from_bar_1(length_ticks: u64, loop_ticks: u64) -> (Project, ClipId) {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: 8 }).unwrap();
    let vocals = project.add_track_of_kind("Vocals", saw_core::TrackKind::Audio);
    let take = project.add_clip(Clip::audio(length_ticks, AudioSource::new(TAKE, 0, (TAKE_SECONDS * SECOND) as u64, RENDER_SAMPLE_RATE)));
    project.place(vocals, ClipPlacement::at(take, 0).looping_over(loop_ticks));
    (project, take)
}

fn faded_a_second_each_way(project: &mut Project, take: ClipId) {
    let a_second = SECOND as u64;
    project.apply(Command::FadeClip { clip: take, fades: Fades { in_frames: a_second, out_frames: a_second } }).unwrap();
}

fn rendered(project: &Project, pool: &AudioPool) -> Vec<f32> {
    render_to_the_end(project, &audio_regions(project, RENDER_SAMPLE_RATE, |id| pool.buffer(id))).frames.iter().map(|frame| frame.left).collect()
}

fn equal_power(risen: f32) -> f32 {
    (risen * FRAC_PI_2).sin()
}

fn assert_near(heard: f32, expected: f32, what: &str) {
    assert!((heard - expected).abs() < CLOSE, "{what}: heard {heard}, expected {expected}");
}

#[test]
fn a_clip_with_a_one_second_fade_in_and_out_rises_and_falls_along_a_quarter_sine() {
    let pool = a_steady_take_in_a_folder_of_its_own("rise-and-fall");
    let (mut project, take) = the_take_from_bar_1(2 * BAR, 0);
    let unfaded = rendered(&project, &pool);
    faded_a_second_each_way(&mut project, take);

    let heard = rendered(&project, &pool);

    let clip_end = 2 * BAR_FRAMES;
    let steady = unfaded[SECOND + SECOND / 2];
    assert!(steady > 0.1);
    for quarter in 1..4 {
        let into = quarter * SECOND / 4;
        let risen = into as f32 / SECOND as f32;
        assert_near(heard[into], steady * equal_power(risen), &format!("{quarter} quarters into the fade in"));
        assert_near(heard[clip_end - into], steady * equal_power(risen), &format!("{quarter} quarters from the end of the fade out"));
    }
    assert_eq!(heard[SECOND..clip_end - SECOND], unfaded[SECOND..clip_end - SECOND], "between the fades it is as it was");
    assert!(heard[1..SECOND].windows(2).all(|pair| pair[0] <= pair[1]), "it only rises through the fade in");
    assert!(heard[clip_end - SECOND..clip_end].windows(2).all(|pair| pair[0] >= pair[1]), "it only falls through the fade out");
}

fn heard_after_a_seek(project: &Project, pool: &AudioPool, frame: u64) -> f32 {
    let regions = audio_regions(project, RENDER_SAMPLE_RATE, |id| pool.buffer(id));
    let (mut handle, mut processor) = create_engine(RENDER_SAMPLE_RATE);
    handle.load(Sequence::from_project_with_audio(project, RENDER_SAMPLE_RATE, &regions));
    handle.seek(frame);
    let mut render = |frames: usize| {
        let mut interleaved = vec![f32::NAN; frames * 2];
        processor.process(&mut interleaved, 2);
        interleaved[0]
    };
    render(SECOND / 10);
    handle.play();
    render(SECOND / 10);
    render(SECOND / 10)
}

#[test]
fn a_seek_part_way_into_a_fade_in_plays_at_the_level_the_fade_has_there() {
    let pool = a_steady_take_in_a_folder_of_its_own("seek-into-the-fade");
    let (mut project, take) = the_take_from_bar_1(2 * BAR, 0);
    let seek_to = SECOND / 2;
    let unfaded = heard_after_a_seek(&project, &pool, seek_to as u64);
    faded_a_second_each_way(&mut project, take);

    let faded = heard_after_a_seek(&project, &pool, seek_to as u64);

    let heard_at = seek_to + SECOND / 10;
    assert!(unfaded > 0.1);
    assert_near(faded, unfaded * equal_power(heard_at as f32 / SECOND as f32), "six tenths into the fade in");
}

#[test]
fn a_looped_clip_fades_in_at_the_very_start_and_out_at_the_very_end_and_not_at_its_seams() {
    let pool = a_steady_take_in_a_folder_of_its_own("loop");
    let (mut project, take) = the_take_from_bar_1(BAR, 4 * BAR);
    let unfaded = rendered(&project, &pool);
    faded_a_second_each_way(&mut project, take);

    let heard = rendered(&project, &pool);

    let loop_end = 4 * BAR_FRAMES;
    let steady = unfaded[BAR_FRAMES / 2];
    assert_near(heard[SECOND / 2], steady * equal_power(0.5), "half way into the first fade in");
    assert_near(heard[loop_end - SECOND / 2], steady * equal_power(0.5), "half way through the last fade out");
    assert_eq!(heard[SECOND..loop_end - SECOND], unfaded[SECOND..loop_end - SECOND], "no fade at the seams between repeats");
    for seam in 1..4 {
        assert_near(heard[seam * BAR_FRAMES], steady, &format!("seam {seam}"));
    }
}
