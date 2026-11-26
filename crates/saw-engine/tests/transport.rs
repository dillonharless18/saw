//! Seam 2: the engine's control-and-render interface.
//!
//! `EngineHandle` is what the UI side holds; `AudioProcessor::process` is the
//! exact call the audio driver makes each block. Tests drive both without any
//! audio device. Expected timings come from the tempo maths, not the engine.

use saw_core::{Clip, Note, Position, Project, TimeSignature, TrackSetting};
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

// Ticket 07: auditioning flips the engine between two versions of the music
// (the original and a proposal) while it loops. A flip is a load, and it has
// to be heard at once: what the new version does not hold stops, and what it
// holds under the playhead starts, without waiting for the next note or pass.

const HALF_SECOND: usize = SAMPLE_RATE as usize / 2;
/// Comfortably longer than the synth's release.
const RELEASE_FRAMES: usize = SAMPLE_RATE as usize / 5;

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0f32, |m, s| m.max(s.abs()))
}

/// Largest sample-to-sample step across a load, given the audio before and after it.
fn step_across(before: &[f32], after: &[f32]) -> f32 {
    let mut across = vec![*before.last().unwrap()];
    across.extend(&after[..480]);
    max_step(&across)
}

#[test]
fn flipping_to_a_version_without_the_sounding_note_fades_it_out_at_once() {
    // Original: an A4 held through the loop. Proposal: nothing until bar 2, beat 3.
    let proposal = project_with(vec![Note::new(A4, 5_760, 240, 100)]);
    let (mut handle, mut processor) = engine_with(&sustained_a4());
    handle.play();
    render(&mut processor, HALF_SECOND);
    let steady = channel(&render(&mut processor, 4_827), 0);

    load_edit(&mut handle, &proposal);
    let after = channel(&render(&mut processor, RELEASE_FRAMES), 0);

    // The held note does not ring on under the proposal: it has gone quiet
    // long before its written end, and without a click.
    assert_eq!(peak(&after[RELEASE_FRAMES - 1_000..]), 0.0);
    assert!(peak(&after[..480]) > 0.0, "the note was cut dead instead of released");
    let (reference, step) = (max_step(&steady), step_across(&steady, &after));
    assert!(step <= reference * 1.05, "click: step {step} exceeds the steady note's {reference}");
}

#[test]
fn flipping_to_a_version_with_a_note_under_the_playhead_starts_it_at_once() {
    let empty_here = project_with(vec![Note::new(A4, 5_760, 240, 100)]);
    let (mut handle, mut processor) = engine_with(&empty_here);
    handle.play();
    let silence = channel(&render(&mut processor, HALF_SECOND + 4_827), 0);
    assert_eq!(peak(&silence[HALF_SECOND..]), 0.0);

    // The held A4 began half a second ago in this version. It is heard now,
    // not at the next pass of the loop, and it fades in rather than clicking.
    load_edit(&mut handle, &sustained_a4());
    let after = channel(&render(&mut processor, HALF_SECOND), 0);

    assert!(peak(&after[..2_400]) > 0.0, "the held note was not heard within 50 ms of the flip");
    // No steeper than the same note starting the ordinary way, mid-playback.
    let (mut control_handle, mut control) = engine_with(&project_with(vec![Note::new(A4, 960, 6_720, 100)]));
    control_handle.play();
    render(&mut control, 24_000); // up to beat 2, where the control's note starts
    let ordinary = max_step(&channel(&render(&mut control, 4_800), 0));
    let flipped_in = max_step(&after[..4_800]);
    assert!(flipped_in <= ordinary * 1.05, "the note clicked in: step {flipped_in}, an ordinary start is {ordinary}");
    // And it sounds as a held A4: 440 Hz over the last tenth of a second.
    let crossings = zero_crossings(&after[HALF_SECOND - 4_800..]);
    assert!((86..=90).contains(&crossings), "expected about 88 zero crossings, got {crossings}");
}

#[test]
fn a_note_that_is_in_both_versions_plays_on_undisturbed_through_a_flip() {
    // Both hold the same A4; the proposal only adds a note later in the loop.
    let with_extra = project_with(vec![Note::new(A4, 0, 7_680, 100), Note::new(A4 + 7, 5_760, 240, 100)]);
    let (mut handle, mut processor) = engine_with(&sustained_a4());
    let (mut control_handle, mut control) = engine_with(&sustained_a4());
    handle.play();
    control_handle.play();
    render(&mut processor, HALF_SECOND + 123);
    render(&mut control, HALF_SECOND + 123);

    load_edit(&mut handle, &with_extra);

    // Sample for sample the same as an engine that was never touched.
    assert_eq!(render(&mut processor, HALF_SECOND), render(&mut control, HALF_SECOND));
}

