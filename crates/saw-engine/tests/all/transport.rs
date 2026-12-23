use std::time::{Duration, Instant};

use saw_core::{Clip, GlideTime, Note, Position, Project, Sound, TimeSignature, TrackSetting};
use saw_engine::{AudioProcessor, COMMAND_QUEUE_CAPACITY, STALLED_AFTER, Sent, Sequence, create_engine};

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const LONGER_THAN_ANY_FADE: usize = SAMPLE_RATE as usize / 10;
const A4: u8 = 69;
const TEMPO_BPM: f64 = 120.0;
const TWO_BARS: u64 = 7_680;
const QUARTER_NOTE_FRAMES: usize = 24_000;
const LOOP_FRAMES: usize = 2 * 4 * QUARTER_NOTE_FRAMES;
const HALF_SECOND: usize = SAMPLE_RATE as usize / 2;
const TENTH_OF_A_SECOND: usize = SAMPLE_RATE as usize / 10;
const ONE_MS: usize = 48;
const ONE_MS_LATER: Duration = Duration::from_millis(1);
const OFF_CYCLE_FRAMES: usize = 4_827;
const BAR_2_BEAT_3: u64 = 5_760;

type TrackChange = fn(&mut Project, saw_core::TrackId, saw_core::TrackId);

fn render_interleaved(processor: &mut AudioProcessor, frames: usize) -> Vec<f32> {
    let mut buffer = vec![f32::NAN; frames * CHANNELS];
    processor.process(&mut buffer, CHANNELS);
    buffer
}

fn channel(interleaved: &[f32], index: usize) -> Vec<f32> {
    interleaved.iter().skip(index).step_by(CHANNELS).copied().collect()
}

fn project_with(notes: Vec<Note>) -> Project {
    let mut p = Project::new(TEMPO_BPM, TimeSignature::new(4, 4));
    let clip = p.add_clip(Clip::midi(TWO_BARS, notes));
    let track = p.add_track("Synth");
    p.place_clip(track, clip, 0);
    p.set_loop(0, p.tick_at(Position::new(3, 1, 0)).unwrap());
    p
}

fn sustained_a4() -> Project {
    project_with(vec![Note::new(A4, 0, TWO_BARS, 100)])
}

fn only_a_note_at_bar_2_beat_3() -> Project {
    project_with(vec![Note::new(A4, BAR_2_BEAT_3, 240, 100)])
}

fn engine_with(project: &Project) -> (saw_engine::EngineHandle, AudioProcessor) {
    let (mut handle, processor) = create_engine(SAMPLE_RATE);
    handle.load(Sequence::from_project(project, SAMPLE_RATE));
    (handle, processor)
}

fn zero_crossings(samples: &[f32]) -> usize {
    samples
        .windows(2)
        .filter(|w| (w[0] < 0.0) != (w[1] < 0.0))
        .count()
}

fn max_step(samples: &[f32]) -> f32 {
    samples
        .windows(2)
        .fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()))
}

#[test]
fn the_test_projects_loop_two_bars_of_four_seconds_at_120_bpm() {
    let p = sustained_a4();

    assert_eq!(p.loop_range(), (0, TWO_BARS));
    assert_eq!(p.frame_at_tick(TWO_BARS, SAMPLE_RATE) as usize, LOOP_FRAMES);
    assert_eq!(LOOP_FRAMES, 4 * SAMPLE_RATE as usize);
}

#[test]
fn a_stopped_engine_renders_silence() {
    let (_handle, mut processor) = engine_with(&sustained_a4());

    let out = render_interleaved(&mut processor, 512);

    assert!(out.iter().all(|&s| s == 0.0), "expected silence");
}

#[test]
fn a_playing_a4_note_sounds_at_440_hz() {
    let (mut handle, mut processor) = engine_with(&sustained_a4());

    handle.play();
    render_interleaved(&mut processor, LONGER_THAN_ANY_FADE);
    let one_second = channel(&render_interleaved(&mut processor, SAMPLE_RATE as usize), 0);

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
    render_interleaved(&mut processor, 4_800);

    handle.stop();
    render_interleaved(&mut processor, LONGER_THAN_ANY_FADE);
    let after = render_interleaved(&mut processor, 512);

    assert!(after.iter().all(|&s| s == 0.0), "expected silence after stop");
}

#[test]
fn starting_fades_in_from_silence_without_a_click() {
    let (mut handle, mut processor) = engine_with(&sustained_a4());

    handle.play();
    let first_ms = channel(&render_interleaved(&mut processor, SAMPLE_RATE as usize / 1_000), 0);

    let peak = first_ms.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(
        peak < 0.005,
        "start is too abrupt: peak {peak} in the first ms (unfaded it reaches about 0.01; the steady note peaks about 0.15)"
    );
}

#[test]
fn stopping_is_no_steeper_than_the_steady_note_before_it() {
    let (mut handle, mut processor) = engine_with(&sustained_a4());
    handle.play();
    let until_the_note_has_settled_to_its_sustain = HALF_SECOND;
    render_interleaved(&mut processor, until_the_note_has_settled_to_its_sustain);
    let steady = channel(&render_interleaved(&mut processor, OFF_CYCLE_FRAMES), 0);

    handle.stop();
    let fade_out = channel(&render_interleaved(&mut processor, LONGER_THAN_ANY_FADE), 0);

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

    handle.toggle();
    render_interleaved(&mut processor, LONGER_THAN_ANY_FADE);
    assert!(handle.is_playing(), "first toggle should start playback");
    assert!(render_interleaved(&mut processor, 512).iter().any(|&s| s != 0.0));

    handle.toggle();
    render_interleaved(&mut processor, LONGER_THAN_ANY_FADE);
    assert!(!handle.is_playing(), "second toggle should stop playback");
    assert!(render_interleaved(&mut processor, 512).iter().all(|&s| s == 0.0));
}

fn render_left_in_blocks(processor: &mut AudioProcessor, frames: usize, block: usize) -> Vec<f32> {
    let mut left = Vec::with_capacity(frames);
    let mut remaining = frames;
    while remaining > 0 {
        let n = remaining.min(block);
        left.extend(channel(&render_interleaved(processor, n), 0));
        remaining -= n;
    }
    left
}

fn onsets_after_exact_silence(samples: &[f32], min_silence: usize) -> Vec<usize> {
    let mut found = Vec::new();
    let the_start_counts_as_after_silence = min_silence;
    let mut silent_run = the_start_counts_as_after_silence;
    for (i, &s) in samples.iter().enumerate() {
        if s == 0.0 {
            silent_run += 1;
        } else {
            if silent_run >= min_silence {
                found.push(i);
            }
            silent_run = 0;
        }
    }
    found
}

#[test]
fn notes_start_at_the_frames_the_tempo_gives() {
    let sixteenth = 240;
    let (beat_1, beat_2, beat_3) = (0, 960, 1_920);
    let (mut handle, mut processor) = engine_with(&project_with(vec![
        Note::new(A4, beat_1, sixteenth, 100),
        Note::new(A4, beat_2, sixteenth, 100),
        Note::new(A4, beat_3, sixteenth, 100),
    ]));

    handle.play();
    let left = render_left_in_blocks(&mut processor, 60_000, 512);

    let found = onsets_after_exact_silence(&left, 1_000);
    let expected = [0usize, QUARTER_NOTE_FRAMES, 2 * QUARTER_NOTE_FRAMES];
    assert_eq!(found.len(), expected.len(), "onsets found: {found:?}");
    for (got, want) in found.iter().zip(expected) {
        assert!(got.abs_diff(want) <= 1, "onset at {got}, expected {want}");
    }
}

#[test]
fn the_loop_repeats_with_no_gap_or_drift() {
    let (mut handle, mut processor) = engine_with(&project_with(vec![Note::new(A4, 0, 240, 100)]));

    handle.play();
    let left = render_left_in_blocks(&mut processor, LOOP_FRAMES * 3, 512);

    let found = onsets_after_exact_silence(&left, 1_000);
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
    let left = render_left_in_blocks(&mut processor, LOOP_FRAMES + 9_600, 512);

    let reference = max_step(&left[LOOP_FRAMES - 9_600..LOOP_FRAMES]);
    let from_the_last_frame_before_the_wrap_to_a_ms_after = &left[LOOP_FRAMES - 1..LOOP_FRAMES + ONE_MS];
    let step = max_step(from_the_last_frame_before_the_wrap_to_a_ms_after);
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
    render_left_in_blocks(&mut processor, 10_000, 512);
    assert_eq!(handle.playhead_frame(), 10_000);

    render_left_in_blocks(&mut processor, LOOP_FRAMES, 512);
    assert_eq!(handle.playhead_frame(), 10_000, "should wrap back into the loop");
}

