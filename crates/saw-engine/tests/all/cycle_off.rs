use saw_core::{Clip, Command, Note, PPQ, Project, TimeSignature};
use saw_engine::{AudioProcessor, AudioRegion, Cycling, EngineHandle, SampleBuffer, Sequence, Stereo, create_engine};

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const TEMPO_BPM: f64 = 120.0;
const A4: u8 = 69;
const BAR: u64 = 4 * PPQ;
const BAR_FRAMES: usize = 2 * SAMPLE_RATE as usize;
const PROJECT_BARS: u64 = 4;
const PROJECT_END_FRAME: usize = PROJECT_BARS as usize * BAR_FRAMES;
const CYCLE_END_FRAME: usize = 2 * BAR_FRAMES;
const IN_BAR_3: u64 = CYCLE_END_FRAME as u64 + 10_000;
const PAST_THE_PROJECTS_END: u64 = 500_000;
const BLOCK: usize = 512;
const LONGER_THAN_ANY_FADE: usize = SAMPLE_RATE as usize / 10;
const LONGEST_EDGE_FADE: usize = SAMPLE_RATE as usize / 200;
const A_TENTH_OF_A_SECOND: usize = SAMPLE_RATE as usize / 10;
const BAR_1_BEAT_3: u64 = BAR_FRAMES as u64 / 2;
const RAMP_FROM: f32 = 0.125;
const EACH_FRAME_APART: f32 = 1e-6;

fn cycling_bars_1_and_2_of_4() -> Project {
    let mut project = Project::new(TEMPO_BPM, TimeSignature::new(4, 4));
    project.set_loop(0, 2 * BAR);
    project
}

fn a_note_in_bar_3_held_to_the_end() -> Project {
    let mut project = cycling_bars_1_and_2_of_4();
    let clip = project.add_clip(Clip::midi(2 * BAR, vec![Note::new(A4, 0, 2 * BAR, 100)]));
    let track = project.add_track("Synth");
    project.place_clip(track, clip, 2 * BAR);
    project
}

fn with_the_cycle_off(project: &Project, regions: &[AudioRegion]) -> Sequence {
    Sequence::from_project_cycling(project, SAMPLE_RATE, regions, Cycling::Off)
}

fn engine_with(sequence: Sequence) -> (EngineHandle, AudioProcessor) {
    let (mut handle, processor) = create_engine(SAMPLE_RATE);
    handle.load(sequence);
    (handle, processor)
}

fn bar_3s_held_note_with_the_cycle_off() -> (EngineHandle, AudioProcessor) {
    engine_with(with_the_cycle_off(&a_note_in_bar_3_held_to_the_end(), &[]))
}

fn nothing_with_the_cycle_off() -> (EngineHandle, AudioProcessor) {
    engine_with(with_the_cycle_off(&cycling_bars_1_and_2_of_4(), &[]))
}

fn render(processor: &mut AudioProcessor, frames: usize) -> Vec<Stereo> {
    let mut stereo = Vec::with_capacity(frames);
    let mut left_to_render = frames;
    while left_to_render > 0 {
        let block = left_to_render.min(BLOCK);
        let mut interleaved = vec![f32::NAN; block * CHANNELS];
        processor.process(&mut interleaved, CHANNELS);
        stereo.extend(interleaved.chunks(CHANNELS).map(|frame| Stereo { left: frame[0], right: frame[1] }));
        left_to_render -= block;
    }
    stereo
}

fn is_silent(heard: &[Stereo]) -> bool {
    heard.iter().all(|frame| *frame == Stereo::SILENCE)
}

fn sounds(heard: &[Stereo]) -> bool {
    !is_silent(heard)
}

#[test]
fn the_test_project_is_four_bars_of_two_seconds_cycling_the_first_two() {
    let project = cycling_bars_1_and_2_of_4();
    assert_eq!(project.length_ticks(), PROJECT_BARS * BAR);
    assert_eq!(project.frame_at_tick(project.length_ticks(), SAMPLE_RATE) as usize, PROJECT_END_FRAME);
    assert_eq!(project.loop_range(), (0, 2 * BAR));
}