#[test]
fn shortening_a_sounding_note_to_before_the_playhead_releases_it() {
    let (mut handle, mut processor) = engine_with(&sustained_a4());
    handle.play();
    render(&mut processor, HALF_SECOND);

    // The same note, now a quarter note: it ended a little while ago.
    load_edit(&mut handle, &project_with(vec![Note::new(A4, 0, 480, 100)]));
    let after = channel(&render(&mut processor, RELEASE_FRAMES), 0);

    assert_eq!(peak(&after[RELEASE_FRAMES - 1_000..]), 0.0);
}

#[test]
fn flipping_back_and_forth_leaves_each_version_sounding_as_itself() {
    // Flip away from the held note and back several times within one beat.
    let proposal = project_with(vec![Note::new(A4, 5_760, 240, 100)]);
    let original = sustained_a4();
    let (mut handle, mut processor) = engine_with(&original);
    handle.play();
    render(&mut processor, HALF_SECOND);

    for _ in 0..3 {
        load_edit(&mut handle, &proposal);
        render(&mut processor, 2_011);
        load_edit(&mut handle, &original);
        render(&mut processor, 3_517);
    }

    // Ended on the original: one held A4, not a pile of restarted copies.
    let (_, mut control) = {
        let (mut h, p) = engine_with(&original);
        h.play();
        (h, p)
    };
    render(&mut control, HALF_SECOND * 2);
    let single = peak(&channel(&render(&mut control, 4_800), 0));
    render(&mut processor, HALF_SECOND);
    let heard = peak(&channel(&render(&mut processor, 4_800), 0));
    assert!(heard > single * 0.9 && heard < single * 1.1, "expected one held note ({single}), heard {heard}");
}

// Real project, ticket 01: the playhead can be moved to a chosen frame.

/// Short A4s on beats 1 and 3 of bar 1 and beat 1 of bar 2 (frames 0, 48_000 and 96_000).
fn three_notes() -> Project {
    project_with(vec![
        Note::new(A4, 0, 240, 100),
        Note::new(A4, 1_920, 240, 100),
        Note::new(A4, 3_840, 240, 100),
    ])
}

#[test]
fn seeking_while_playing_carries_on_from_the_new_position() {
    let (mut handle, mut processor) = engine_with(&three_notes());
    handle.play();
    render_blocks(&mut processor, 10_000, 512);

    // Jump to just before bar 2: its note is the next thing heard.
    handle.seek(95_000);
    let after = render_blocks(&mut processor, 4_000, 512);

    assert_eq!(handle.playhead_frame(), 99_000);
    let found = onsets(&after, 500);
    assert_eq!(found.len(), 1, "onsets after the seek: {found:?}");
    assert!(found[0].abs_diff(1_000) <= 1, "bar 2's note should sound 1_000 frames after the seek, got {found:?}");
}

#[test]
fn seeking_while_stopped_is_where_playback_then_starts() {
    let (mut handle, mut processor) = engine_with(&three_notes());

    handle.seek(47_000);
    render(&mut processor, 512);
    // Parked there, silent, until play.
    assert_eq!(handle.playhead_frame(), 47_000);

    handle.play();
    let played = render_blocks(&mut processor, 4_000, 512);
    let found = onsets(&played, 500);
    assert!(found.first().is_some_and(|f| f.abs_diff(1_000) <= 1), "beat 3's note should come first, got {found:?}");
}

#[test]
fn stopping_returns_to_where_the_playhead_was_last_put() {
    let (mut handle, mut processor) = engine_with(&three_notes());
    handle.seek(47_000);
    handle.play();
    render_blocks(&mut processor, 20_000, 512);

    handle.stop();
    render(&mut processor, SETTLE_FRAMES);

    assert_eq!(handle.playhead_frame(), 47_000);
}

#[test]
fn with_no_seek_playback_still_starts_and_stops_at_the_loop_start() {
    let (mut handle, mut processor) = engine_with(&three_notes());
    handle.play();
    render_blocks(&mut processor, 20_000, 512);
    handle.stop();
    render(&mut processor, SETTLE_FRAMES);
    assert_eq!(handle.playhead_frame(), 0);
}