fn load_edit_as_the_ipc_layer_does(handle: &mut saw_engine::EngineHandle, project: &Project) {
    handle.load(Sequence::from_project(project, SAMPLE_RATE));
}

#[test]
fn an_edit_made_mid_loop_sounds_from_where_the_loop_has_got_to() {
    let sixteenth = 240;
    let (mut handle, mut processor) = engine_with(&project_with(vec![Note::new(A4, 0, sixteenth, 100)]));
    handle.play();
    let halfway_through_the_first_pass_off_a_block_boundary = 96_123;
    let mut left = render_left_in_blocks(&mut processor, halfway_through_the_first_pass_off_a_block_boundary, 512);
    let already_gone_by_on_beat_2 = Note::new(A4, 960, sixteenth, 100);
    let still_ahead_on_bar_2_beat_3 = Note::new(A4, BAR_2_BEAT_3, sixteenth, 100);
    load_edit_as_the_ipc_layer_does(
        &mut handle,
        &project_with(vec![Note::new(A4, 0, sixteenth, 100), already_gone_by_on_beat_2, still_ahead_on_bar_2_beat_3]),
    );
    left.extend(render_left_in_blocks(&mut processor, LOOP_FRAMES * 2 - halfway_through_the_first_pass_off_a_block_boundary, 512));

    let found = onsets_after_exact_silence(&left, 1_000);
    let (beat_2, bar_2_beat_3) = (QUARTER_NOTE_FRAMES, 144_000);
    let expected = [0, bar_2_beat_3, LOOP_FRAMES, LOOP_FRAMES + beat_2, LOOP_FRAMES + bar_2_beat_3];
    assert_eq!(found.len(), expected.len(), "the passed note waits for the next pass, the one ahead plays in this: {found:?}");
    for (got, want) in found.iter().zip(expected) {
        assert!(got.abs_diff(want) <= 1, "onset at {got}, expected {want}");
    }
}

#[test]
fn loading_an_edit_while_a_note_sounds_does_not_click() {
    let (mut handle, mut processor) = engine_with(&sustained_a4());
    handle.play();
    render_interleaved(&mut processor, HALF_SECOND);
    let steady = channel(&render_interleaved(&mut processor, OFF_CYCLE_FRAMES), 0);

    let the_sounding_note_deleted = project_with(vec![]);
    load_edit_as_the_ipc_layer_does(&mut handle, &the_sounding_note_deleted);
    let after = channel(&render_interleaved(&mut processor, 480), 0);

    let mut across_load = vec![*steady.last().unwrap()];
    across_load.extend(&after);
    let reference = max_step(&steady);
    let step = max_step(&across_load);
    assert!(step <= reference * 1.05, "the edit cut the note off mid-waveform: step {step} exceeds the steady note's {reference}");
}

const LONGER_THAN_THE_RELEASE: usize = SAMPLE_RATE as usize / 5;

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0f32, |m, s| m.max(s.abs()))
}

fn max_step_across_a_load(before: &[f32], after: &[f32]) -> f32 {
    let mut across = vec![*before.last().unwrap()];
    across.extend(&after[..480]);
    max_step(&across)
}

#[test]
fn flipping_to_a_version_without_the_sounding_note_fades_it_out_at_once() {
    let (original, proposal) = (sustained_a4(), only_a_note_at_bar_2_beat_3());
    let (mut handle, mut processor) = engine_with(&original);
    handle.play();
    render_interleaved(&mut processor, HALF_SECOND);
    let steady = channel(&render_interleaved(&mut processor, OFF_CYCLE_FRAMES), 0);

    load_edit_as_the_ipc_layer_does(&mut handle, &proposal);
    let after = channel(&render_interleaved(&mut processor, LONGER_THAN_THE_RELEASE), 0);

    assert_eq!(peak(&after[LONGER_THAN_THE_RELEASE - 1_000..]), 0.0, "the held note rings on under the proposal");
    assert!(peak(&after[..480]) > 0.0, "the note was cut dead instead of released");
    let (reference, step) = (max_step(&steady), max_step_across_a_load(&steady, &after));
    assert!(step <= reference * 1.05, "click: step {step} exceeds the steady note's {reference}");
}

#[test]
fn flipping_to_a_version_with_a_note_under_the_playhead_starts_it_at_once() {
    let empty_here = only_a_note_at_bar_2_beat_3();
    let (mut handle, mut processor) = engine_with(&empty_here);
    handle.play();
    let silence = channel(&render_interleaved(&mut processor, HALF_SECOND + OFF_CYCLE_FRAMES), 0);
    assert_eq!(peak(&silence[HALF_SECOND..]), 0.0);

    let held_a4_begun_half_a_second_ago = sustained_a4();
    load_edit_as_the_ipc_layer_does(&mut handle, &held_a4_begun_half_a_second_ago);
    let after = channel(&render_interleaved(&mut processor, HALF_SECOND), 0);

    assert!(peak(&after[..2_400]) > 0.0, "the held note was not heard within 50 ms of the flip, but waited for the next pass");
    let starting_on_beat_2_mid_playback = project_with(vec![Note::new(A4, 960, 6_720, 100)]);
    let (mut control_handle, mut control) = engine_with(&starting_on_beat_2_mid_playback);
    control_handle.play();
    render_interleaved(&mut control, QUARTER_NOTE_FRAMES);
    let ordinary = max_step(&channel(&render_interleaved(&mut control, 4_800), 0));
    let flipped_in = max_step(&after[..4_800]);
    assert!(flipped_in <= ordinary * 1.05, "the note clicked in: step {flipped_in}, an ordinary start is {ordinary}");
    let crossings = zero_crossings(&after[HALF_SECOND - TENTH_OF_A_SECOND..]);
    assert!((86..=90).contains(&crossings), "expected about 88 zero crossings of a held 440 Hz A4, got {crossings}");
}

#[test]
fn a_note_that_is_in_both_versions_plays_on_undisturbed_through_a_flip() {
    let the_same_a4_and_a_note_later_in_the_loop =
        project_with(vec![Note::new(A4, 0, TWO_BARS, 100), Note::new(A4 + 7, BAR_2_BEAT_3, 240, 100)]);
    let (mut handle, mut processor) = engine_with(&sustained_a4());
    let (mut control_handle, mut control) = engine_with(&sustained_a4());
    handle.play();
    control_handle.play();
    render_interleaved(&mut processor, HALF_SECOND + 123);
    render_interleaved(&mut control, HALF_SECOND + 123);

    load_edit_as_the_ipc_layer_does(&mut handle, &the_same_a4_and_a_note_later_in_the_loop);

    assert_eq!(render_interleaved(&mut processor, HALF_SECOND), render_interleaved(&mut control, HALF_SECOND), "the flip disturbed the note");
}

#[test]
fn shortening_a_sounding_note_to_before_the_playhead_releases_it() {
    let (mut handle, mut processor) = engine_with(&sustained_a4());
    handle.play();
    render_interleaved(&mut processor, HALF_SECOND);

    let the_same_note_ended_a_little_while_ago = project_with(vec![Note::new(A4, 0, 480, 100)]);
    load_edit_as_the_ipc_layer_does(&mut handle, &the_same_note_ended_a_little_while_ago);
    let after = channel(&render_interleaved(&mut processor, LONGER_THAN_THE_RELEASE), 0);

    assert_eq!(peak(&after[LONGER_THAN_THE_RELEASE - 1_000..]), 0.0);
}

#[test]
fn flipping_back_and_forth_leaves_each_version_sounding_as_itself() {
    let (original, proposal) = (sustained_a4(), only_a_note_at_bar_2_beat_3());
    let (mut handle, mut processor) = engine_with(&original);
    handle.play();
    render_interleaved(&mut processor, HALF_SECOND);

    for _flip_away_and_back_within_one_beat in 0..3 {
        load_edit_as_the_ipc_layer_does(&mut handle, &proposal);
        render_interleaved(&mut processor, 2_011);
        load_edit_as_the_ipc_layer_does(&mut handle, &original);
        render_interleaved(&mut processor, 3_517);
    }

    let (_, mut control) = {
        let (mut h, p) = engine_with(&original);
        h.play();
        (h, p)
    };
    render_interleaved(&mut control, HALF_SECOND * 2);
    let single = peak(&channel(&render_interleaved(&mut control, 4_800), 0));
    render_interleaved(&mut processor, HALF_SECOND);
    let heard = peak(&channel(&render_interleaved(&mut processor, 4_800), 0));
    assert!(
        heard > single * 0.9 && heard < single * 1.1,
        "ended on the original, expected one held note ({single}) not a pile of restarted copies, heard {heard}"
    );
}