#[test]
fn with_the_cycle_off_playback_runs_past_the_cycles_end_to_the_projects_end_then_stops_back_where_it_started() {
    for (cue, home) in [(Some(BAR_1_BEAT_3), BAR_1_BEAT_3), (None, 0)] {
        let (mut handle, mut processor) = bar_3s_held_note_with_the_cycle_off();
        if let Some(cue) = cue {
            handle.seek(cue);
        }
        handle.play();
        let to_just_before_the_end = PROJECT_END_FRAME - home as usize - BLOCK;

        let heard = render(&mut processor, to_just_before_the_end);
        assert!(handle.is_playing(), "cue {cue:?}: still playing just before the end");
        assert!(handle.playhead_frame() > CYCLE_END_FRAME as u64, "cue {cue:?}: past the cycle's end");
        assert!(sounds(&heard[CYCLE_END_FRAME - home as usize..]), "cue {cue:?}: bar 3's note is heard");

        render(&mut processor, BLOCK + LONGER_THAN_ANY_FADE);
        let after = render(&mut processor, BLOCK);

        assert!(!handle.is_playing(), "cue {cue:?}: reads stopped");
        assert_eq!(handle.playhead_frame(), home, "cue {cue:?}: back where play started");
        assert!(is_silent(&after), "cue {cue:?}: the note held at the end is released there");
    }
}

#[test]
fn with_the_cycle_off_the_stop_at_the_end_is_published_in_the_block_that_reaches_it() {
    let (mut handle, mut processor) = bar_3s_held_note_with_the_cycle_off();
    handle.play();
    render(&mut processor, PROJECT_END_FRAME - BLOCK);
    assert!(handle.is_playing());

    render(&mut processor, BLOCK);

    assert!(!handle.is_playing());
}

#[test]
fn with_the_cycle_off_a_seek_past_the_cycles_end_lands_there_and_one_at_or_past_the_projects_end_lands_at_the_start() {
    let (mut handle, mut processor) = nothing_with_the_cycle_off();

    for (seek, lands) in [(IN_BAR_3, IN_BAR_3), (PROJECT_END_FRAME as u64, 0), (PAST_THE_PROJECTS_END, 0), (IN_BAR_3 + 1, IN_BAR_3 + 1)] {
        handle.seek(seek);
        render(&mut processor, BLOCK);
        assert_eq!(handle.playhead_frame(), lands, "seek to {seek}");
    }
}

#[test]
fn with_the_cycle_off_play_from_a_seek_past_the_cycles_end_runs_on_from_there() {
    let (mut handle, mut processor) = nothing_with_the_cycle_off();
    handle.seek(IN_BAR_3);
    handle.play();

    render(&mut processor, BAR_FRAMES);

    assert!(handle.is_playing());
    assert_eq!(handle.playhead_frame(), IN_BAR_3 + BAR_FRAMES as u64);
}

fn every_frame_different(frames: usize) -> SampleBuffer {
    SampleBuffer::new(
        (0..frames)
            .map(|index| {
                let left = RAMP_FROM + index as f32 * EACH_FRAME_APART;
                Stereo { left, right: -left / 2.0 }
            })
            .collect::<Vec<Stereo>>(),
    )
}

#[test]
fn with_the_cycle_off_a_sample_region_plays_on_through_the_cycles_end() {
    let mut project = cycling_bars_1_and_2_of_4();
    let track = project.add_track("Audio");
    let audio = every_frame_different(PROJECT_END_FRAME);
    let region = AudioRegion {
        track,
        start_tick: 0,
        end_tick: PROJECT_BARS * BAR,
        buffer: audio.clone(),
        source_start: 0,
        source_frames: PROJECT_END_FRAME,
        repeat: false,
        fades: saw_engine::RegionFades::NONE,
    };
    let (mut handle, mut processor) = engine_with(with_the_cycle_off(&project, &[region]));
    handle.play();
    render(&mut processor, CYCLE_END_FRAME - LONGEST_EDGE_FADE);

    let across_the_cycles_end = render(&mut processor, 2 * LONGEST_EDGE_FADE + A_TENTH_OF_A_SECOND);

    let from = CYCLE_END_FRAME - LONGEST_EDGE_FADE;
    assert_eq!(across_the_cycles_end[..], audio.frames()[from..from + across_the_cycles_end.len()]);
}

