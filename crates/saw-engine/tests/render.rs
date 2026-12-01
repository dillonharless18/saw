use saw_core::{Clip, Command, Note, Pad, Project, Sound, TimeSignature, TrackId};
use saw_engine::{RENDER_SAMPLE_RATE, Render, Stereo, render_to_the_end};

const BAR: u64 = 3_840;
const QUARTER: u64 = BAR / 4;
const EIGHT_BARS: u32 = 8;
const FULL: u8 = 127;
const AUDIBLE: f32 = 1e-2;
const BAR_FRAMES_AT_120_BPM: usize = 2 * RENDER_SAMPLE_RATE as usize;
const QUARTER_FRAMES_AT_120_BPM: usize = BAR_FRAMES_AT_120_BPM / 4;
const PROJECT_END_FRAME: usize = EIGHT_BARS as usize * BAR_FRAMES_AT_120_BPM;
const SYNTH_RELEASE_FRAMES: usize = RENDER_SAMPLE_RATE as usize * 8 / 100;
const BASS_RELEASE_FRAMES: usize = RENDER_SAMPLE_RATE as usize * 6 / 100;
const ROUNDS_TO_ZERO_IN_24_BITS: f32 = 0.5 / 8_388_607.0;
const RING_OUT_BLOCK_FRAMES: usize = 256;
const A_TENTH_OF_A_SECOND: usize = RENDER_SAMPLE_RATE as usize / 10;

fn bar(number: u32) -> u64 {
    (number as u64 - 1) * BAR
}

fn frame_of_bar(number: u32) -> usize {
    (number as usize - 1) * BAR_FRAMES_AT_120_BPM
}

fn eight_bars_at_120_bpm_cycling(first_bar: u32, bar_after: u32) -> Project {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.apply(Command::SetLength { bars: EIGHT_BARS }).expect("eight bars is a valid length");
    p.set_loop(bar(first_bar), bar(bar_after));
    p
}

fn with_notes(mut p: Project, sound: Sound, notes: Vec<Note>) -> Project {
    add_track_with_notes(&mut p, sound, notes);
    p
}

fn add_track_with_notes(p: &mut Project, sound: Sound, notes: Vec<Note>) -> TrackId {
    let clip = p.add_clip(Clip::midi(bar(EIGHT_BARS + 1), notes));
    let track = p.add_track_playing("Track", sound);
    p.place_clip(track, clip, 0);
    track
}

fn peak(frames: &[Stereo]) -> f32 {
    frames.iter().fold(0.0f32, |most, frame| most.max(frame.left.abs()).max(frame.right.abs()))
}

fn heard_from(render: &Render, frame: usize, frames: usize) -> f32 {
    peak(&render.frames[frame..frame + frames])
}

#[test]
fn a_project_cycling_bars_1_to_2_of_8_renders_all_8_bars_with_the_notes_after_the_cycle_heard() {
    let synth_notes_past_the_cycle = vec![Note::new(69, bar(3), QUARTER, FULL), Note::new(72, bar(8), QUARTER, FULL)];
    let project = with_notes(eight_bars_at_120_bpm_cycling(1, 3), Sound::Synth, synth_notes_past_the_cycle);

    let render = render_to_the_end(&project, &[]);

    let every_note_ends_before_the_end_so_one_silent_block_rings_out = PROJECT_END_FRAME + RING_OUT_BLOCK_FRAMES;
    assert_eq!(render.frames.len(), every_note_ends_before_the_end_so_one_silent_block_rings_out);
    assert!(heard_from(&render, frame_of_bar(3), QUARTER_FRAMES_AT_120_BPM) > AUDIBLE);
    assert!(heard_from(&render, frame_of_bar(8), QUARTER_FRAMES_AT_120_BPM) > AUDIBLE);
    assert_eq!(heard_from(&render, 0, frame_of_bar(3)), 0.0, "nothing is written in the cycle");
}

fn assert_released_at_the_end_and_rung_out_within(render: &Render, release_frames: usize) {
    let rung_out_for = render.frames.len() - PROJECT_END_FRAME;
    assert!(rung_out_for > RING_OUT_BLOCK_FRAMES, "the release tail is in the render: {rung_out_for} frames");
    assert!(rung_out_for <= release_frames + RING_OUT_BLOCK_FRAMES, "released at the end: {rung_out_for} frames");
    let held = heard_from(render, PROJECT_END_FRAME - RING_OUT_BLOCK_FRAMES, RING_OUT_BLOCK_FRAMES);
    let releasing = heard_from(render, PROJECT_END_FRAME + rung_out_for / 2, RING_OUT_BLOCK_FRAMES);
    assert!(releasing > AUDIBLE && releasing < held, "held at {held}, releasing at {releasing}");
    let last_block = &render.frames[render.frames.len() - RING_OUT_BLOCK_FRAMES..];
    assert!(peak(last_block) < ROUNDS_TO_ZERO_IN_24_BITS, "the last block is silent");
}

#[test]
fn a_synth_note_held_past_the_projects_end_is_released_there_and_the_render_stops_once_its_tail_is_silent() {
    let held_from_bar_8_for_four_bars = vec![Note::new(69, bar(8), 4 * BAR, FULL)];
    let project = with_notes(eight_bars_at_120_bpm_cycling(1, 3), Sound::Synth, held_from_bar_8_for_four_bars);

    assert_released_at_the_end_and_rung_out_within(&render_to_the_end(&project, &[]), SYNTH_RELEASE_FRAMES);
}

#[test]
fn a_bass_note_played_one_at_a_time_and_held_past_the_projects_end_is_released_there_too() {
    let held_from_bar_8_for_four_bars = vec![Note::new(33, bar(8), 4 * BAR, FULL)];
    let project = with_notes(eight_bars_at_120_bpm_cycling(1, 3), Sound::Bass, held_from_bar_8_for_four_bars);

    assert_released_at_the_end_and_rung_out_within(&render_to_the_end(&project, &[]), BASS_RELEASE_FRAMES);
}

#[test]
fn the_render_starts_at_frame_0_of_bar_1_unfaded_whatever_the_cycle_and_is_stereo_at_48_khz() {
    let kicks_on_bars_1_and_3 =
        vec![Note::new(Pad::Kick.pitch(), bar(1), QUARTER, FULL), Note::new(Pad::Kick.pitch(), bar(3), QUARTER, FULL)];
    let project = with_notes(eight_bars_at_120_bpm_cycling(5, 7), Sound::DrumKit, kicks_on_bars_1_and_3);

    let render = render_to_the_end(&project, &[]);

    assert_eq!(render.sample_rate, RENDER_SAMPLE_RATE);
    let first_kick = &render.frames[..A_TENTH_OF_A_SECOND];
    let kick_on_bar_3 = &render.frames[frame_of_bar(3)..frame_of_bar(3) + A_TENTH_OF_A_SECOND];
    assert!(peak(first_kick) > AUDIBLE);
    assert_eq!(first_kick, kick_on_bar_3, "the kick on bar 1 is neither skipped nor faded in");
    assert!(first_kick.iter().all(|frame| frame.left == frame.right), "a centred kick is on both channels");
}