fn three_notes() -> Project {
    let (bar_1_beat_1, bar_1_beat_3, bar_2_beat_1) = (0, 1_920, 3_840);
    project_with(vec![
        Note::new(A4, bar_1_beat_1, 240, 100),
        Note::new(A4, bar_1_beat_3, 240, 100),
        Note::new(A4, bar_2_beat_1, 240, 100),
    ])
}

#[test]
fn seeking_while_playing_carries_on_from_the_new_position() {
    let (mut handle, mut processor) = engine_with(&three_notes());
    handle.play();
    render_left_in_blocks(&mut processor, 10_000, 512);

    let just_before_bar_2 = 95_000;
    handle.seek(just_before_bar_2);
    let after = render_left_in_blocks(&mut processor, 4_000, 512);

    assert_eq!(handle.playhead_frame(), 99_000);
    let found = onsets_after_exact_silence(&after, 500);
    assert_eq!(found.len(), 1, "onsets after the seek: {found:?}");
    assert!(found[0].abs_diff(1_000) <= 1, "bar 2's note should sound 1_000 frames after the seek, got {found:?}");
}

#[test]
fn seeking_while_stopped_is_where_playback_then_starts() {
    let (mut handle, mut processor) = engine_with(&three_notes());

    handle.seek(47_000);
    render_interleaved(&mut processor, 512);
    assert_eq!(handle.playhead_frame(), 47_000, "parked there, silent, until play");

    handle.play();
    let played = render_left_in_blocks(&mut processor, 4_000, 512);
    let found = onsets_after_exact_silence(&played, 500);
    assert!(found.first().is_some_and(|f| f.abs_diff(1_000) <= 1), "beat 3's note should come first, got {found:?}");
}

#[test]
fn stopping_returns_to_where_the_playhead_was_last_put() {
    let (mut handle, mut processor) = engine_with(&three_notes());
    handle.seek(47_000);
    handle.play();
    render_left_in_blocks(&mut processor, 20_000, 512);

    handle.stop();
    render_interleaved(&mut processor, LONGER_THAN_ANY_FADE);

    assert_eq!(handle.playhead_frame(), 47_000);
}

#[test]
fn with_no_seek_playback_still_starts_and_stops_at_the_loop_start() {
    let (mut handle, mut processor) = engine_with(&three_notes());
    handle.play();
    render_left_in_blocks(&mut processor, 20_000, 512);
    handle.stop();
    render_interleaved(&mut processor, LONGER_THAN_ANY_FADE);
    assert_eq!(handle.playhead_frame(), 0);
}

#[test]
fn seeking_into_a_sounding_note_stops_the_old_note_and_starts_the_new_without_a_click() {
    let a4_through_bar_1 = Note::new(A4, 0, 3_600, 100);
    let a5_through_bar_2 = Note::new(A4 + 12, 3_840, 3_600, 100);
    let project = project_with(vec![a4_through_bar_1, a5_through_bar_2]);
    let (mut handle, mut processor) = engine_with(&project);
    handle.play();
    render_interleaved(&mut processor, HALF_SECOND);
    let steady = channel(&render_interleaved(&mut processor, OFF_CYCLE_FRAMES), 0);

    let into_the_middle_of_the_a5 = 120_000;
    handle.seek(into_the_middle_of_the_a5);
    let after = channel(&render_interleaved(&mut processor, HALF_SECOND), 0);

    let before_the_a5s_own_attack_steepens = 16;
    let mut at_the_seek = vec![*steady.last().unwrap()];
    at_the_seek.extend(&after[..before_the_a5s_own_attack_steepens]);
    let (reference, step) = (max_step(&steady), max_step(&at_the_seek));
    assert!(step <= reference * 1.05, "click at the seek: step {step} exceeds the steady note's {reference}");
    let crossings = zero_crossings(&after[HALF_SECOND - TENTH_OF_A_SECOND..]);
    assert!(
        (172..=180).contains(&crossings),
        "once the old note has died away the A5 sounds, 880 Hz: expected about 176 zero crossings, got {crossings}"
    );
}

#[test]
fn a_seek_past_the_end_of_the_loop_lands_on_its_start() {
    let (bar_2, bar_3) = (3_840, 7_680);
    let mut project = three_notes();
    project.set_loop(bar_2, bar_3);
    let (mut handle, mut processor) = engine_with(&project);
    let (bar_2_frame, bar_3_frame) = (96_000, 192_000);

    for beyond in [bar_3_frame, 500_000] {
        handle.seek(10);
        handle.seek(beyond);
        render_interleaved(&mut processor, 512);
        assert_eq!(handle.playhead_frame(), bar_2_frame);
    }
}

#[test]
fn a_seek_to_before_the_loop_stays_there_and_plays_on_into_it() {
    let looping_bar_2 = three_notes_looping(3_840, 7_680);
    let (mut handle, mut processor) = engine_with(&looping_bar_2);
    let just_before_bar_1_beat_3 = 47_000;
    handle.seek(just_before_bar_1_beat_3);
    render_interleaved(&mut processor, 512);
    assert_eq!(handle.playhead_frame(), 47_000);

    handle.play();
    let heard = render_left_in_blocks(&mut processor, 250_000, 512);

    let found = onsets_after_exact_silence(&heard, 1_000);
    let expected = [1_000, 49_000, 145_000, 241_000];
    assert_eq!(found.len(), expected.len(), "beat 3's note, then bar 2's on every pass of the loop: {found:?}");
    for (got, want) in found.iter().zip(expected) {
        assert!(got.abs_diff(want) <= 1, "onset at {got}, expected {want}");
    }

    handle.stop();
    render_interleaved(&mut processor, LONGER_THAN_ANY_FADE);
    assert_eq!(handle.playhead_frame(), 47_000, "stopping returns to where the playhead was put, before the loop");
}

#[test]
fn playing_from_a_point_inside_a_held_note_sounds_that_note() {
    let (mut handle, mut processor) = engine_with(&sustained_a4());

    let one_bar_in_the_middle_of_the_held_note = 96_000;
    handle.seek(one_bar_in_the_middle_of_the_held_note);
    render_interleaved(&mut processor, 512);
    handle.play();
    let played = channel(&render_interleaved(&mut processor, HALF_SECOND), 0);

    assert!(peak(&played[..2_400]) > 0.0, "the held note was not heard within 50 ms of pressing play");
    let crossings = zero_crossings(&played[HALF_SECOND - TENTH_OF_A_SECOND..]);
    assert!((86..=90).contains(&crossings), "expected about 88 zero crossings, got {crossings}");
}

#[test]
fn a_cue_left_outside_a_new_loop_gives_way_to_the_loop_start() {
    let (mut handle, mut processor) = engine_with(&three_notes());
    let in_bar_2 = 150_000;
    handle.seek(in_bar_2);
    render_interleaved(&mut processor, 512);

    let looping_bar_1_only_without_the_cue = three_notes_looping(0, 3_840);
    load_edit_as_the_ipc_layer_does(&mut handle, &looping_bar_1_only_without_the_cue);
    handle.play();
    render_left_in_blocks(&mut processor, 10_000, 512);
    handle.stop();
    render_interleaved(&mut processor, LONGER_THAN_ANY_FADE);

    assert_eq!(handle.playhead_frame(), 0);
}

fn three_notes_looping(start_tick: u64, end_tick: u64) -> Project {
    let mut project = three_notes();
    project.set_loop(start_tick, end_tick);
    project
}

#[test]
fn a_loop_set_ahead_of_the_playhead_is_played_into_and_then_repeats() {
    let (mut handle, mut processor) = engine_with(&three_notes());
    handle.play();
    let mut heard = render_left_in_blocks(&mut processor, 10_000, 512);

    let looping_bar_2_while_bar_1_plays = three_notes_looping(3_840, 7_680);
    load_edit_as_the_ipc_layer_does(&mut handle, &looping_bar_2_while_bar_1_plays);
    heard.extend(render_left_in_blocks(&mut processor, 300_000, 512));

    let found = onsets_after_exact_silence(&heard, 1_000);
    let (bar_1_beat_3, bar_2, bar) = (48_000, 96_000, 96_000);
    let expected = [0, bar_1_beat_3, bar_2, bar_2 + bar, bar_2 + 2 * bar];
    assert_eq!(found.len(), expected.len(), "bar 1 plays out, then bar 2 on every pass: {found:?}");
    for (got, want) in found.iter().zip(expected) {
        assert!(got.abs_diff(want) <= 1, "onset at {got}, expected {want}");
    }
}

