//! Seam 2: the engine's control-and-render interface.
//!
//! `EngineHandle` is what the UI side holds; `AudioProcessor::process` is the
//! exact call the audio driver makes each block. Tests drive both without any
//! audio device. Expected timings come from the tempo maths, not the engine.

use saw_core::{Clip, Note, Position, Project, TimeSignature};
use saw_engine::{AudioProcessor, Sequence, create_engine};

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
/// Long enough for any start/stop fade to finish.
const SETTLE_FRAMES: usize = SAMPLE_RATE as usize / 10;
const A4: u8 = 69;

/// Render `frames` frames of interleaved audio.
fn render(processor: &mut AudioProcessor, frames: usize) -> Vec<f32> {
    let mut buffer = vec![f32::NAN; frames * CHANNELS];
    processor.process(&mut buffer, CHANNELS);
    buffer
}

/// Samples of one channel from interleaved audio.
fn channel(buffer: &[f32], ch: usize) -> Vec<f32> {
    buffer.iter().skip(ch).step_by(CHANNELS).copied().collect()
}

/// 120 bpm 4/4 project with one track holding `notes` in a clip at bar 1,
/// looping bars 1–2 (2 bars = 4 s = 192_000 frames at 48 kHz).
fn project_with(notes: Vec<Note>) -> Project {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    let clip = p.add_clip(Clip::midi(7_680, notes));
    let track = p.add_track("Synth");
    p.place_clip(track, clip, 0);
    p.set_loop(0, p.tick_at(Position::new(3, 1, 0)));
    p
}

/// An A4 held for the whole 2-bar loop.
fn sustained_a4() -> Project {
    project_with(vec![Note::new(A4, 0, 7_680, 100)])
}

/// A loaded engine: handle and processor with `project` loaded.
fn engine_with(project: &Project) -> (saw_engine::EngineHandle, AudioProcessor) {
    let (mut handle, processor) = create_engine(SAMPLE_RATE);
    handle.load(Sequence::from_project(project, SAMPLE_RATE));
    (handle, processor)
}

/// Number of sign changes — a sawtooth crosses zero twice per cycle.
fn zero_crossings(samples: &[f32]) -> usize {
    samples
        .windows(2)
        .filter(|w| (w[0] < 0.0) != (w[1] < 0.0))
        .count()
}

/// Largest jump between consecutive samples.
fn max_step(samples: &[f32]) -> f32 {
    samples
        .windows(2)
        .fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()))
}

#[test]
fn a_stopped_engine_renders_silence() {
    let (_handle, mut processor) = engine_with(&sustained_a4());

    let out = render(&mut processor, 512);

    assert!(out.iter().all(|&s| s == 0.0), "expected silence");
}

#[test]
fn a_playing_a4_note_sounds_at_440_hz() {
    let (mut handle, mut processor) = engine_with(&sustained_a4());

    handle.play();
    render(&mut processor, SETTLE_FRAMES);
    let one_second = channel(&render(&mut processor, SAMPLE_RATE as usize), 0);

    let crossings = zero_crossings(&one_second);
    assert!(
        (878..=882).contains(&crossings),
        "expected ~880 zero crossings for 440 Hz, got {crossings}"
    );
    let peak = one_second.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(peak > 0.05 && peak <= 0.5, "note should be audible but safe, peak {peak}");
}

#[test]
fn stopping_returns_the_engine_to_silence() {
    let (mut handle, mut processor) = engine_with(&sustained_a4());
    handle.play();
    render(&mut processor, 4_800);

    handle.stop();
    render(&mut processor, SETTLE_FRAMES);
    let after = render(&mut processor, 512);

    assert!(after.iter().all(|&s| s == 0.0), "expected silence after stop");
}

#[test]
fn starting_fades_in_from_silence_without_a_click() {
    let (mut handle, mut processor) = engine_with(&sustained_a4());

    handle.play();
    let first_ms = channel(&render(&mut processor, SAMPLE_RATE as usize / 1_000), 0);

    // The steady note peaks around 0.15. Faded in, the first millisecond stays
    // far below that; without the transport fade it already reaches ~0.01.
    let peak = first_ms.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(peak < 0.005, "start is too abrupt: peak {peak} in the first ms");
}