#[test]
fn seeking_into_a_sounding_note_stops_the_old_note_and_starts_the_new_without_a_click() {
    // An A4 held through bar 1, another through bar 2.
    let project = project_with(vec![Note::new(A4, 0, 3_600, 100), Note::new(A4 + 12, 3_840, 3_600, 100)]);
    let (mut handle, mut processor) = engine_with(&project);
    handle.play();
    render(&mut processor, HALF_SECOND);
    let steady = channel(&render(&mut processor, 4_827), 0);

    // Into the middle of bar 2's note, an octave up.
    handle.seek(120_000);
    let after = channel(&render(&mut processor, HALF_SECOND), 0);

    // No jump at the moment of the seek. (Only the first samples are compared:
    // a few milliseconds on, the new, higher note's own attack is steeper than
    // the old note's steady state, which is not a click.)
    let mut at_the_seek = vec![*steady.last().unwrap()];
    at_the_seek.extend(&after[..16]);
    let (reference, step) = (max_step(&steady), max_step(&at_the_seek));
    assert!(step <= reference * 1.05, "click: step {step} exceeds the steady note's {reference}");
    // Once the old note has died away, what sounds is the A5: 880 Hz, about 176 crossings in a tenth of a second.
    let crossings = zero_crossings(&after[HALF_SECOND - 4_800..]);
    assert!((172..=180).contains(&crossings), "expected about 176 zero crossings, got {crossings}");
}

#[test]
fn a_seek_past_the_end_of_the_loop_lands_on_its_start() {
    let mut project = three_notes();
    project.set_loop(3_840, 7_680); // bar 2 only: frames 96_000 to 192_000
    let (mut handle, mut processor) = engine_with(&project);

    for beyond in [192_000, 500_000] {
        handle.seek(10);
        handle.seek(beyond);
        render(&mut processor, 512);
        assert_eq!(handle.playhead_frame(), 96_000);
    }
}

#[test]
fn a_seek_to_before_the_loop_stays_there_and_plays_on_into_it() {
    let (mut handle, mut processor) = engine_with(&three_notes_looping(3_840, 7_680)); // bar 2
    handle.seek(47_000); // just before beat 3 of bar 1
    render(&mut processor, 512);
    assert_eq!(handle.playhead_frame(), 47_000);

    handle.play();
    let heard = render_blocks(&mut processor, 250_000, 512);

    // Beat 3's note, then bar 2's on every pass of the loop.
    let found = onsets(&heard, 1_000);
    let expected = [1_000, 49_000, 145_000, 241_000];
    assert_eq!(found.len(), expected.len(), "onsets found: {found:?}");
    for (got, want) in found.iter().zip(expected) {
        assert!(got.abs_diff(want) <= 1, "onset at {got}, expected {want}");
    }

    // Stopping returns to where the playhead was put, before the loop.
    handle.stop();
    render(&mut processor, SETTLE_FRAMES);
    assert_eq!(handle.playhead_frame(), 47_000);
}

#[test]
fn playing_from_a_point_inside_a_held_note_sounds_that_note() {
    let (mut handle, mut processor) = engine_with(&sustained_a4());

    // Park one bar in, in the middle of the held note, then play.
    handle.seek(96_000);
    render(&mut processor, 512);
    handle.play();
    let played = channel(&render(&mut processor, HALF_SECOND), 0);

    assert!(peak(&played[..2_400]) > 0.0, "the held note was not heard within 50 ms of pressing play");
    let crossings = zero_crossings(&played[HALF_SECOND - 4_800..]);
    assert!((86..=90).contains(&crossings), "expected about 88 zero crossings, got {crossings}");
}

#[test]
fn a_cue_left_outside_a_new_loop_gives_way_to_the_loop_start() {
    let (mut handle, mut processor) = engine_with(&three_notes());
    handle.seek(150_000); // in bar 2
    render(&mut processor, 512);

    // The loop becomes bar 1 only: the cue no longer lies in it.
    let mut shorter = three_notes();
    shorter.set_loop(0, 3_840);
    load_edit(&mut handle, &shorter);
    handle.play();
    render_blocks(&mut processor, 10_000, 512);
    handle.stop();
    render(&mut processor, SETTLE_FRAMES);

    assert_eq!(handle.playhead_frame(), 0);
}

// Real project, ticket 04: the loop can change while the engine plays. Like
// any edit it arrives as a load.

/// `three_notes`, looping the ticks given.
fn three_notes_looping(start_tick: u64, end_tick: u64) -> Project {
    let mut project = three_notes();
    project.set_loop(start_tick, end_tick);
    project
}