#[test]
fn a_loop_set_behind_the_playhead_is_joined_at_its_start_without_a_click() {
    let (mut handle, mut processor) = engine_with(&sustained_a4());
    handle.play();
    let well_into_bar_2 = 150_000;
    render_left_in_blocks(&mut processor, well_into_bar_2, 512);
    let steady = channel(&render_interleaved(&mut processor, OFF_CYCLE_FRAMES), 0);

    let mut looping_bar_1_already_left = sustained_a4();
    looping_bar_1_already_left.set_loop(0, 3_840);
    load_edit_as_the_ipc_layer_does(&mut handle, &looping_bar_1_already_left);
    let after = channel(&render_interleaved(&mut processor, 1_000), 0);

    assert_eq!(handle.playhead_frame(), 999, "playback carries on from the loop's start");
    let mut across_the_wraps_first_ms = vec![*steady.last().unwrap()];
    across_the_wraps_first_ms.extend(&after[..ONE_MS]);
    let (step, reference) = (max_step(&across_the_wraps_first_ms), max_step(&steady));
    assert!(
        step <= reference * 1.05,
        "the held note was cut mid-waveform, not released and restarted: step {step} exceeds the steady note's {reference}"
    );
    let later = channel(&render_interleaved(&mut processor, HALF_SECOND), 0);
    assert!(peak(&later[HALF_SECOND - TENTH_OF_A_SECOND..]) > 0.0, "the note held through bar 1 should sound again");
}

fn at_tempo(mut project: Project, bpm: f64) -> Project {
    project.apply(saw_core::Command::SetTempo { bpm }).unwrap();
    project
}

#[test]
fn a_tempo_change_keeps_the_playhead_at_the_same_bar_and_beat() {
    let (mut handle, mut processor) = engine_with(&sustained_a4());
    handle.play();
    let just_past_bar_2 = 100_000;
    render_left_in_blocks(&mut processor, just_past_bar_2, 512);

    let half_the_tempo = 60.0;
    load_edit_as_the_ipc_layer_does(&mut handle, &at_tempo(sustained_a4(), half_the_tempo));
    render_interleaved(&mut processor, 512);

    assert_eq!(handle.playhead_frame(), 200_000 + 512);
    assert_eq!(200_000, 2 * just_past_bar_2, "the same musical place is twice as many frames in");
}

#[test]
fn a_note_sounding_through_a_tempo_change_plays_on_without_a_click_or_a_restart() {
    let held_from_off_the_bar_line = || project_with(vec![Note::new(A4, 480, 7_000, 100)]);
    let (mut handle, mut processor) = engine_with(&held_from_off_the_bar_line());
    handle.play();
    render_interleaved(&mut processor, HALF_SECOND);
    let steady = channel(&render_interleaved(&mut processor, OFF_CYCLE_FRAMES), 0);

    load_edit_as_the_ipc_layer_does(&mut handle, &at_tempo(held_from_off_the_bar_line(), 90.0));
    let after = channel(&render_interleaved(&mut processor, 9_600), 0);

    let step = max_step_across_a_load(&steady, &after);
    let reference = max_step(&steady);
    assert!(step <= reference * 1.05, "click: step {step} exceeds the steady note's {reference}");
    let level = peak(&steady);
    for window in after.chunks(2_400) {
        let ratio = peak(window) / level;
        assert!(
            (0.97..=1.03).contains(&ratio),
            "the held note's level changed by a factor of {ratio}: a dip is a release, a swell a restart on top of itself"
        );
    }
}

#[test]
fn after_a_tempo_change_notes_come_at_the_new_tempo() {
    let (mut handle, mut processor) = engine_with(&three_notes());
    handle.play();
    let mut heard = render_left_in_blocks(&mut processor, 10_000, 512);

    let twice_as_fast = 240.0;
    load_edit_as_the_ipc_layer_does(&mut handle, &at_tempo(three_notes(), twice_as_fast));
    heard.extend(render_left_in_blocks(&mut processor, 120_000, 512));

    let found = onsets_after_exact_silence(&heard, 1_000);
    let (heard_so_far, where_that_now_is) = (10_000, 5_000);
    let (beat_3, bar_2, two_bars) = (24_000, 48_000, 96_000);
    let from_now = |frame: usize| heard_so_far + frame - where_that_now_is;
    let expected = [0, from_now(beat_3), from_now(bar_2), from_now(two_bars), from_now(two_bars + beat_3)];
    assert_eq!(expected, [0, 10_000 + 19_000, 10_000 + 43_000, 10_000 + 91_000, 10_000 + 115_000]);
    assert_eq!(found.len(), expected.len(), "onsets found: {found:?}");
    for (got, want) in found.iter().zip(expected) {
        assert!(got.abs_diff(want) <= 1, "onset at {got}, expected {want}");
    }
}

#[test]
fn where_the_playhead_was_put_follows_a_tempo_change() {
    let (mut handle, mut processor) = engine_with(&three_notes());
    let bar_1_beat_3_at_120_bpm = 48_000;
    handle.seek(bar_1_beat_3_at_120_bpm);
    render_interleaved(&mut processor, 512);

    load_edit_as_the_ipc_layer_does(&mut handle, &at_tempo(three_notes(), 60.0));
    render_interleaved(&mut processor, 512);
    assert_eq!(handle.playhead_frame(), 96_000, "parked at beat 3 still");

    handle.play();
    render_left_in_blocks(&mut processor, 10_000, 512);
    handle.stop();
    render_interleaved(&mut processor, LONGER_THAN_ANY_FADE);
    assert_eq!(handle.playhead_frame(), 96_000, "and stopping returns there");
}

#[test]
fn an_edit_at_the_same_tempo_leaves_the_playhead_where_it_is() {
    let (mut handle, mut processor) = engine_with(&three_notes());
    handle.play();
    render_left_in_blocks(&mut processor, 33_333, 512);
    load_edit_as_the_ipc_layer_does(&mut handle, &sustained_a4());
    render_interleaved(&mut processor, 512);
    assert_eq!(handle.playhead_frame(), 33_333 + 512);
}

#[test]
fn the_playhead_is_reported_in_ticks_that_do_not_jump_at_a_tempo_change() {
    let (mut handle, mut processor) = engine_with(&sustained_a4());
    handle.play();
    render_left_in_blocks(&mut processor, 100_000, 512);
    assert_eq!(handle.playhead_tick(), 4_000, "100_000 frames at 25 frames a tick at 120 bpm");

    load_edit_as_the_ipc_layer_does(&mut handle, &at_tempo(sustained_a4(), 60.0));
    assert_eq!(handle.playhead_tick(), 4_000, "loaded but not yet taken up by the audio thread: still the same place");

    render_interleaved(&mut processor, 500);
    assert_eq!(handle.playhead_tick(), 4_010, "taken up: one block further on, at 50 frames a tick");
}

#[test]
fn a_stopped_engine_reports_the_tick_it_was_sent_to_even_where_the_tempo_makes_frames_fall_between_ticks() {
    let bar_2 = 3_840;
    let ninety_bpm_where_bar_2_falls_a_hair_short_of_a_whole_tick = at_tempo(sustained_a4(), 90.0);
    let (mut handle, mut processor) = engine_with(&ninety_bpm_where_bar_2_falls_a_hair_short_of_a_whole_tick);

    handle.seek(ninety_bpm_where_bar_2_falls_a_hair_short_of_a_whole_tick.frame_at_tick(bar_2, SAMPLE_RATE));
    render_interleaved(&mut processor, 512);

    assert_eq!(handle.playhead_tick(), bar_2, "the page splits a clip at the bar of the tick reported here");
}