#[test]
fn stopping_is_no_steeper_than_the_steady_note_before_it() {
    let (mut handle, mut processor) = engine_with(&sustained_a4());
    handle.play();
    // Half a second in, the note has settled to its sustain level.
    render(&mut processor, SAMPLE_RATE as usize / 2);
    let steady = channel(&render(&mut processor, 4_827), 0); // stop off-cycle

    handle.stop();
    let fade_out = channel(&render(&mut processor, SETTLE_FRAMES), 0);

    let mut across_stop = vec![*steady.last().unwrap()];
    across_stop.extend(&fade_out);
    let reference = max_step(&steady);
    let step = max_step(&across_stop);
    assert!(
        step <= reference * 1.05,
        "click: step {step} exceeds the steady note's {reference}"
    );
}

#[test]
fn toggling_alternates_between_playing_and_stopped() {
    let (mut handle, mut processor) = engine_with(&sustained_a4());

    assert!(handle.toggle(), "first toggle should start playback");
    render(&mut processor, SETTLE_FRAMES);
    assert!(render(&mut processor, 512).iter().any(|&s| s != 0.0));

    assert!(!handle.toggle(), "second toggle should stop playback");
    render(&mut processor, SETTLE_FRAMES);
    assert!(render(&mut processor, 512).iter().all(|&s| s == 0.0));
}

/// Render `frames` frames in driver-sized blocks, returning channel 0.
fn render_blocks(processor: &mut AudioProcessor, frames: usize, block: usize) -> Vec<f32> {
    let mut left = Vec::with_capacity(frames);
    let mut remaining = frames;
    while remaining > 0 {
        let n = remaining.min(block);
        left.extend(channel(&render(processor, n), 0));
        remaining -= n;
    }
    left
}

/// Frames where sound begins after at least `gap` frames of exact silence.
fn onsets(samples: &[f32], gap: usize) -> Vec<usize> {
    let mut found = Vec::new();
    let mut silent_run = gap; // treat the start as preceded by silence
    for (i, &s) in samples.iter().enumerate() {
        if s == 0.0 {
            silent_run += 1;
        } else {
            if silent_run >= gap {
                found.push(i);
            }
            silent_run = 0;
        }
    }
    found
}

#[test]
fn notes_start_at_the_frames_the_tempo_gives() {
    // Sixteenth notes on beats 1, 2 and 3 at 120 bpm.
    let sixteenth = 240;
    let (mut handle, mut processor) = engine_with(&project_with(vec![
        Note::new(A4, 0, sixteenth, 100),
        Note::new(A4, 960, sixteenth, 100),
        Note::new(A4, 1_920, sixteenth, 100),
    ]));

    handle.play();
    let left = render_blocks(&mut processor, 60_000, 512);

    // A quarter note at 120 bpm is 24_000 frames at 48 kHz.
    let found = onsets(&left, 1_000);
    let expected = [0usize, 24_000, 48_000];
    assert_eq!(found.len(), expected.len(), "onsets found: {found:?}");
    for (got, want) in found.iter().zip(expected) {
        assert!(got.abs_diff(want) <= 1, "onset at {got}, expected {want}");
    }
}

/// Frames in the test projects' 2-bar loop: 2 × 4 quarters × 24_000.
const LOOP_FRAMES: usize = 192_000;

#[test]
fn the_loop_repeats_with_no_gap_or_drift() {
    let (mut handle, mut processor) = engine_with(&project_with(vec![Note::new(A4, 0, 240, 100)]));

    handle.play();
    let left = render_blocks(&mut processor, LOOP_FRAMES * 3, 512);

    let found = onsets(&left, 1_000);
    let expected = [0, LOOP_FRAMES, LOOP_FRAMES * 2];
    assert_eq!(found.len(), expected.len(), "onsets found: {found:?}");
    for (got, want) in found.iter().zip(expected) {
        assert!(got.abs_diff(want) <= 1, "onset at {got}, expected {want}");
    }
}