#[test]
fn a_loop_set_ahead_of_the_playhead_is_played_into_and_then_repeats() {
    let (mut handle, mut processor) = engine_with(&three_notes());
    handle.play();
    let mut heard = render_blocks(&mut processor, 10_000, 512);

    // The loop becomes bar 2 (frames 96_000 to 192_000) while bar 1 plays.
    load_edit(&mut handle, &three_notes_looping(3_840, 7_680));
    heard.extend(render_blocks(&mut processor, 300_000, 512));

    // Bar 1 plays out (beat 3 at 48_000), then bar 2's note every 96_000 frames.
    let found = onsets(&heard, 1_000);
    let expected = [0, 48_000, 96_000, 192_000, 288_000];
    assert_eq!(found.len(), expected.len(), "onsets found: {found:?}");
    for (got, want) in found.iter().zip(expected) {
        assert!(got.abs_diff(want) <= 1, "onset at {got}, expected {want}");
    }
}

#[test]
fn a_loop_set_behind_the_playhead_is_joined_at_its_start_without_a_click() {
    let (mut handle, mut processor) = engine_with(&sustained_a4());
    handle.play();
    render_blocks(&mut processor, 150_000, 512); // well into bar 2
    let steady = channel(&render(&mut processor, 4_827), 0);

    // The loop becomes bar 1 only, which the playhead has already left.
    let mut bar_one = sustained_a4();
    bar_one.set_loop(0, 3_840);
    load_edit(&mut handle, &bar_one);
    let after = channel(&render(&mut processor, 1_000), 0);

    // Playback carries on from the loop's start...
    assert_eq!(handle.playhead_frame(), 999);
    // ...and the held note is released and restarted, not cut mid-waveform.
    // A click is a jump at the wrap itself, so check its first millisecond
    // (the release and the new attack overlap later: louder, but smooth).
    let mut across = vec![*steady.last().unwrap()];
    across.extend(&after[..48]);
    let (step, reference) = (max_step(&across), max_step(&steady));
    assert!(step <= reference * 1.05, "click: step {step} exceeds the steady note's {reference}");
    let later = channel(&render(&mut processor, HALF_SECOND), 0);
    assert!(peak(&later[HALF_SECOND - 4_800..]) > 0.0, "the note held through bar 1 should sound again");
}

// Real project, ticket 05: the tempo can change while the engine plays. It
// arrives as a load of the same music at the new tempo, and playback must
// stay at the same bar and beat.

/// `project` played at `bpm`.
fn at_tempo(mut project: Project, bpm: f64) -> Project {
    project.apply(saw_core::Command::SetTempo { bpm }).unwrap();
    project
}

#[test]
fn a_tempo_change_keeps_the_playhead_at_the_same_bar_and_beat() {
    let (mut handle, mut processor) = engine_with(&sustained_a4());
    handle.play();
    render_blocks(&mut processor, 100_000, 512); // just past bar 2 at 120 bpm

    // Half the tempo: the same musical place is twice as many frames in.
    load_edit(&mut handle, &at_tempo(sustained_a4(), 60.0));
    render(&mut processor, 512);

    assert_eq!(handle.playhead_frame(), 200_000 + 512);
}

#[test]
fn a_note_sounding_through_a_tempo_change_plays_on_without_a_click_or_a_restart() {
    // A long note that starts off the bar line, so its start is a different frame at each tempo.
    let held_from_the_second_eighth = || project_with(vec![Note::new(A4, 480, 7_000, 100)]);
    let (mut handle, mut processor) = engine_with(&held_from_the_second_eighth());
    handle.play();
    render(&mut processor, HALF_SECOND);
    let steady = channel(&render(&mut processor, 4_827), 0);

    load_edit(&mut handle, &at_tempo(held_from_the_second_eighth(), 90.0));
    let after = channel(&render(&mut processor, 9_600), 0);

    let step = step_across(&steady, &after);
    let reference = max_step(&steady);
    assert!(step <= reference * 1.05, "click: step {step} exceeds the steady note's {reference}");
    // Neither a dip (the note released) nor a swell (it started again on top of itself).
    let level = peak(&steady);
    for window in after.chunks(2_400) {
        let ratio = peak(window) / level;
        assert!((0.97..=1.03).contains(&ratio), "the held note's level changed by a factor of {ratio}");
    }
}