#[test]
fn notes_on_every_track_are_heard() {
    const QUARTER: u64 = 960;
    const BEAT_FRAMES: usize = QUARTER_NOTE_FRAMES;
    let lead_on_beat_1_and = |bass_on_beat_3: bool| {
        let mut p = project_with(vec![Note::new(A4, 0, QUARTER, 100)]);
        if bass_on_beat_3 {
            let clip = p.add_clip(Clip::midi(7_680, vec![Note::new(A4 - 24, 2 * QUARTER, QUARTER, 100)]));
            let track = p.add_track("Bass");
            p.place_clip(track, clip, 0);
        }
        p
    };
    fn peaks_of_beats_1_and_3(project: &Project) -> (f32, f32) {
        let (mut handle, mut processor) = engine_with(project);
        handle.play();
        let first = render_interleaved(&mut processor, BEAT_FRAMES);
        render_interleaved(&mut processor, BEAT_FRAMES);
        let third = render_interleaved(&mut processor, BEAT_FRAMES);
        (peak(&first), peak(&third))
    }

    let (lead, nothing) = peaks_of_beats_1_and_3(&lead_on_beat_1_and(false));
    assert!(lead > 0.05, "the lead sounds in beat 1 ({lead})");
    assert!(nothing < 0.01, "and nothing does in beat 3 ({nothing})");

    let (lead, bass) = peaks_of_beats_1_and_3(&lead_on_beat_1_and(true));
    assert!(lead > 0.05, "the lead still sounds ({lead})");
    assert!(bass > 0.05, "and the second track's note sounds in beat 3 ({bass})");
}

fn synth_a4_and_bass_an_octave_down_held() -> (Project, saw_core::TrackId, saw_core::TrackId) {
    let mut p = sustained_a4();
    let synth = p.tracks()[0].id;
    let clip = p.add_clip(Clip::midi(TWO_BARS, vec![Note::new(A4 - 12, 0, TWO_BARS, 100)]));
    let bass = p.add_track("Bass");
    p.place_clip(bass, clip, 0);
    (p, synth, bass)
}

fn steady_peak(project: &Project) -> f32 {
    let (mut handle, mut processor) = engine_with(project);
    handle.play();
    let until_settled = HALF_SECOND;
    render_interleaved(&mut processor, until_settled);
    peak(&render_interleaved(&mut processor, TENTH_OF_A_SECOND))
}

#[test]
fn a_muted_track_is_not_heard_and_the_other_still_is() {
    let (mut p, synth, bass) = synth_a4_and_bass_an_octave_down_held();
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
    let (mut p, _, bass) = synth_a4_and_bass_an_octave_down_held();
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

    let half_the_way_to_rest = saw_core::REST_VOLUME / 2.0;
    p.set_track_setting(synth, TrackSetting::Volume(half_the_way_to_rest)).unwrap();
    let quieter = steady_peak(&p);
    p.set_track_setting(synth, TrackSetting::Volume(0.0)).unwrap();
    let silent = steady_peak(&p);

    assert!(
        (quieter / at_rest - 0.25).abs() < 0.01,
        "half the way to rest is a quarter of the level, but {quieter} is {} of {at_rest}",
        quieter / at_rest
    );
    assert!(silent < 1e-6);
}

#[test]
fn the_same_note_on_two_tracks_is_two_notes() {
    let mut p = sustained_a4();
    let the_same_a4_for_the_whole_loop = Note::new(A4, 0, TWO_BARS, 100);
    let clip = p.add_clip(Clip::midi(TWO_BARS, vec![the_same_a4_for_the_whole_loop]));
    let second = p.add_track("Synth 2");
    p.place_clip(second, clip, 0);

    let one = steady_peak(&sustained_a4());
    let both = steady_peak(&p);

    assert!((both / one - 2.0).abs() < 0.02, "the two play in step, so twice as loud, but {both} is {} times {one}", both / one);
}

#[test]
fn a_change_of_level_while_a_note_sounds_neither_clicks_nor_strikes_the_note_again() {
    let (mut p, synth, _) = synth_a4_and_bass_an_octave_down_held();
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    render_interleaved(&mut processor, HALF_SECOND);
    let steady = channel(&render_interleaved(&mut processor, OFF_CYCLE_FRAMES), 0);

    p.set_track_setting(synth, TrackSetting::Muted(true)).unwrap();
    load_edit_as_the_ipc_layer_does(&mut handle, &p);
    let after = channel(&render_interleaved(&mut processor, HALF_SECOND), 0);

    let mut across = vec![*steady.last().unwrap()];
    across.extend(&after);
    assert!(
        max_step(&across) <= max_step(&steady) * 1.05,
        "click, a step steeper than the steady sound before it: {} against {}",
        max_step(&across),
        max_step(&steady)
    );
    assert!(
        peak(&after[..ONE_MS]) > peak(&after[after.len() - LONGER_THAN_ANY_FADE..]) * 1.2,
        "the mute is eased in over about a hundredth of a second: still sounding straight after, settled well within a tenth"
    );
    let (mut bass_handle, mut bass_only) = engine_with(&p);
    bass_handle.play();
    render_interleaved(&mut bass_only, HALF_SECOND + OFF_CYCLE_FRAMES);
    let reference = channel(&render_interleaved(&mut bass_only, HALF_SECOND), 0);
    let tail = after.len() - LONGER_THAN_ANY_FADE;
    let difference = after[tail..].iter().zip(&reference[tail..]).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(
        difference < 1e-3,
        "the bass plays on with no fresh attack, exactly as if the synth had always been muted ({difference})"
    );
}

#[test]
fn unmuting_brings_a_sounding_track_back_without_striking_it_again() {
    let mut p = sustained_a4();
    let synth = p.tracks()[0].id;
    p.set_track_setting(synth, TrackSetting::Muted(true)).unwrap();
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    assert!(peak(&render_interleaved(&mut processor, HALF_SECOND + 123)) < 1e-6);

    p.set_track_setting(synth, TrackSetting::Muted(false)).unwrap();
    load_edit_as_the_ipc_layer_does(&mut handle, &p);
    let back = channel(&render_interleaved(&mut processor, HALF_SECOND), 0);

    let (mut control_handle, mut never_muted) = engine_with(&sustained_a4());
    control_handle.play();
    render_interleaved(&mut never_muted, HALF_SECOND + 123);
    let reference = channel(&render_interleaved(&mut never_muted, HALF_SECOND), 0);
    let tail = back.len() - LONGER_THAN_ANY_FADE;
    let difference = back[tail..].iter().zip(&reference[tail..]).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(difference < 1e-3, "the note sounding all along is heard again, as if never muted ({difference})");
}

fn steepest_across_then_before(before: &[f32], after: &[f32]) -> (f32, f32) {
    let mut across = vec![*before.last().unwrap()];
    across.extend(after);
    (max_step(&across), max_step(before))
}

#[test]
fn moving_a_fader_or_soloing_while_notes_sound_does_not_click() {
    let changes: [(&str, TrackChange); 3] = [
        ("volume down", |p, synth, _| drop(p.set_track_setting(synth, TrackSetting::Volume(0.2)))),
        ("solo", |p, _, bass| drop(p.set_track_setting(bass, TrackSetting::Soloed(true)))),
        ("unmute", |p, synth, _| drop(p.set_track_setting(synth, TrackSetting::Muted(false)))),
    ];
    for (what, change) in changes {
        let (mut p, synth, bass) = synth_a4_and_bass_an_octave_down_held();
        if what == "unmute" {
            p.set_track_setting(synth, TrackSetting::Muted(true)).unwrap();
        }
        let (mut handle, mut processor) = engine_with(&p);
        handle.play();
        render_interleaved(&mut processor, HALF_SECOND);
        let steady = channel(&render_interleaved(&mut processor, OFF_CYCLE_FRAMES), 0);

        change(&mut p, synth, bass);
        load_edit_as_the_ipc_layer_does(&mut handle, &p);
        let after = channel(&render_interleaved(&mut processor, LONGER_THAN_ANY_FADE), 0);

        let (_, both) = steepest_across_then_before(&steady, &steady);
        let steepest_this_music_gets = both.max(max_step(&channel(&render_interleaved(&mut processor, LONGER_THAN_ANY_FADE), 0)));
        let (step, _) = steepest_across_then_before(&steady, &after);
        assert!(
            step <= steepest_this_music_gets * 1.05 + 1e-4,
            "{what} clicks: a step of {step} against {steepest_this_music_gets}"
        );
    }
}

#[test]
fn a_muted_track_goes_all_the_way_to_silence() {
    let mut p = sustained_a4();
    let synth = p.tracks()[0].id;
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    render_interleaved(&mut processor, HALF_SECOND);

    p.set_track_setting(synth, TrackSetting::Muted(true)).unwrap();
    load_edit_as_the_ipc_layer_does(&mut handle, &p);
    render_interleaved(&mut processor, 2 * SAMPLE_RATE as usize);

    assert_eq!(
        peak(&render_interleaved(&mut processor, LONGER_THAN_ANY_FADE)),
        0.0,
        "nothing at all, not a level too small to hear still being multiplied in"
    );
}