#[test]
fn a_note_held_across_the_loop_point_does_not_click() {
    let (mut handle, mut processor) = engine_with(&sustained_a4());

    handle.play();
    let left = render_blocks(&mut processor, LOOP_FRAMES + 9_600, 512);

    // A click is a jump at the wrap itself: check from the last frame before
    // it through the first millisecond after (the retriggered note's attack
    // and the old note's release overlap later, which is louder but smooth).
    let reference = max_step(&left[LOOP_FRAMES - 9_600..LOOP_FRAMES]);
    let step = max_step(&left[LOOP_FRAMES - 1..LOOP_FRAMES + 48]);
    assert!(
        step <= reference * 1.05,
        "click at loop point: step {step} exceeds the steady note's {reference}"
    );
}

#[test]
fn the_playhead_reports_the_rendered_position_within_the_loop() {
    let (mut handle, mut processor) = engine_with(&sustained_a4());
    assert_eq!(handle.playhead_frame(), 0);

    handle.play();
    render_blocks(&mut processor, 10_000, 512);
    assert_eq!(handle.playhead_frame(), 10_000);

    render_blocks(&mut processor, LOOP_FRAMES, 512);
    assert_eq!(handle.playhead_frame(), 10_000, "should wrap back into the loop");
}

// Ticket 03: hand edits reach the engine as a fresh `Sequence` while it plays.

/// Load `project` into a running engine, as the IPC layer does after each edit.
fn load_edit(handle: &mut saw_engine::EngineHandle, project: &Project) {
    handle.load(Sequence::from_project(project, SAMPLE_RATE));
}

#[test]
fn an_edit_made_mid_loop_sounds_from_where_the_loop_has_got_to() {
    let sixteenth = 240;
    let (mut handle, mut processor) = engine_with(&project_with(vec![Note::new(A4, 0, sixteenth, 100)]));
    handle.play();
    // Halfway through the first pass (off a block boundary), add one note that
    // has already gone by (beat 2) and one still ahead (bar 2, beat 3).
    let mut left = render_blocks(&mut processor, 96_123, 512);
    load_edit(
        &mut handle,
        &project_with(vec![
            Note::new(A4, 0, sixteenth, 100),
            Note::new(A4, 960, sixteenth, 100),
            Note::new(A4, 5_760, sixteenth, 100),
        ]),
    );
    left.extend(render_blocks(&mut processor, LOOP_FRAMES * 2 - 96_123, 512));

    // Beat 2 = 24_000 frames, bar 2 beat 3 = 144_000. The passed note waits
    // for the next pass; the one ahead plays in this one.
    let found = onsets(&left, 1_000);
    let expected = [0, 144_000, LOOP_FRAMES, LOOP_FRAMES + 24_000, LOOP_FRAMES + 144_000];
    assert_eq!(found.len(), expected.len(), "onsets found: {found:?}");
    for (got, want) in found.iter().zip(expected) {
        assert!(got.abs_diff(want) <= 1, "onset at {got}, expected {want}");
    }
}

#[test]
fn loading_an_edit_while_a_note_sounds_does_not_click() {
    let (mut handle, mut processor) = engine_with(&sustained_a4());
    handle.play();
    render(&mut processor, SAMPLE_RATE as usize / 2);
    let steady = channel(&render(&mut processor, 4_827), 0); // load off-cycle

    // Delete the sounding note: the edit must not cut it off mid-waveform.
    load_edit(&mut handle, &project_with(vec![]));
    let after = channel(&render(&mut processor, 480), 0);

    let mut across_load = vec![*steady.last().unwrap()];
    across_load.extend(&after);
    let reference = max_step(&steady);
    let step = max_step(&across_load);
    assert!(step <= reference * 1.05, "click: step {step} exceeds the steady note's {reference}");
}