#[test]
fn after_a_tempo_change_notes_come_at_the_new_tempo() {
    let (mut handle, mut processor) = engine_with(&three_notes());
    handle.play();
    let mut heard = render_blocks(&mut processor, 10_000, 512);

    // Twice as fast: frame 10_000 becomes 5_000; the notes sit at 0, 24_000
    // and 48_000 and the two bars are 96_000 frames long.
    load_edit(&mut handle, &at_tempo(three_notes(), 240.0));
    heard.extend(render_blocks(&mut processor, 120_000, 512));

    let found = onsets(&heard, 1_000);
    let expected = [0, 10_000 + 19_000, 10_000 + 43_000, 10_000 + 91_000, 10_000 + 115_000];
    assert_eq!(found.len(), expected.len(), "onsets found: {found:?}");
    for (got, want) in found.iter().zip(expected) {
        assert!(got.abs_diff(want) <= 1, "onset at {got}, expected {want}");
    }
}

#[test]
fn where_the_playhead_was_put_follows_a_tempo_change() {
    let (mut handle, mut processor) = engine_with(&three_notes());
    handle.seek(48_000); // beat 3 of bar 1 at 120 bpm
    render(&mut processor, 512);

    load_edit(&mut handle, &at_tempo(three_notes(), 60.0));
    render(&mut processor, 512);
    assert_eq!(handle.playhead_frame(), 96_000, "parked at beat 3 still");

    handle.play();
    render_blocks(&mut processor, 10_000, 512);
    handle.stop();
    render(&mut processor, SETTLE_FRAMES);
    assert_eq!(handle.playhead_frame(), 96_000, "and stopping returns there");
}

#[test]
fn an_edit_at_the_same_tempo_leaves_the_playhead_where_it_is() {
    let (mut handle, mut processor) = engine_with(&three_notes());
    handle.play();
    render_blocks(&mut processor, 33_333, 512);
    load_edit(&mut handle, &sustained_a4());
    render(&mut processor, 512);
    assert_eq!(handle.playhead_frame(), 33_333 + 512);
}

#[test]
fn the_playhead_is_reported_in_ticks_that_do_not_jump_at_a_tempo_change() {
    // The UI is told the playhead in ticks. The engine must say them itself:
    // only it knows which tempo its frames are counted in at any moment.
    let (mut handle, mut processor) = engine_with(&sustained_a4());
    handle.play();
    render_blocks(&mut processor, 100_000, 512); // 25 frames a tick at 120 bpm
    assert_eq!(handle.playhead_tick(), 4_000);

    // Loaded but not yet taken up by the audio thread: still the same place.
    load_edit(&mut handle, &at_tempo(sustained_a4(), 60.0));
    assert_eq!(handle.playhead_tick(), 4_000);

    // Taken up: one block further on, at 50 frames a tick.
    render(&mut processor, 500);
    assert_eq!(handle.playhead_tick(), 4_010);
}

#[test]
fn notes_on_every_track_are_heard() {
    const QUARTER: u64 = 960;
    /// One beat at 120 bpm.
    const BEAT_FRAMES: usize = SAMPLE_RATE as usize / 2;
    // A lead that plays in beat 1 only. With `bass`, a second track that plays in beat 3 only.
    let lead_and = |bass: bool| {
        let mut p = project_with(vec![Note::new(A4, 0, QUARTER, 100)]);
        if bass {
            let clip = p.add_clip(Clip::midi(7_680, vec![Note::new(A4 - 24, 2 * QUARTER, QUARTER, 100)]));
            let track = p.add_track("Bass");
            p.place_clip(track, clip, 0);
        }
        p
    };
    /// How loud beats 1 and 3 are.
    fn beats_1_and_3(project: &Project) -> (f32, f32) {
        let (mut handle, mut processor) = engine_with(project);
        handle.play();
        let first = render(&mut processor, BEAT_FRAMES);
        render(&mut processor, BEAT_FRAMES);
        let third = render(&mut processor, BEAT_FRAMES);
        (peak(&first), peak(&third))
    }

    let (lead, nothing) = beats_1_and_3(&lead_and(false));
    assert!(lead > 0.05, "the lead sounds in beat 1 ({lead})");
    assert!(nothing < 0.01, "and nothing does in beat 3 ({nothing})");

    let (lead, bass) = beats_1_and_3(&lead_and(true));
    assert!(lead > 0.05, "the lead still sounds ({lead})");
    assert!(bass > 0.05, "and the second track's note sounds in beat 3 ({bass})");
}

// Each track's level: mute, solo and volume.

/// The sustained A4 on a track of its own ("Synth"), with a second track
/// ("Bass") holding the same note an octave down. Returns their ids too.
fn two_sustained_tracks() -> (Project, saw_core::TrackId, saw_core::TrackId) {
    let mut p = sustained_a4();
    let synth = p.tracks()[0].id;
    let clip = p.add_clip(Clip::midi(7_680, vec![Note::new(A4 - 12, 0, 7_680, 100)]));
    let bass = p.add_track("Bass");
    p.place_clip(bass, clip, 0);
    (p, synth, bass)
}