#[test]
fn deleting_a_sounding_track_lets_its_note_die_away_even_with_the_first_track_muted() {
    let (mut p, synth, bass) = synth_a4_and_bass_an_octave_down_held();
    p.set_track_setting(synth, TrackSetting::Muted(true)).unwrap();
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    render_interleaved(&mut processor, HALF_SECOND);
    let steady = channel(&render_interleaved(&mut processor, OFF_CYCLE_FRAMES), 0);

    p.apply(saw_core::Command::RemoveTrack { track: bass }).unwrap();
    load_edit_as_the_ipc_layer_does(&mut handle, &p);
    let after = channel(&render_interleaved(&mut processor, LONGER_THAN_ANY_FADE), 0);

    let (step, reference) = steepest_across_then_before(&steady, &after);
    assert!(
        step <= reference * 1.05,
        "the bass was cut to the muted track's silence, not released from its full level: a step of {step} against {reference}"
    );
    assert!(peak(&after[..ONE_MS]) > peak(&steady) * 0.5, "it is still dying away a millisecond later");
}

#[test]
fn a_track_muted_while_stopping_is_silent_from_the_first_sample_when_played_again() {
    let mut p = sustained_a4();
    let synth = p.tracks()[0].id;
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    render_interleaved(&mut processor, HALF_SECOND);

    handle.stop();
    let partway_through_the_fade_out = 700;
    render_interleaved(&mut processor, partway_through_the_fade_out);
    p.set_track_setting(synth, TrackSetting::Muted(true)).unwrap();
    load_edit_as_the_ipc_layer_does(&mut handle, &p);
    render_interleaved(&mut processor, HALF_SECOND);

    handle.play();
    assert_eq!(peak(&render_interleaved(&mut processor, HALF_SECOND)), 0.0);
}

#[test]
fn several_soloed_tracks_are_heard_together_and_the_rest_are_not() {
    let (mut p, synth, bass) = synth_a4_and_bass_an_octave_down_held();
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
    assert_eq!(render_interleaved(&mut soloed, HALF_SECOND), render_interleaved(&mut muted, HALF_SECOND));
}

#[test]
fn a_note_of_any_length_built_by_hand_still_makes_a_sequence() {
    let (mut handle, mut processor) = engine_with(&project_with(vec![Note::new(A4, 960, u64::MAX, 100)]));
    handle.play();
    let heard = channel(&render_interleaved(&mut processor, SAMPLE_RATE as usize), 0);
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

    assert_eq!(render_interleaved(&mut played_twice, 30_000), render_interleaved(&mut played_once, 30_000));
    once.seek(10_000);
    twice.seek(10_000);
    twice.play();
    assert_eq!(render_interleaved(&mut played_twice, 30_000), render_interleaved(&mut played_once, 30_000));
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

    assert_eq!(render_interleaved(&mut processor, 30_000), render_interleaved(&mut played_alone, 30_000));
    load_edit_as_the_ipc_layer_does(&mut handle, &three_notes());
    load_edit_as_the_ipc_layer_does(&mut only_the_last, &three_notes());
    assert_eq!(render_interleaved(&mut processor, 30_000), render_interleaved(&mut played_alone, 30_000));
}

#[test]
fn an_engine_with_nothing_loaded_plays_on_at_tick_zero() {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.play();

    let heard = render_interleaved(&mut processor, 1_000);

    assert!(heard.iter().all(|s| *s == 0.0));
    assert_eq!((handle.playhead_frame(), handle.playhead_tick()), (1_000, 0));
}

#[test]
fn the_audio_thread_publishes_that_it_plays_after_play_and_has_stopped_after_stop() {
    let (mut handle, mut processor) = engine_with(&sustained_a4());
    render_interleaved(&mut processor, 512);
    assert!(!handle.is_playing(), "a new engine is stopped");

    handle.play();
    assert!(!handle.is_playing(), "nothing is published until the audio thread has run");
    render_interleaved(&mut processor, 512);
    assert!(handle.is_playing());

    handle.stop();
    render_interleaved(&mut processor, 512);
    assert!(!handle.is_playing(), "stopped at once, while the fade-out still runs");
}

#[test]
fn a_note_sounding_since_before_the_cycle_start_sounds_again_after_every_wrap() {
    let bar = TWO_BARS / 2;
    let a4_from_bar_1_to_bar_5 = Note::new(A4, 0, 4 * bar, 100);
    let mut project = Project::new(TEMPO_BPM, TimeSignature::new(4, 4));
    let clip = project.add_clip(Clip::midi(4 * bar, vec![a4_from_bar_1_to_bar_5]));
    let track = project.add_track("Synth");
    project.place_clip(track, clip, 0);
    let cycle_on_bars_3_and_4 = (project.tick_at(Position::new(3, 1, 0)).unwrap(), project.tick_at(Position::new(5, 1, 0)).unwrap());
    project.set_loop(cycle_on_bars_3_and_4.0, cycle_on_bars_3_and_4.1);
    assert_eq!(project.loop_range(), cycle_on_bars_3_and_4);
    let (mut handle, mut processor) = engine_with(&project);
    let bar_frames = 4 * QUARTER_NOTE_FRAMES;
    let (bar_3_frame, a_pass_of_the_cycle) = (2 * bar_frames, 2 * bar_frames);
    render_interleaved(&mut processor, 512);
    assert_eq!(handle.playhead_frame(), bar_3_frame as u64, "a stopped engine waits at the cycle start");

    handle.play();
    for wraps_so_far in 0..=3 {
        let heard = render_left_in_blocks(&mut processor, a_pass_of_the_cycle, 512);
        let crossings = zero_crossings(&heard[a_pass_of_the_cycle - TENTH_OF_A_SECOND..]);
        assert!(
            (86..=90).contains(&crossings),
            "after {wraps_so_far} wraps the A4 held since bar 1 should still sound at the cycle's end, 440 Hz: expected about 88 zero crossings, got {crossings}"
        );
    }
}

const BEAT: u64 = TWO_BARS / 8;
const BEAT_FRAMES: usize = QUARTER_NOTE_FRAMES;
const E1: u8 = 28;
const A1: u8 = 33;
const C_SHARP_2: u8 = 37;
const D2: u8 = 38;
const D2_HZ: f32 = 73.42;
const E2: u8 = 40;
const BASS_VELOCITY: u8 = 100;
const THE_SAME: f32 = 1e-4;
const INAUDIBLE: f32 = 1e-3;
const CLEARLY_HEARD: f32 = 0.1;
const REPEATS_AS_ONE_NOTE: f32 = 0.9;
const ONCE_ITS_ATTACK_HAS_SETTLED: usize = SAMPLE_RATE as usize / 20;
const PASSES_OF_THE_CYCLE: usize = 4;

fn bass_note(pitch: u8, start_beat: u64, beats: u64) -> Note {
    Note::new(pitch, start_beat * BEAT, beats * BEAT, BASS_VELOCITY)
}

fn on_a_bass(notes: Vec<Note>) -> Project {
    let mut p = Project::new(TEMPO_BPM, TimeSignature::new(4, 4));
    let clip = p.add_clip(Clip::midi(TWO_BARS, notes));
    let track = p.add_track_playing("Bass", Sound::Bass);
    p.place_clip(track, clip, 0);
    p.set_loop(0, TWO_BARS);
    p
}

fn cycling_on_beats(mut project: Project, first_beat: u64, beat_after_the_last: u64) -> Project {
    project.set_loop(first_beat * BEAT, beat_after_the_last * BEAT);
    project
}

fn frame_of_beat(beat: u64) -> u64 {
    beat * BEAT_FRAMES as u64
}

fn left(processor: &mut AudioProcessor, frames: usize) -> Vec<f32> {
    channel(&render_interleaved(processor, frames), 0)
}

fn played_from(project: &Project, frame: u64, frames: usize) -> Vec<f32> {
    let (mut handle, mut processor) = engine_with(project);
    handle.seek(frame);
    handle.play();
    left(&mut processor, frames)
}

fn playing_until(project: &Project, frame: u64) -> (saw_engine::EngineHandle, AudioProcessor) {
    let (mut handle, mut processor) = engine_with(project);
    handle.play();
    left(&mut processor, frame as usize);
    (handle, processor)
}

fn furthest_apart(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
}