#[test]
fn after_the_engine_stops_by_itself_at_the_end_one_toggle_plays_again() {
    let (mut handle, mut processor) = bar_3s_held_note_with_the_cycle_off();
    handle.toggle();
    render(&mut processor, PROJECT_END_FRAME + LONGER_THAN_ANY_FADE);
    assert!(!handle.is_playing());

    handle.toggle();
    render(&mut processor, BLOCK);

    assert!(handle.is_playing(), "one toggle plays again");
    assert_eq!(handle.playhead_frame(), BLOCK as u64);

    handle.toggle();
    render(&mut processor, BLOCK);

    assert!(!handle.is_playing(), "and the next one stops");
}

#[test]
fn two_toggles_before_the_audio_thread_runs_play_and_then_stop() {
    let (mut handle, mut processor) = bar_3s_held_note_with_the_cycle_off();
    handle.toggle();
    handle.toggle();

    render(&mut processor, BLOCK);

    assert!(!handle.is_playing());
}

#[test]
fn play_sent_in_the_fade_after_the_end_plays_from_where_stop_returns_to() {
    let (mut handle, mut processor) = bar_3s_held_note_with_the_cycle_off();
    handle.seek(BAR_1_BEAT_3);
    handle.play();
    render(&mut processor, PROJECT_END_FRAME - BAR_1_BEAT_3 as usize);
    assert!(!handle.is_playing());

    handle.play();
    render(&mut processor, BLOCK);

    assert!(handle.is_playing());
    assert_eq!(handle.playhead_frame(), BAR_1_BEAT_3 + BLOCK as u64);
}

#[test]
fn an_end_reached_by_an_earlier_play_leaves_toggle_stopping_the_play_after_it() {
    let (mut handle, mut processor) = bar_3s_held_note_with_the_cycle_off();
    handle.play();
    render(&mut processor, PROJECT_END_FRAME);
    assert!(!handle.is_playing());
    handle.stop();
    handle.play();
    render(&mut processor, BLOCK);
    assert!(handle.is_playing());

    handle.toggle();
    render(&mut processor, BLOCK);

    assert!(!handle.is_playing());
}

#[test]
fn a_project_shortened_to_before_the_playhead_while_playing_stops_there_and_one_toggle_plays_again() {
    let mut project = a_note_in_bar_3_held_to_the_end();
    let (mut handle, mut processor) = engine_with(with_the_cycle_off(&project, &[]));
    handle.toggle();
    render(&mut processor, CYCLE_END_FRAME + BAR_FRAMES / 2);
    assert!(handle.is_playing());

    project.apply(Command::SetLength { bars: 2 }).expect("two bars is a valid length");
    handle.load(with_the_cycle_off(&project, &[]));
    render(&mut processor, BLOCK);
    assert!(!handle.is_playing(), "stops at once");

    render(&mut processor, LONGER_THAN_ANY_FADE);
    handle.toggle();
    render(&mut processor, BLOCK);

    assert!(handle.is_playing());
    assert_eq!(handle.playhead_frame(), BLOCK as u64);
}

#[test]
fn with_the_cycle_on_a_sequence_is_the_one_built_as_before() {
    let project = a_note_in_bar_3_held_to_the_end();

    assert_eq!(
        Sequence::from_project_cycling(&project, SAMPLE_RATE, &[], Cycling::On),
        Sequence::from_project(&project, SAMPLE_RATE)
    );
    assert_ne!(with_the_cycle_off(&project, &[]), Sequence::from_project(&project, SAMPLE_RATE));
}

#[test]
fn a_project_with_its_cycle_turned_off_is_played_with_the_cycle_off() {
    let mut project = a_note_in_bar_3_held_to_the_end();
    project.apply(Command::SetCycling { cycling: Cycling::Off }).expect("the cycle can be turned off");

    assert_eq!(Sequence::from_project(&project, SAMPLE_RATE), with_the_cycle_off(&project, &[]));
}

#[test]
fn with_the_cycle_on_playback_still_wraps_at_the_cycles_end() {
    let project = a_note_in_bar_3_held_to_the_end();
    let (mut handle, mut processor) = engine_with(Sequence::from_project_cycling(&project, SAMPLE_RATE, &[], Cycling::On));
    handle.play();

    let heard = render(&mut processor, PROJECT_END_FRAME + LONGER_THAN_ANY_FADE);

    assert!(handle.is_playing());
    assert!(is_silent(&heard), "bar 3's note is never reached");
    assert_eq!(handle.playhead_frame(), (PROJECT_END_FRAME + LONGER_THAN_ANY_FADE - 2 * CYCLE_END_FRAME) as u64);
}