/// How loud `project` plays once it has settled, over a tenth of a second.
fn steady_peak(project: &Project) -> f32 {
    let (mut handle, mut processor) = engine_with(project);
    handle.play();
    render(&mut processor, HALF_SECOND);
    peak(&render(&mut processor, SETTLE_FRAMES))
}

#[test]
fn a_muted_track_is_not_heard_and_the_other_still_is() {
    let (mut p, synth, bass) = two_sustained_tracks();
    let alone = steady_peak(&sustained_a4());

    p.set_track_setting(bass, TrackSetting::Muted(true)).unwrap();
    let synth_only = steady_peak(&p);
    p.set_track_setting(synth, TrackSetting::Muted(true)).unwrap();
    let neither = steady_peak(&p);

    assert!((synth_only - alone).abs() < alone * 0.01, "{synth_only} against the synth alone at {alone}");
    assert!(neither < 1e-6, "both muted leaves {neither}");
}

#[test]
fn a_soloed_track_is_the_only_one_heard() {
    let (mut p, _, bass) = two_sustained_tracks();
    let mut bass_alone = p.clone();
    bass_alone.set_track_setting(p.tracks()[0].id, TrackSetting::Muted(true)).unwrap();

    p.set_track_setting(bass, TrackSetting::Soloed(true)).unwrap();

    let (soloed, muted_other) = (steady_peak(&p), steady_peak(&bass_alone));
    assert!((soloed - muted_other).abs() < muted_other * 0.01, "solo {soloed} against {muted_other}");
}

#[test]
fn volume_makes_a_track_as_loud_as_its_level_says() {
    let mut p = sustained_a4();
    let synth = p.tracks()[0].id;
    let at_rest = steady_peak(&p);

    // Half the way to rest is a quarter of the level.
    p.set_track_setting(synth, TrackSetting::Volume(saw_core::REST_VOLUME / 2.0)).unwrap();
    let quieter = steady_peak(&p);
    p.set_track_setting(synth, TrackSetting::Volume(0.0)).unwrap();
    let silent = steady_peak(&p);

    assert!((quieter / at_rest - 0.25).abs() < 0.01, "{quieter} is {} of {at_rest}", quieter / at_rest);
    assert!(silent < 1e-6);
}

#[test]
fn the_same_note_on_two_tracks_is_two_notes() {
    // Both tracks hold the same A4 for the whole loop.
    let mut p = sustained_a4();
    let clip = p.add_clip(Clip::midi(7_680, vec![Note::new(A4, 0, 7_680, 100)]));
    let second = p.add_track("Synth 2");
    p.place_clip(second, clip, 0);

    let one = steady_peak(&sustained_a4());
    let both = steady_peak(&p);

    // The two play in step, so together they are twice as loud.
    assert!((both / one - 2.0).abs() < 0.02, "{both} is {} times {one}", both / one);
}

#[test]
fn a_change_of_level_while_a_note_sounds_neither_clicks_nor_strikes_the_note_again() {
    let (mut p, synth, _) = two_sustained_tracks();
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    render(&mut processor, HALF_SECOND);
    let steady = channel(&render(&mut processor, 4_827), 0); // change off-cycle

    p.set_track_setting(synth, TrackSetting::Muted(true)).unwrap();
    load_edit(&mut handle, &p);
    let after = channel(&render(&mut processor, HALF_SECOND), 0);

    // No step steeper than the steady sound before it.
    let mut across = vec![*steady.last().unwrap()];
    across.extend(&after);
    assert!(max_step(&across) <= max_step(&steady) * 1.05, "click: {} against {}", max_step(&across), max_step(&steady));
    // It fades over about a hundredth of a second: still sounding straight after, and settled well within a tenth.
    assert!(peak(&after[..48]) > peak(&after[after.len() - SETTLE_FRAMES..]) * 1.2, "the mute is eased in");
    // What is left is the bass alone, carrying on: no fresh attack on it (an attack starts from silence).
    let (mut bass_handle, mut bass_only) = engine_with(&p);
    bass_handle.play();
    render(&mut bass_only, HALF_SECOND + 4_827);
    let reference = channel(&render(&mut bass_only, HALF_SECOND), 0);
    let tail = after.len() - SETTLE_FRAMES;
    let difference = after[tail..].iter().zip(&reference[tail..]).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(difference < 1e-3, "the bass plays on exactly as if the synth had always been muted ({difference})");
}