fn how_alike_one_cycle_on(samples: &[f32], hz: f32) -> f32 {
    let alike = |delay: usize| -> f32 { samples[delay..].iter().zip(samples).map(|(a, b)| a * b).sum() };
    alike((SAMPLE_RATE as f32 / hz).round() as usize) / alike(0)
}

#[test]
fn seeking_into_a_long_bass_note_a_later_one_took_over_after_that_one_ended_plays_silence_on_the_track() {
    let long_a1_taken_over_by_d2_on_beat_2 = on_a_bass(vec![bass_note(A1, 0, 8), bass_note(D2, 1, 1)]);

    let from_stopped = played_from(&long_a1_taken_over_by_d2_on_beat_2, frame_of_beat(3), BEAT_FRAMES);
    let (mut handle, mut processor) = playing_until(&long_a1_taken_over_by_d2_on_beat_2, frame_of_beat(1) + frame_of_beat(1) / 2);
    handle.seek(frame_of_beat(3));
    let while_playing = left(&mut processor, BEAT_FRAMES);

    assert_eq!(peak(&from_stopped), 0.0, "Play after a seek sounds nothing");
    assert!(peak(&while_playing[..ONE_MS]) > INAUDIBLE, "the D2 sounding when the ruler is clicked dies away");
    let once_it_has_died_away = peak(&while_playing[LONGER_THAN_THE_RELEASE..]);
    assert_eq!(once_it_has_died_away, 0.0, "then nothing sounds: the A1 does not come back");
}

#[test]
fn seeking_into_the_middle_of_a_bass_note_that_overlaps_an_earlier_one_plays_only_the_later_note_from_the_first_sample() {
    let a1_overlapped_by_d2 = on_a_bass(vec![bass_note(A1, 0, 6), bass_note(D2, 2, 4)]);
    let d2_alone = on_a_bass(vec![bass_note(D2, 2, 4)]);

    let heard = played_from(&a1_overlapped_by_d2, frame_of_beat(3), BEAT_FRAMES);

    let alone = played_from(&d2_alone, frame_of_beat(3), BEAT_FRAMES);
    assert!(peak(&alone) > CLEARLY_HEARD, "D2 alone is heard ({})", peak(&alone));
    let apart = furthest_apart(&heard, &alone);
    assert!(apart < THE_SAME, "it is D2 alone, at its pitch, from the first sample ({apart} apart)");
}

#[test]
fn seeking_into_a_bass_chord_plays_its_lowest_note_only() {
    let chord = on_a_bass(vec![bass_note(E2, 0, 4), bass_note(A1, 0, 4), bass_note(C_SHARP_2, 0, 4)]);
    let lowest_alone = on_a_bass(vec![bass_note(A1, 0, 4)]);

    let heard = played_from(&chord, frame_of_beat(2), BEAT_FRAMES);

    let alone = played_from(&lowest_alone, frame_of_beat(2), BEAT_FRAMES);
    assert!(peak(&alone) > CLEARLY_HEARD, "A1 alone is heard ({})", peak(&alone));
    let apart = furthest_apart(&heard, &alone);
    assert!(apart < THE_SAME, "the chord is A1 alone ({apart} apart)");
}

#[test]
fn seeking_into_a_bass_chord_after_its_lowest_note_has_ended_plays_silence_on_the_track() {
    let chord_with_a_short_lowest_note = on_a_bass(vec![bass_note(A1, 0, 1), bass_note(C_SHARP_2, 0, 4), bass_note(E2, 0, 4)]);

    let heard = played_from(&chord_with_a_short_lowest_note, frame_of_beat(2), BEAT_FRAMES);

    assert_eq!(peak(&heard), 0.0, "the chord's higher notes were never heard, so they do not come in");
}

#[test]
fn after_every_cycle_wrap_into_a_bass_note_that_began_before_the_cycle_start_that_one_note_sounds() {
    let on_beats_5_and_6 = |notes| cycling_on_beats(on_a_bass(notes), 4, 6);
    let a1_overlapped_by_d2 = on_beats_5_and_6(vec![bass_note(A1, 0, 8), bass_note(D2, 1, 7)]);
    let d2_alone = on_beats_5_and_6(vec![bass_note(D2, 1, 7)]);
    let passes = PASSES_OF_THE_CYCLE * 2 * BEAT_FRAMES;

    let heard = played_from(&a1_overlapped_by_d2, frame_of_beat(4), passes);

    let alone = played_from(&d2_alone, frame_of_beat(4), passes);
    assert!(peak(&alone[passes - BEAT_FRAMES..]) > CLEARLY_HEARD, "D2 still sounds in the last pass");
    let apart = furthest_apart(&heard, &alone);
    assert!(apart < THE_SAME, "every pass is D2 alone ({apart} apart)");
}

#[test]
fn after_every_cycle_wrap_into_a_long_bass_note_a_later_one_took_over_and_ended_the_track_is_silent() {
    let long_a1_taken_over_by_d2_on_beat_2 = cycling_on_beats(on_a_bass(vec![bass_note(A1, 0, 8), bass_note(D2, 1, 1)]), 4, 6);

    let heard = played_from(&long_a1_taken_over_by_d2_on_beat_2, frame_of_beat(4), PASSES_OF_THE_CYCLE * 2 * BEAT_FRAMES);

    assert_eq!(peak(&heard), 0.0, "the A1 never comes back");
}

#[test]
fn an_edit_that_leaves_the_sounding_bass_note_in_place_does_not_restart_it() {
    let a1_over_a_long_e1 = vec![bass_note(E1, 0, 8), bass_note(A1, 1, 7)];
    let mut with_a_note_added_ahead = a1_over_a_long_e1.clone();
    with_a_note_added_ahead.push(bass_note(D2, 6, 1));
    let off_a_block_boundary = frame_of_beat(3) + OFF_CYCLE_FRAMES as u64;
    let (_, mut unedited) = playing_until(&on_a_bass(a1_over_a_long_e1.clone()), off_a_block_boundary);
    let (mut handle, mut processor) = playing_until(&on_a_bass(a1_over_a_long_e1), off_a_block_boundary);

    load_edit_as_the_ipc_layer_does(&mut handle, &on_a_bass(with_a_note_added_ahead));
    let heard = left(&mut processor, BEAT_FRAMES);

    let as_it_was = left(&mut unedited, BEAT_FRAMES);
    assert!(peak(&as_it_was) > CLEARLY_HEARD, "A1 is sounding ({})", peak(&as_it_was));
    let apart = furthest_apart(&heard, &as_it_was);
    assert!(apart < THE_SAME, "the A1 plays on as if nothing was loaded ({apart} apart)");
}

#[test]
fn a_tempo_change_that_lands_on_the_start_of_the_sounding_bass_note_does_not_strike_it_again() {
    let a1_over_a_long_e1 = on_a_bass(vec![bass_note(E1, 0, 8), bass_note(A1, 2, 4)]);
    let just_struck = frame_of_beat(2) + 1;
    let (_, mut unchanged) = playing_until(&a1_over_a_long_e1, just_struck);
    let (mut handle, mut processor) = playing_until(&a1_over_a_long_e1, just_struck);
    let faster = at_tempo(a1_over_a_long_e1, 300.0);

    load_edit_as_the_ipc_layer_does(&mut handle, &faster);
    left(&mut processor, 0);
    assert_eq!(handle.playhead_frame(), faster.frame_at_tick(2 * BEAT, SAMPLE_RATE), "the playhead lands on the A1's start");
    let heard = left(&mut processor, BEAT_FRAMES / 4);

    let as_it_was = left(&mut unchanged, BEAT_FRAMES / 4);
    assert!(peak(&as_it_was) > CLEARLY_HEARD, "A1 is sounding ({})", peak(&as_it_was));
    let apart = furthest_apart(&heard, &as_it_was);
    assert!(apart < THE_SAME, "the A1 is not struck again ({apart} apart)");
}

#[test]
fn an_edit_that_adds_a_note_starting_later_than_the_sounding_one_and_running_at_the_playhead_moves_the_track_to_it_without_a_click() {
    let a1 = bass_note(A1, 0, 8);
    let (mut handle, mut processor) = playing_until(&on_a_bass(vec![a1]), frame_of_beat(3) + OFF_CYCLE_FRAMES as u64);
    let before = left(&mut processor, OFF_CYCLE_FRAMES);

    load_edit_as_the_ipc_layer_does(&mut handle, &on_a_bass(vec![a1, bass_note(D2, 2, 4)]));
    let after = left(&mut processor, BEAT_FRAMES);

    let alike = how_alike_one_cycle_on(&after[ONCE_ITS_ATTACK_HAS_SETTLED..], D2_HZ);
    assert!(alike > REPEATS_AS_ONE_NOTE, "only D2 is heard: it repeats every cycle of D2 ({alike})");
    let a1_steady = max_step(&before);
    let d2_struck = max_step(&played_from(&on_a_bass(vec![bass_note(D2, 2, 4)]), frame_of_beat(2), BEAT_FRAMES));
    let across = max_step_across_a_load(&before, &after);
    assert!(across <= a1_steady.max(d2_struck), "a step of {across} across the edit, against {a1_steady} of A1 and {d2_struck} of D2 struck alone");
}

#[test]
fn an_edit_that_adds_a_note_which_took_over_and_ended_before_the_playhead_lets_the_sounding_bass_note_go() {
    let a1 = bass_note(A1, 0, 8);
    let (mut handle, mut processor) = playing_until(&on_a_bass(vec![a1]), frame_of_beat(3));

    load_edit_as_the_ipc_layer_does(&mut handle, &on_a_bass(vec![a1, bass_note(D2, 1, 1)]));
    let after = left(&mut processor, BEAT_FRAMES);

    assert!(peak(&after[..ONE_MS]) > INAUDIBLE, "the A1 dies away rather than stopping dead");
    assert_eq!(peak(&after[LONGER_THAN_THE_RELEASE..]), 0.0, "then the track is silent, as D2 took it over and ended");
}

const A2: u8 = 45;
const GLIDE_FRAMES: usize = GlideTime::AT_REST.ms() as usize * SAMPLE_RATE as usize / 1000;

fn a1_overlapped_on_beat_3_by_a2() -> Project {
    on_a_bass(vec![bass_note(A1, 0, 4), bass_note(A2, 2, 2)])
}

#[test]
fn seeking_onto_a_bass_note_that_overlaps_an_earlier_one_or_into_where_it_would_glide_plays_it_from_the_first_sample_with_no_glide() {
    let a2_alone = on_a_bass(vec![bass_note(A2, 2, 2)]);
    for (how, seek_to) in [("onto its start", frame_of_beat(2)), ("into where it would glide", frame_of_beat(2) + GLIDE_FRAMES as u64 / 2)] {
        let heard = played_from(&a1_overlapped_on_beat_3_by_a2(), seek_to, BEAT_FRAMES);

        let alone = played_from(&a2_alone, seek_to, BEAT_FRAMES);
        assert!(peak(&alone) > CLEARLY_HEARD, "{how}: A2 alone is heard ({})", peak(&alone));
        let apart = furthest_apart(&heard, &alone);
        assert!(apart < THE_SAME, "{how}: it is A2 alone, at its pitch, from the first sample ({apart} apart)");
    }
}

#[test]
fn clicking_the_ruler_onto_a_bass_note_that_overlaps_an_earlier_one_while_playing_strikes_it_as_if_the_two_only_touched() {
    let a1_touching_a2_on_beat_3 = on_a_bass(vec![bass_note(A1, 0, 2), bass_note(A2, 2, 2)]);
    let clicked_onto_beat_3_from_beat_2 = |project: &Project| {
        let (mut handle, mut processor) = playing_until(project, frame_of_beat(1));
        handle.seek(frame_of_beat(2));
        left(&mut processor, BEAT_FRAMES)
    };

    let heard = clicked_onto_beat_3_from_beat_2(&a1_overlapped_on_beat_3_by_a2());

    let touching = clicked_onto_beat_3_from_beat_2(&a1_touching_a2_on_beat_3);
    assert!(peak(&touching) > CLEARLY_HEARD, "A2 is heard ({})", peak(&touching));
    let apart = furthest_apart(&heard, &touching);
    assert!(apart < THE_SAME, "A2 is struck at its own pitch from the first sample, with no glide ({apart} apart)");
    let played_through = |project: &Project| played_from(project, 0, frame_of_beat(3) as usize)[frame_of_beat(2) as usize..].to_vec();
    let apart = furthest_apart(&played_through(&a1_overlapped_on_beat_3_by_a2()), &played_through(&a1_touching_a2_on_beat_3));
    assert!(apart > CLEARLY_HEARD, "the measure tells a glide apart: played through, the overlap glides ({apart} apart)");
}

#[test]
fn after_every_cycle_wrap_onto_a_bass_note_that_overlaps_an_earlier_one_it_is_struck_as_if_the_two_only_touched() {
    let on_beats_3_to_5 = |notes| cycling_on_beats(on_a_bass(notes), 2, 5);
    let passes = PASSES_OF_THE_CYCLE * 3 * BEAT_FRAMES;
    let a2_then_d2_before_the_wrap = |a1_beats| vec![bass_note(A1, 0, a1_beats), bass_note(A2, 2, 2), bass_note(D2, 4, 1)];

    let heard = played_from(&on_beats_3_to_5(a2_then_d2_before_the_wrap(4)), frame_of_beat(2), passes);

    let touching = played_from(&on_beats_3_to_5(a2_then_d2_before_the_wrap(2)), frame_of_beat(2), passes);
    assert!(peak(&touching[passes - BEAT_FRAMES..]) > CLEARLY_HEARD, "A2 still sounds in the last pass");
    let apart = furthest_apart(&heard, &touching);
    assert!(apart < THE_SAME, "every pass strikes A2 with no glide ({apart} apart)");
}

#[test]
fn an_edit_landing_on_the_start_of_a_bass_note_that_overlaps_an_earlier_one_strikes_it_as_if_the_two_only_touched() {
    let a1_touching_a2_on_beat_3 = on_a_bass(vec![bass_note(A1, 0, 2), bass_note(A2, 2, 2)]);
    let edited_on_beat_3 = |project: &Project| {
        let (mut handle, mut processor) = playing_until(project, frame_of_beat(2));
        load_edit_as_the_ipc_layer_does(&mut handle, project);
        left(&mut processor, BEAT_FRAMES)
    };

    let heard = edited_on_beat_3(&a1_overlapped_on_beat_3_by_a2());

    let touching = edited_on_beat_3(&a1_touching_a2_on_beat_3);
    assert!(peak(&touching) > CLEARLY_HEARD, "A2 is heard ({})", peak(&touching));
    let apart = furthest_apart(&heard, &touching);
    assert!(apart < THE_SAME, "A2 is struck at its own pitch from the first sample, with no glide ({apart} apart)");
}

#[test]
fn a_press_of_play_or_stop_while_the_audio_thread_runs_says_it_was_queued() {
    let (mut handle, mut processor) = engine_with(&sustained_a4());

    assert_eq!(handle.toggle(), Sent::Queued);
    render_interleaved(&mut processor, ONE_MS);
    assert_eq!(handle.toggle(), Sent::Queued);
}

#[test]
fn a_press_of_play_behind_a_full_queue_waits_its_turn_and_plays_once_the_audio_thread_has_taken_in_what_came_before() {
    let (mut handle, mut processor) = engine_with(&sustained_a4());
    for _ in 0..COMMAND_QUEUE_CAPACITY {
        handle.seek(0);
    }

    assert_eq!(handle.toggle(), Sent::Queued);
    render_interleaved(&mut processor, ONE_MS);
    assert!(!handle.is_playing());

    handle.hand_over_what_waits();
    render_interleaved(&mut processor, ONE_MS);
    assert!(handle.is_playing());
}

#[test]
fn the_sound_has_not_stopped_while_the_audio_thread_runs() {
    let (mut handle, mut processor) = engine_with(&sustained_a4());
    let now = Instant::now();
    assert!(!handle.sound_stopped_at(now));

    render_interleaved(&mut processor, ONE_MS);

    assert!(!handle.sound_stopped_at(now + STALLED_AFTER));
}

#[test]
fn the_sound_has_stopped_once_the_audio_thread_has_not_run_for_the_stall_time() {
    let (mut handle, _never_runs) = engine_with(&sustained_a4());
    let now = Instant::now();

    assert!(!handle.sound_stopped_at(now));
    assert!(handle.sound_stopped_at(now + STALLED_AFTER));
}

#[test]
fn the_sound_that_stopped_has_not_stopped_once_the_audio_thread_runs_again() {
    let (mut handle, mut processor) = engine_with(&sustained_a4());
    let stalled = Instant::now() + STALLED_AFTER;
    assert!(handle.sound_stopped_at(stalled));

    render_interleaved(&mut processor, ONE_MS);

    assert!(!handle.sound_stopped_at(stalled + ONE_MS_LATER));
}