#[test]
fn unmuting_brings_a_sounding_track_back_without_striking_it_again() {
    let mut p = sustained_a4();
    let synth = p.tracks()[0].id;
    p.set_track_setting(synth, TrackSetting::Muted(true)).unwrap();
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    assert!(peak(&render(&mut processor, HALF_SECOND + 123)) < 1e-6);

    p.set_track_setting(synth, TrackSetting::Muted(false)).unwrap();
    load_edit(&mut handle, &p);
    let back = channel(&render(&mut processor, HALF_SECOND), 0);

    // It is the note that was sounding all along, heard again: the same as an engine where it was never muted.
    let (mut control_handle, mut control) = engine_with(&sustained_a4());
    control_handle.play();
    render(&mut control, HALF_SECOND + 123);
    let reference = channel(&render(&mut control, HALF_SECOND), 0);
    let tail = back.len() - SETTLE_FRAMES;
    let difference = back[tail..].iter().zip(&reference[tail..]).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(difference < 1e-3, "{difference}");
}

/// The steepest step in `after`, counted from the last sample of `before`, against the steepest in `before`.
fn steepness_across(before: &[f32], after: &[f32]) -> (f32, f32) {
    let mut across = vec![*before.last().unwrap()];
    across.extend(after);
    (max_step(&across), max_step(before))
}

#[test]
fn moving_a_fader_or_soloing_while_notes_sound_does_not_click() {
    let changes: [(&str, fn(&mut Project, saw_core::TrackId, saw_core::TrackId)); 3] = [
        ("volume down", |p, synth, _| drop(p.set_track_setting(synth, TrackSetting::Volume(0.2)))),
        ("solo", |p, _, bass| drop(p.set_track_setting(bass, TrackSetting::Soloed(true)))),
        ("unmute", |p, synth, _| drop(p.set_track_setting(synth, TrackSetting::Muted(false)))),
    ];
    for (what, change) in changes {
        let (mut p, synth, bass) = two_sustained_tracks();
        if what == "unmute" {
            p.set_track_setting(synth, TrackSetting::Muted(true)).unwrap();
        }
        let (mut handle, mut processor) = engine_with(&p);
        handle.play();
        render(&mut processor, HALF_SECOND);
        let steady = channel(&render(&mut processor, 4_827), 0); // change off-cycle

        change(&mut p, synth, bass);
        load_edit(&mut handle, &p);
        let after = channel(&render(&mut processor, SETTLE_FRAMES), 0);

        // Both tracks sounding together is the steepest this music gets; a change must not be steeper.
        let (_, both) = steepness_across(&steady, &steady);
        let loudest = both.max(max_step(&channel(&render(&mut processor, SETTLE_FRAMES), 0)));
        let (step, _) = steepness_across(&steady, &after);
        assert!(step <= loudest * 1.05 + 1e-4, "{what} clicks: a step of {step} against {loudest}");
    }
}

#[test]
fn a_muted_track_goes_all_the_way_to_silence() {
    let mut p = sustained_a4();
    let synth = p.tracks()[0].id;
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    render(&mut processor, HALF_SECOND);

    p.set_track_setting(synth, TrackSetting::Muted(true)).unwrap();
    load_edit(&mut handle, &p);
    render(&mut processor, 2 * SAMPLE_RATE as usize);

    // Not a level too small to hear but still being multiplied in: nothing at all.
    assert_eq!(peak(&render(&mut processor, SETTLE_FRAMES)), 0.0);
}

#[test]
fn deleting_a_sounding_track_lets_its_note_die_away_even_with_the_first_track_muted() {
    let (mut p, synth, bass) = two_sustained_tracks();
    p.set_track_setting(synth, TrackSetting::Muted(true)).unwrap();
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    render(&mut processor, HALF_SECOND);
    let steady = channel(&render(&mut processor, 4_827), 0);

    p.apply(saw_core::Command::RemoveTrack { track: bass }).unwrap();
    load_edit(&mut handle, &p);
    let after = channel(&render(&mut processor, SETTLE_FRAMES), 0);

    // The bass was at full level: it releases from there, and is not cut to the muted track's silence.
    let (step, reference) = steepness_across(&steady, &after);
    assert!(step <= reference * 1.05, "click: a step of {step} against the steady note's {reference}");
    assert!(peak(&after[..48]) > peak(&steady) * 0.5, "it is still dying away a millisecond later");
}

#[test]
fn a_track_muted_while_stopping_is_silent_from_the_first_sample_when_played_again() {
    let mut p = sustained_a4();
    let synth = p.tracks()[0].id;
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    render(&mut processor, HALF_SECOND);

    // Stop, and mute partway through the fade-out.
    handle.stop();
    render(&mut processor, 700);
    p.set_track_setting(synth, TrackSetting::Muted(true)).unwrap();
    load_edit(&mut handle, &p);
    render(&mut processor, HALF_SECOND);

    handle.play();
    assert_eq!(peak(&render(&mut processor, HALF_SECOND)), 0.0);
}

#[test]
fn several_soloed_tracks_are_heard_together_and_the_rest_are_not() {
    let (mut p, synth, bass) = two_sustained_tracks();
    let clip = p.add_clip(Clip::midi(7_680, vec![Note::new(A4 + 7, 0, 7_680, 100)]));
    let lead = p.add_track("Lead");
    p.place_clip(lead, clip, 0);
    let mut without_lead = p.clone();
    without_lead.set_track_setting(lead, TrackSetting::Muted(true)).unwrap();

    p.set_track_setting(synth, TrackSetting::Soloed(true)).unwrap();
    p.set_track_setting(bass, TrackSetting::Soloed(true)).unwrap();

    let (mut soloed_handle, mut soloed) = engine_with(&p);
    let (mut muted_handle, mut muted) = engine_with(&without_lead);
    soloed_handle.play();
    muted_handle.play();
    assert_eq!(render(&mut soloed, HALF_SECOND), render(&mut muted, HALF_SECOND));
}

#[test]
fn a_note_of_any_length_built_by_hand_still_makes_a_sequence() {
    let (mut handle, mut processor) = engine_with(&project_with(vec![Note::new(A4, 960, u64::MAX, 100)]));
    handle.play();
    let heard = channel(&render(&mut processor, SAMPLE_RATE as usize), 0);
    assert!(heard.iter().any(|s| *s != 0.0));
}

#[test]
fn a_saved_project_of_many_clips_opens_and_becomes_a_sequence_without_stalling() {
    let mut many = Project::new(120.0, TimeSignature::new(4, 4));
    let track = many.add_track("Synth");
    for n in 0..100_000 {
        let clip = many.add_clip(Clip::midi(960, vec![Note::new(A4, 0, 240, 100)]));
        many.place_clip(track, clip, n * 960);
    }
    let text = many.to_file_text();

    let started = std::time::Instant::now();
    let opened = Project::from_file_text(&text).unwrap();
    let notes = opened.timeline_notes().len();
    let _ = Sequence::from_project(&opened, SAMPLE_RATE);
    let took = started.elapsed();

    assert!(took < std::time::Duration::from_secs(10), "took {took:?}");
    assert_eq!(notes, 16);
}

#[test]
fn playing_again_while_already_playing_changes_nothing() {
    let (mut once, mut played_once) = engine_with(&three_notes());
    once.play();
    let (mut twice, mut played_twice) = engine_with(&three_notes());
    twice.play();
    twice.play();

    assert_eq!(render(&mut played_twice, 30_000), render(&mut played_once, 30_000));
    once.seek(10_000);
    twice.seek(10_000);
    twice.play();
    assert_eq!(render(&mut played_twice, 30_000), render(&mut played_once, 30_000));
}

#[test]
fn more_sequences_loaded_in_one_block_than_can_be_handed_back_still_play_the_last() {
    const MORE_THAN_THE_GARBAGE_QUEUE_HOLDS: u64 = 20;
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    for n in 0..MORE_THAN_THE_GARBAGE_QUEUE_HOLDS {
        handle.load(Sequence::from_project(&project_with(vec![Note::new(A4 - n as u8, 0, 960, 100)]), SAMPLE_RATE));
    }
    handle.load(Sequence::from_project(&sustained_a4(), SAMPLE_RATE));
    handle.play();
    let (mut only_the_last, mut played_alone) = engine_with(&sustained_a4());
    only_the_last.play();

    assert_eq!(render(&mut processor, 30_000), render(&mut played_alone, 30_000));
    load_edit(&mut handle, &three_notes());
    load_edit(&mut only_the_last, &three_notes());
    assert_eq!(render(&mut processor, 30_000), render(&mut played_alone, 30_000));
}

#[test]
fn an_engine_with_nothing_loaded_plays_on_at_tick_zero() {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.play();

    let heard = render(&mut processor, 1_000);

    assert!(heard.iter().all(|s| *s == 0.0));
    assert_eq!((handle.playhead_frame(), handle.playhead_tick()), (1_000, 0));
}
