use saw_core::{Automated, Clip, Command, CurveEdit, MASTER_AT_REST, Note, Output, Pad, Project, ReverbPart, Sound, StripKey, StripSetting, TimeSignature, TrackId, TrackSetting};
use saw_engine::{
    AudioRegion, RENDER_SAMPLE_RATE, Render, SampleBuffer, Instrument, Sequence, SinePerNote, Stereo, create_engine, most_frames_a_stem_runs, render_reverb_stem, render_reverb_stem_into, render_reverb_stem_playing_through_into, render_stem, render_stem_into, render_stem_playing_through_into,
    render_stems, render_to_the_end, render_to_the_end_through, BusId, Effect, HeardLater, PlayingThrough, ScaledAndRaised,
};

use crate::counting::{MIB, most_bytes_held_while};

const BAR: u64 = 3_840;
const QUARTER: u64 = BAR / 4;
const EIGHT_BARS: u32 = 8;
const FULL: u8 = 127;
const A1: u8 = 33;
const C2: u8 = 36;
const A4: u8 = 69;
const C5: u8 = 72;
const C_SHARP_5: u8 = 73;
const AUDIBLE: f32 = 1e-2;
const BAR_FRAMES_AT_120_BPM: usize = 2 * RENDER_SAMPLE_RATE as usize;
const QUARTER_FRAMES_AT_120_BPM: usize = BAR_FRAMES_AT_120_BPM / 4;
const PROJECT_END_FRAME: usize = EIGHT_BARS as usize * BAR_FRAMES_AT_120_BPM;
const SYNTH_RELEASE_FRAMES: usize = RENDER_SAMPLE_RATE as usize * 8 / 100;
const BASS_RELEASE_FRAMES: usize = RENDER_SAMPLE_RATE as usize * 6 / 100;
const ROUNDS_TO_ZERO_IN_24_BITS: f32 = 0.5 / 8_388_607.0;
const RING_OUT_BLOCK_FRAMES: usize = 256;
const A_TENTH_OF_A_SECOND: usize = RENDER_SAMPLE_RATE as usize / 10;
const LONGEST_RING_OUT_FRAMES: usize = 4 * RENDER_SAMPLE_RATE as usize;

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

fn sounds_in_its_first_quarter(render: &Render) -> bool {
    heard_from(render, 0, QUARTER_FRAMES_AT_120_BPM) > AUDIBLE
}

#[test]
fn a_project_cycling_bars_1_to_2_of_8_renders_all_8_bars_with_the_notes_after_the_cycle_heard() {
    let synth_notes_past_the_cycle = vec![Note::new(A4, bar(3), QUARTER, FULL), Note::new(C5, bar(8), QUARTER, FULL)];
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
    let held_from_bar_8_for_four_bars = vec![Note::new(A4, bar(8), 4 * BAR, FULL)];
    let project = with_notes(eight_bars_at_120_bpm_cycling(1, 3), Sound::Synth, held_from_bar_8_for_four_bars);

    assert_released_at_the_end_and_rung_out_within(&render_to_the_end(&project, &[]), SYNTH_RELEASE_FRAMES);
}

#[test]
fn a_bass_note_played_one_at_a_time_and_held_past_the_projects_end_is_released_there_too() {
    let held_from_bar_8_for_four_bars = vec![Note::new(A1, bar(8), 4 * BAR, FULL)];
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

const MODERATE: u8 = 64;
const ROUNDING: f32 = 1e-5;
const FULL_SCALE: f32 = 1.0;

struct ThreeTracks {
    project: Project,
    synth: TrackId,
    bass: TrackId,
    drums: TrackId,
}

fn synth_bass_and_drums_well_below_full_scale() -> ThreeTracks {
    let mut project = eight_bars_at_120_bpm_cycling(1, 3);
    let synth_chord_in_bar_1 = vec![Note::new(A4, bar(1), BAR, MODERATE), Note::new(C_SHARP_5, bar(1), BAR, MODERATE)];
    let synth = add_track_with_notes(&mut project, Sound::Synth, synth_chord_in_bar_1);
    let bass_in_bar_1_and_held_past_the_end = vec![Note::new(A1, bar(1), 2 * QUARTER, MODERATE), Note::new(C2, bar(8), 4 * BAR, MODERATE)];
    let bass = add_track_with_notes(&mut project, Sound::Bass, bass_in_bar_1_and_held_past_the_end);
    let kicks_through_bars_4_and_5 = (0..8).map(|beat| Note::new(Pad::Kick.pitch(), bar(4) + beat * QUARTER, QUARTER, MODERATE)).collect();
    let drums = add_track_with_notes(&mut project, Sound::DrumKit, kicks_through_bars_4_and_5);
    ThreeTracks { project, synth, bass, drums }
}

fn padded_to(render: &Render, frames: usize) -> Vec<Stereo> {
    let mut padded = render.frames.clone();
    padded.resize(frames, Stereo::SILENCE);
    padded
}

fn furthest_apart(a: &[Stereo], b: &[Stereo]) -> f32 {
    assert_eq!(a.len(), b.len(), "the two renders are the same length");
    a.iter().zip(b).fold(0.0f32, |most, (a, b)| most.max((a.left - b.left).abs()).max((a.right - b.right).abs()))
}

#[test]
fn the_stems_of_three_tracks_below_full_scale_sum_to_the_whole_render() {
    let ThreeTracks { project, synth, bass, drums } = synth_bass_and_drums_well_below_full_scale();

    let whole = render_to_the_end(&project, &[]);
    let stems = [synth, bass, drums].map(|track| render_stem(&project, track, &[]));

    assert!(peak(&whole.frames) < FULL_SCALE, "the limiter leaves the mix alone at {}", peak(&whole.frames));
    let frames = stems.iter().map(|stem| stem.frames.len()).chain([whole.frames.len()]).max().unwrap_or(0);
    let padded = stems.each_ref().map(|stem| padded_to(stem, frames));
    let summed: Vec<Stereo> = (0..frames).map(|frame| padded.iter().map(|stem| stem[frame]).sum()).collect();
    let apart = furthest_apart(&summed, &padded_to(&whole, frames));
    assert!(apart < ROUNDING, "the stems summed are {apart} from the whole render at most");
    let [synth_stem, bass_stem, drum_stem] = &stems;
    assert!(sounds_in_its_first_quarter(synth_stem));
    assert!(sounds_in_its_first_quarter(bass_stem));
    assert_eq!(heard_from(drum_stem, 0, frame_of_bar(4)), 0.0, "the drums' stem holds no synth or bass");
    assert_eq!(heard_from(synth_stem, frame_of_bar(4), BAR_FRAMES_AT_120_BPM), 0.0, "the synth's stem holds no kick");
}

#[test]
fn stems_are_padded_with_silence_to_the_longest_so_all_are_one_length() {
    let ThreeTracks { project, synth, bass, drums } = synth_bass_and_drums_well_below_full_scale();
    let alone = [synth, bass, drums].map(|track| render_stem(&project, track, &[]));
    let longest = alone.iter().map(|stem| stem.frames.len()).max().unwrap_or(0);
    assert!(alone.iter().any(|stem| stem.frames.len() < longest), "the bass held past the end rings out longer than the others");

    let stems = render_stems(&project, &[synth, bass, drums], &[]);

    let padded: Vec<Render> = alone.iter().map(|stem| Render { sample_rate: stem.sample_rate, frames: padded_to(stem, longest) }).collect();
    assert_eq!(stems, padded);
}

fn set_on_project(project: &mut Project, track: TrackId, setting: TrackSetting) {
    project.set_track_setting(track, setting).expect("the setting is one a track can have");
}

#[test]
fn a_muted_tracks_stem_is_heard_as_if_unmuted_and_soloing_another_track_does_not_silence_it() {
    let ThreeTracks { mut project, synth, drums, .. } = synth_bass_and_drums_well_below_full_scale();
    let unmuted = render_stem(&project, synth, &[]);

    set_on_project(&mut project, synth, TrackSetting::Muted(true));
    let muted = render_stem(&project, synth, &[]);
    set_on_project(&mut project, synth, TrackSetting::Muted(false));
    set_on_project(&mut project, drums, TrackSetting::Soloed(true));
    let another_soloed = render_stem(&project, synth, &[]);

    assert!(sounds_in_its_first_quarter(&unmuted));
    assert_eq!(muted, unmuted, "muted");
    assert_eq!(another_soloed, unmuted, "the drums soloed");
}

const HALF_WAY_UP_THE_FADER: f32 = 0.5;
const A_QUARTER_OF_FULL_LEVEL: f32 = 0.25;

#[test]
fn a_track_half_way_up_its_fader_is_heard_in_its_stem_at_the_level_playback_gives_it() {
    let ThreeTracks { mut project, synth, bass, drums } = synth_bass_and_drums_well_below_full_scale();
    let at_the_top = render_stem(&project, synth, &[]);
    set_on_project(&mut project, synth, TrackSetting::Volume(HALF_WAY_UP_THE_FADER));

    let stem = render_stem(&project, synth, &[]);
    set_on_project(&mut project, bass, TrackSetting::Muted(true));
    set_on_project(&mut project, drums, TrackSetting::Muted(true));
    let played_with_the_others_muted = render_to_the_end(&project, &[]);

    let frames = stem.frames.len().max(played_with_the_others_muted.frames.len());
    let apart = furthest_apart(&padded_to(&stem, frames), &padded_to(&played_with_the_others_muted, frames));
    assert!(apart < ROUNDING, "the stem is {apart} from playback at most");
    let quarter_of_the_top = A_QUARTER_OF_FULL_LEVEL * peak(&at_the_top.frames);
    assert!((peak(&stem.frames) - quarter_of_the_top).abs() < ROUNDING, "a peak of {} against {quarter_of_the_top}", peak(&stem.frames));
}

const TONE_HZ: f32 = 220.0;
const A_FRAME_LATER_IN_THE_TONE: usize = 1;

fn full_scale_tone(frames: usize) -> SampleBuffer {
    let at = |frame: usize| (std::f32::consts::TAU * TONE_HZ * frame as f32 / RENDER_SAMPLE_RATE as f32).sin();
    SampleBuffer::new((0..frames).map(|frame| Stereo::centred(at(frame))).collect::<Vec<Stereo>>())
}

fn the_tone_from_bar_1(track: TrackId, tone: &SampleBuffer, source_start: usize) -> AudioRegion {
    let source_frames = tone.frames().len() - source_start;
    AudioRegion { track, start_tick: bar(1), end_tick: bar(2), buffer: tone.clone(), source_start, source_frames, repeat: false }
}

#[test]
fn the_stem_of_a_track_playing_a_full_scale_tone_twice_over_is_held_within_full_scale() {
    let mut project = eight_bars_at_120_bpm_cycling(1, 3);
    let imported = project.add_track("Imported");
    let tone = full_scale_tone(BAR_FRAMES_AT_120_BPM);
    let twice_over = [the_tone_from_bar_1(imported, &tone, 0), the_tone_from_bar_1(imported, &tone, A_FRAME_LATER_IN_THE_TONE)];

    let stem = render_stem(&project, imported, &twice_over);

    let unlimited = 2.0 * peak(tone.frames());
    assert!(unlimited > FULL_SCALE, "unlimited, the track reaches {unlimited}");
    assert!(stem.frames.iter().all(|frame| frame.left.is_finite() && frame.right.is_finite()));
    assert!(peak(&stem.frames) <= FULL_SCALE, "the stem peaks at {}", peak(&stem.frames));
    assert!(peak(&stem.frames) >= FULL_SCALE - ROUNDING, "the limiter holds the stem at full scale, not below it");
    let (heard, alone) = (average_level(&stem.frames[..BAR_FRAMES_AT_120_BPM]), average_level(tone.frames()));
    assert!(heard > alone, "both regions are heard: on average {heard} against {alone} for the tone once");
}

fn average_level(frames: &[Stereo]) -> f32 {
    frames.iter().map(|frame| frame.left.abs() + frame.right.abs()).sum::<f32>() / (2 * frames.len()) as f32
}

#[test]
fn a_stem_holds_no_audio_of_another_track_handed_in_with_its_own() {
    let mut project = eight_bars_at_120_bpm_cycling(1, 3);
    let (imported, other) = (project.add_track("Imported"), project.add_track("Other"));
    let tone = full_scale_tone(BAR_FRAMES_AT_120_BPM);
    let its_own = the_tone_from_bar_1(imported, &tone, 0);
    let every_tracks = [its_own.clone(), the_tone_from_bar_1(other, &tone, A_FRAME_LATER_IN_THE_TONE)];

    let stem = render_stem(&project, imported, &every_tracks);

    assert_eq!(stem, render_stem(&project, imported, &[its_own]));
    let the_others_stem = render_stem(&project, other, &every_tracks);
    assert!(sounds_in_its_first_quarter(&the_others_stem), "the other's audio is there to leave out");
}

const PLAYBACK_BLOCK_FRAMES: usize = 512;
const TWO_CHANNELS: usize = 2;
const PANNED_LEFT_A_LITTLE: i8 = -30;
const AS_PLAYED: f32 = 1e-6;

fn a_synth_beside_a_turned_down_panned_track() -> (Project, TrackId) {
    let mut project = eight_bars_at_120_bpm_cycling(1, EIGHT_BARS + 1);
    add_track_with_notes(&mut project, Sound::Synth, vec![Note::new(A4, 0, BAR, FULL)]);
    let notes = vec![Note::new(C5, 0, 2 * BAR, FULL), Note::new(C_SHARP_5, QUARTER + 5, QUARTER, FULL), Note::new(A1, BAR + 3, QUARTER, FULL)];
    let through = add_track_with_notes(&mut project, Sound::Synth, notes);
    set_on_project(&mut project, through, TrackSetting::Volume(0.7));
    project.apply(Command::SetTrackPan { track: through, pan: PANNED_LEFT_A_LITTLE }).unwrap();
    (project, through)
}

fn played_back_through_sines(project: &Project, track: TrackId, frames: usize) -> Vec<Stereo> {
    played_back(Sequence::from_project(project, RENDER_SAMPLE_RATE), vec![(track, Box::new(SinePerNote::new(RENDER_SAMPLE_RATE)))], frames)
}

fn played_back(sequence: Sequence, instruments: Vec<(TrackId, Box<dyn Instrument>)>, frames: usize) -> Vec<Stereo> {
    let (mut handle, mut processor) = create_engine(RENDER_SAMPLE_RATE);
    for (track, instrument) in instruments {
        handle.play_through(track, instrument);
    }
    handle.load(sequence);
    handle.play();
    let mut out = vec![0.0; frames * TWO_CHANNELS];
    for block in out.chunks_mut(PLAYBACK_BLOCK_FRAMES * TWO_CHANNELS) {
        processor.process(block, TWO_CHANNELS);
    }
    out.chunks(TWO_CHANNELS).map(|frame| Stereo { left: frame[0], right: frame[1] }).collect()
}

#[test]
fn an_offline_render_plays_a_tracks_instrument_as_playback_does() {
    let (project, through) = a_synth_beside_a_turned_down_panned_track();
    let two_bars = 2 * BAR_FRAMES_AT_120_BPM;
    let render = render_to_the_end_through(&project, &[], PlayingThrough::instruments(vec![(through, Box::new(SinePerNote::new(RENDER_SAMPLE_RATE)))]));
    let played = played_back_through_sines(&project, through, two_bars);

    let built_in = render_to_the_end(&project, &[]);
    assert!(furthest_apart(&render.frames[..two_bars], &built_in.frames[..two_bars]) > AUDIBLE, "the instrument is heard, not the built-in sound");
    assert!(furthest_apart(&render.frames[A_TENTH_OF_A_SECOND..two_bars], &played[A_TENTH_OF_A_SECOND..]) <= AS_PLAYED);
}

#[test]
fn a_stem_handed_over_a_block_at_a_time_is_the_stem_rendered_whole() {
    let ThreeTracks { project, synth, bass, drums } = synth_bass_and_drums_well_below_full_scale();

    for track in [synth, bass, drums] {
        let mut handed_over = Vec::new();
        let frames = render_stem_into(&project, track, &[], |block| {
            assert!(block.len() <= RING_OUT_BLOCK_FRAMES);
            handed_over.extend_from_slice(block);
            Ok::<(), ()>(())
        });

        assert_eq!(frames, Ok(handed_over.len() as u64));
        assert_eq!(handed_over, render_stem(&project, track, &[]).frames);
    }
}

#[test]
fn a_stem_handed_over_a_block_at_a_time_holds_a_few_blocks_however_long_the_song() {
    let mut project = with_notes(eight_bars_at_120_bpm_cycling(1, 3), Sound::Bass, vec![Note::new(A1, bar(1), BAR, MODERATE)]);
    project.apply(Command::SetLength { bars: 120 }).unwrap();
    let bass = project.tracks()[0].id;
    let held_whole = 120 * BAR_FRAMES_AT_120_BPM * std::mem::size_of::<Stereo>();

    let (frames, most_held) = most_bytes_held_while(|| render_stem_into(&project, bass, &[], |_| Ok::<(), ()>(())).unwrap());

    assert!(frames >= 120 * BAR_FRAMES_AT_120_BPM as u64);
    assert!(most_held < 4 * MIB, "{most_held} bytes held at most, where the whole stem is {held_whole}");
}

#[test]
fn a_stem_runs_at_most_the_songs_length_and_the_longest_ring_out() {
    let ThreeTracks { project, synth, bass, drums } = synth_bass_and_drums_well_below_full_scale();

    let most = most_frames_a_stem_runs(&project);

    assert_eq!(most, (PROJECT_END_FRAME + LONGEST_RING_OUT_FRAMES) as u64);
    assert!([synth, bass, drums].iter().all(|&track| render_stem(&project, track, &[]).frames.len() as u64 <= most));
}

const HARD_LEFT: i8 = -100;
const HALF_RIGHT: i8 = 50;
const SENT_ALL: u8 = 100;
const MASTER_HALF_WAY: u8 = 50;

fn pan(project: &mut Project, track: TrackId, pan: i8) {
    project.apply(Command::SetTrackPan { track, pan }).expect("the pan is on the slider");
}

fn sent_all_to_the_reverb_with_the_master_half_way(project: &mut Project, track: TrackId) {
    send(project, track, SENT_ALL);
    project.apply(Command::SetMasterVolume { percent: MASTER_HALF_WAY }).expect("the master is 0 to 100");
}

fn left_side(frames: &[Stereo]) -> Vec<Stereo> {
    frames.iter().map(|frame| Stereo { right: 0.0, ..*frame }).collect()
}

fn right_side(frames: &[Stereo]) -> Vec<Stereo> {
    frames.iter().map(|frame| Stereo { left: 0.0, ..*frame }).collect()
}

#[test]
fn a_track_panned_hard_left_gives_a_stem_whose_right_side_is_silent() {
    let ThreeTracks { mut project, synth, .. } = synth_bass_and_drums_well_below_full_scale();
    pan(&mut project, synth, HARD_LEFT);

    let stem = render_stem(&project, synth, &[]);

    assert!(peak(&left_side(&stem.frames)) > AUDIBLE, "the left side is heard");
    assert!(stem.frames.iter().all(|frame| frame.right == 0.0), "the right side is silent");
}

fn half_scale_tone(frames: usize) -> SampleBuffer {
    SampleBuffer::new(full_scale_tone(frames).frames().iter().map(|frame| *frame * 0.5).collect::<Vec<Stereo>>())
}

#[test]
fn an_audio_track_panned_right_gives_a_stem_balanced_as_playback_balances_it() {
    let mut project = eight_bars_at_120_bpm_cycling(1, 3);
    let imported = project.add_track("Imported");
    pan(&mut project, imported, HALF_RIGHT);
    let regions = [the_tone_from_bar_1(imported, &half_scale_tone(BAR_FRAMES_AT_120_BPM), 0)];

    let stem = render_stem(&project, imported, &regions);
    let played = played_back(Sequence::from_project_with_audio(&project, RENDER_SAMPLE_RATE, &regions), Vec::new(), BAR_FRAMES_AT_120_BPM);

    let heard = A_TENTH_OF_A_SECOND..BAR_FRAMES_AT_120_BPM;
    assert!(furthest_apart(&stem.frames[heard.clone()], &played[heard.clone()]) <= AS_PLAYED, "the stem is balanced as playback is");
    let (left, right) = (peak(&left_side(&stem.frames[heard.clone()])), peak(&right_side(&stem.frames[heard])));
    assert!(AUDIBLE < left && left < right, "the left side, {left}, is turned down towards the right, {right}");
}

#[test]
fn a_centred_tracks_stem_is_the_track_alone_rendered_as_it_was_before_stems_carried_the_mix() {
    let ThreeTracks { project, synth, bass, drums } = synth_bass_and_drums_well_below_full_scale();
    for track in [synth, bass, drums] {
        assert_eq!(render_stem(&project, track, &[]), render_to_the_end(&project.track_alone(track), &[]), "{track:?}");
    }
}

#[test]
fn a_tracks_stem_holds_no_reverb_whatever_its_send_and_is_the_same_whatever_the_master_volume() {
    let ThreeTracks { mut project, synth, .. } = synth_bass_and_drums_well_below_full_scale();
    let dry_at_the_top = render_stem(&project, synth, &[]);
    sent_all_to_the_reverb_with_the_master_half_way(&mut project, synth);

    let stem = render_stem(&project, synth, &[]);

    assert_eq!(stem, dry_at_the_top);
    let played = render_to_the_end(&project.track_alone(synth), &[]);
    assert!(furthest_apart(&padded_to(&played, stem.frames.len()), &stem.frames) > AUDIBLE, "the send and the master are heard in playback");
}

#[test]
fn a_stem_handed_over_a_block_at_a_time_is_dry_and_before_the_master_too() {
    let ThreeTracks { mut project, synth, .. } = synth_bass_and_drums_well_below_full_scale();
    sent_all_to_the_reverb_with_the_master_half_way(&mut project, synth);
    let mut handed_over = Vec::new();

    render_stem_into(&project, synth, &[], |block| {
        handed_over.extend_from_slice(block);
        Ok::<(), ()>(())
    })
    .unwrap();

    assert_eq!(handed_over, render_stem(&project, synth, &[]).frames);
}

const SENT_HALF: u8 = 50;
const A_LITTLE_LEFT: i8 = -40;

fn send(project: &mut Project, track: TrackId, send: u8) {
    project.apply(Command::SetTrackSend { track, send }).expect("a send is 0 to 100");
}

fn reverb_stem_of_every_track(project: &Project) -> Render {
    let every_track: Vec<TrackId> = project.tracks().iter().map(|track| track.id).collect();
    render_reverb_stem(project, &every_track, &[])
}

#[test]
fn a_track_sending_to_the_reverb_leaves_its_own_stem_dry_and_its_tail_rings_on_in_the_reverb_stem() {
    let ThreeTracks { mut project, synth, .. } = synth_bass_and_drums_well_below_full_scale();
    let dry = render_stem(&project, synth, &[]);
    send(&mut project, synth, SENT_ALL);

    let stem = render_stem(&project, synth, &[]);
    let reverb = reverb_stem_of_every_track(&project);

    assert_eq!(stem, dry, "the track's own stem holds none of the reverb");
    let after_the_chord_has_died = frame_of_bar(2) + SYNTH_RELEASE_FRAMES + RING_OUT_BLOCK_FRAMES;
    assert_eq!(heard_from(&stem, after_the_chord_has_died, A_TENTH_OF_A_SECOND), 0.0, "the dry chord has died away");
    assert!(heard_from(&reverb, after_the_chord_has_died, A_TENTH_OF_A_SECOND) > AUDIBLE / 10.0, "the reverb's tail is still heard");
}

#[test]
fn the_reverb_stem_holds_none_of_the_dry_tracks_so_with_the_mix_at_0_it_is_silent_from_its_first_frame() {
    let ThreeTracks { mut project, synth, .. } = synth_bass_and_drums_well_below_full_scale();
    send(&mut project, synth, SENT_ALL);
    project.apply(Command::SetReverb { part: ReverbPart::Mix, percent: 0 }).expect("the mix is 0 to 100");

    let reverb = reverb_stem_of_every_track(&project);

    assert_eq!(peak(&reverb.frames), 0.0, "with the reverb's mix down, nothing is left to hear");
}

#[test]
fn a_tracks_send_feeds_the_reverb_stem_whether_it_is_muted_or_another_track_is_soloed_and_whatever_the_master_volume() {
    let ThreeTracks { mut project, synth, drums, .. } = synth_bass_and_drums_well_below_full_scale();
    send(&mut project, synth, SENT_ALL);
    let heard = reverb_stem_of_every_track(&project);

    set_on_project(&mut project, synth, TrackSetting::Muted(true));
    set_on_project(&mut project, drums, TrackSetting::Soloed(true));
    project.apply(Command::SetMasterVolume { percent: MASTER_HALF_WAY }).expect("the master is 0 to 100");

    assert!(peak(&heard.frames) > AUDIBLE);
    assert_eq!(reverb_stem_of_every_track(&project), heard);
}

#[test]
fn every_stem_with_the_reverb_stem_sums_to_the_whole_render_before_the_master_below_the_limiter() {
    let ThreeTracks { mut project, synth, bass, drums } = synth_bass_and_drums_well_below_full_scale();
    send(&mut project, synth, SENT_ALL);
    send(&mut project, drums, SENT_HALF);
    pan(&mut project, bass, A_LITTLE_LEFT);
    set_on_project(&mut project, bass, TrackSetting::Volume(HALF_WAY_UP_THE_FADER));

    let whole = render_to_the_end(&project, &[]);
    let mut stems = render_stems(&project, &[synth, bass, drums], &[]);
    stems.push(reverb_stem_of_every_track(&project));

    assert!(peak(&whole.frames) < FULL_SCALE, "the limiter leaves the mix alone at {}", peak(&whole.frames));
    let frames = stems.iter().map(|stem| stem.frames.len()).chain([whole.frames.len()]).max().unwrap_or(0);
    let padded: Vec<Vec<Stereo>> = stems.iter().map(|stem| padded_to(stem, frames)).collect();
    let summed: Vec<Stereo> = (0..frames).map(|frame| padded.iter().map(|stem| stem[frame]).sum()).collect();
    let apart = furthest_apart(&summed, &padded_to(&whole, frames));
    assert!(apart < ROUNDING, "the stems summed are {apart} from the whole render at most");
}

#[test]
fn a_reverb_stem_handed_over_a_block_at_a_time_is_the_one_rendered_whole() {
    let ThreeTracks { mut project, synth, bass, drums } = synth_bass_and_drums_well_below_full_scale();
    send(&mut project, synth, SENT_ALL);
    let mut handed_over = Vec::new();

    render_reverb_stem_into(&project, &[synth, bass, drums], &[], |block| {
        handed_over.extend_from_slice(block);
        Ok::<(), ()>(())
    })
    .unwrap();

    assert_eq!(handed_over, reverb_stem_of_every_track(&project).frames);
}

fn sines() -> Box<dyn Instrument> {
    Box::new(SinePerNote::new(RENDER_SAMPLE_RATE))
}

fn handed_over(render_into: impl FnOnce(&mut dyn FnMut(&[Stereo]) -> Result<(), ()>) -> Result<u64, ()>) -> Render {
    let mut frames = Vec::new();
    render_into(&mut |block| {
        frames.extend_from_slice(block);
        Ok(())
    })
    .unwrap();
    Render { sample_rate: RENDER_SAMPLE_RATE, frames }
}

#[test]
fn a_track_playing_through_its_instrument_sends_what_the_instrument_plays_into_the_reverb_stem_and_the_stems_still_sum_to_the_whole() {
    let ThreeTracks { mut project, synth, bass, drums } = synth_bass_and_drums_well_below_full_scale();
    send(&mut project, synth, SENT_ALL);
    let every_track = [synth, bass, drums];

    let whole = render_to_the_end_through(&project, &[], PlayingThrough::instruments(vec![(synth, sines())]));
    let synth_stem = handed_over(|put| render_stem_playing_through_into(&project, synth, &[], PlayingThrough::instruments(vec![(synth, sines())]), put));
    let reverb = handed_over(|put| render_reverb_stem_playing_through_into(&project, &every_track, &[], PlayingThrough::instruments(vec![(synth, sines())]), put));
    let stems = [synth_stem, render_stem(&project, bass, &[]), render_stem(&project, drums, &[]), reverb.clone()];

    let built_in = reverb_stem_of_every_track(&project);
    let heard = BAR_FRAMES_AT_120_BPM;
    assert!(furthest_apart(&reverb.frames[..heard], &built_in.frames[..heard]) > AUDIBLE / 10.0, "the reverb holds the instrument, not the built-in sound");
    assert!(peak(&whole.frames) < FULL_SCALE, "the limiter leaves the mix alone at {}", peak(&whole.frames));
    let frames = stems.iter().map(|stem| stem.frames.len()).chain([whole.frames.len()]).max().unwrap_or(0);
    let padded: Vec<Vec<Stereo>> = stems.iter().map(|stem| padded_to(stem, frames)).collect();
    let summed: Vec<Stereo> = (0..frames).map(|frame| padded.iter().map(|stem| stem[frame]).sum()).collect();
    let apart = furthest_apart(&summed, &padded_to(&whole, frames));
    assert!(apart < ROUNDING, "the stems summed are {apart} from the whole render at most");
}

const SOFT: u8 = 60;
const HALF_ON_THE_FADER: f32 = 0.5;
const HALVED: ScaledAndRaised = ScaledAndRaised { scaled_by: 0.5, then_raised_by: 0.0 };
const A_LATENT_EFFECTS_FRAMES: usize = 300;

struct OnABus {
    project: Project,
    straight_to_the_master: Project,
    track: TrackId,
    bus: saw_core::BusId,
}

impl OnABus {
    fn in_the_engine(&self) -> BusId {
        BusId(self.bus.0)
    }

    fn with_strings_on_the_master(mut self) -> OnABus {
        let strings = vec![Note::new(C5, bar(1) + QUARTER, BAR, SOFT)];
        add_track_with_notes(&mut self.project, Sound::Strings, strings.clone());
        add_track_with_notes(&mut self.straight_to_the_master, Sound::Strings, strings);
        self
    }
}

fn a_synth_on_a_bus() -> OnABus {
    let straight_to_the_master = with_notes(eight_bars_at_120_bpm_cycling(1, 3), Sound::Synth, vec![Note::new(A4, bar(1) + QUARTER, BAR, SOFT)]);
    let track = straight_to_the_master.tracks()[0].id;
    let mut project = straight_to_the_master.clone();
    project.apply(Command::AddBus { name: "Keys".into() }).expect("a first bus is room enough");
    let made = project.buses()[0].id;
    project.apply(Command::RouteTrack { track, output: Output::Bus(made) }).expect("the bus is in the project");
    OnABus { project, straight_to_the_master, track, bus: made }
}

fn through_the_bus(bus: BusId, effects: Vec<Box<dyn Effect>>) -> PlayingThrough {
    PlayingThrough { bus_effects: vec![(bus, effects)], ..PlayingThrough::default() }
}

fn halved_on(bus: BusId) -> PlayingThrough {
    through_the_bus(bus, vec![Box::new(HALVED)])
}

fn to_the_projects_end(render: &Render) -> &[Stereo] {
    &render.frames[..PROJECT_END_FRAME]
}

fn scaled_frames(frames: &[Stereo], by: f32) -> Vec<Stereo> {
    frames.iter().map(|frame| Stereo { left: frame.left * by, right: frame.right * by }).collect()
}

fn the_stem_handed_over(project: &Project, track: TrackId, through: PlayingThrough) -> Render {
    handed_over(|put| render_stem_playing_through_into(project, track, &[], through, put))
}

#[test]
fn a_buses_effect_and_fader_are_heard_in_the_mixdown_and_in_no_stem() {
    let mut on_a_bus = a_synth_on_a_bus();
    on_a_bus.project.set_bus_setting(on_a_bus.bus, StripSetting::Volume(HALF_ON_THE_FADER)).expect("half way is on the fader");
    let straight = render_to_the_end(&on_a_bus.straight_to_the_master, &[]);

    let mixdown = render_to_the_end_through(&on_a_bus.project, &[], halved_on(on_a_bus.in_the_engine()));
    let stem = the_stem_handed_over(&on_a_bus.project, on_a_bus.track, halved_on(on_a_bus.in_the_engine()));

    assert!(peak(to_the_projects_end(&straight)) > AUDIBLE);
    assert!(furthest_apart(to_the_projects_end(&mixdown), &scaled_frames(to_the_projects_end(&straight), HALVED.scaled_by * saw_core::level_of_the_fader(HALF_ON_THE_FADER))) < ROUNDING);
    assert_eq!(stem, render_stem(&on_a_bus.straight_to_the_master, on_a_bus.track, &[]));
}

#[test]
fn a_muted_bus_leaves_the_mixdown_silent_with_its_tracks_sends_to_another_bus_and_the_reverb() {
    let mut on_a_bus = a_synth_on_a_bus();
    on_a_bus.project.apply(Command::AddBus { name: "Other".into() }).expect("a second bus is room enough");
    let other = on_a_bus.project.buses()[1].id;
    on_a_bus.project.apply(Command::AddSend { strip: StripKey::Track(on_a_bus.track), place: 0, bus: other, amount: SENT_ALL }).expect("the bus is in the project");
    send(&mut on_a_bus.project, on_a_bus.track, SENT_ALL);
    assert!(peak(&render_to_the_end(&on_a_bus.project, &[]).frames) > AUDIBLE);

    on_a_bus.project.set_bus_setting(on_a_bus.bus, StripSetting::Muted(true)).expect("a bus can be muted");

    assert_eq!(peak(&render_to_the_end(&on_a_bus.project, &[]).frames), 0.0);
}

#[test]
fn a_bus_panned_hard_left_leaves_the_mixdowns_right_side_silent_and_its_tracks_stem_centred() {
    let mut on_a_bus = a_synth_on_a_bus();
    on_a_bus.project.apply(Command::SetBusPan { bus: on_a_bus.bus, pan: -100 }).expect("hard left is on the slider");

    let mixdown = render_to_the_end(&on_a_bus.project, &[]);
    let stem = render_stem(&on_a_bus.project, on_a_bus.track, &[]);

    assert!(peak(&left_side(&mixdown.frames)) > AUDIBLE);
    assert_eq!(peak(&right_side(&mixdown.frames)), 0.0);
    assert_eq!(stem, render_stem(&on_a_bus.straight_to_the_master, on_a_bus.track, &[]));
}

#[test]
fn a_track_on_a_bus_with_a_latent_effect_is_in_line_in_the_mixdown_with_a_track_on_the_master() {
    let on_a_bus = a_synth_on_a_bus().with_strings_on_the_master();
    let straight = render_to_the_end(&on_a_bus.straight_to_the_master, &[]);

    let mixdown = render_to_the_end_through(&on_a_bus.project, &[], through_the_bus(on_a_bus.in_the_engine(), vec![Box::new(HeardLater::by(A_LATENT_EFFECTS_FRAMES))]));

    assert!(furthest_apart(to_the_projects_end(&mixdown), to_the_projects_end(&straight)) < ROUNDING);
}

const ONLY_A_QUARTER: ScaledAndRaised = ScaledAndRaised { scaled_by: 0.0, then_raised_by: 0.25 };
const ONLY_EIGHT_TIMES_FULL_SCALE: ScaledAndRaised = ScaledAndRaised { scaled_by: 0.0, then_raised_by: 8.0 };
const HALF_WAY_ON_THE_MASTER: u8 = 50;

fn a_soft_synth() -> (Project, TrackId) {
    let project = with_notes(eight_bars_at_120_bpm_cycling(1, 3), Sound::Synth, vec![Note::new(A4, bar(1) + QUARTER, BAR, SOFT)]);
    let track = project.tracks()[0].id;
    (project, track)
}

fn through_the_master(effect: impl Effect + 'static) -> PlayingThrough {
    PlayingThrough { master_effects: vec![Box::new(effect)], ..PlayingThrough::default() }
}

fn with_the_master_faded_out_over(mut project: Project, from: u64, to: u64) -> Project {
    for (tick, value) in [(from, f32::from(MASTER_AT_REST)), (to, 0.0)] {
        project.apply(Command::EditCurve { of: Automated::MasterVolume, edit: CurveEdit::Add { tick, value } }).expect("a point on the master curve");
    }
    project
}

fn with_the_master_at(mut project: Project, percent: u8) -> Project {
    project.apply(Command::SetMasterVolume { percent }).expect("the master fader runs 0 to 100");
    project
}

#[test]
fn a_master_effect_is_heard_in_the_mixdown_and_in_no_stem() {
    let (project, track) = a_soft_synth();
    let dry = render_to_the_end(&project, &[]);

    let mixdown = render_to_the_end_through(&project, &[], through_the_master(HALVED));
    let stem = the_stem_handed_over(&project, track, through_the_master(HALVED));

    assert!(peak(to_the_projects_end(&dry)) > AUDIBLE);
    assert!(furthest_apart(to_the_projects_end(&mixdown), &scaled_frames(to_the_projects_end(&dry), HALVED.scaled_by)) < ROUNDING);
    assert_eq!(stem, render_stem(&project, track, &[]));
}

#[test]
fn a_master_effect_is_in_no_reverb_stem() {
    let ThreeTracks { mut project, synth, bass, drums } = synth_bass_and_drums_well_below_full_scale();
    send(&mut project, synth, SENT_ALL);
    let every_track = [synth, bass, drums];

    let reverb = handed_over(|put| render_reverb_stem_playing_through_into(&project, &every_track, &[], through_the_master(HALVED), put));

    assert_eq!(reverb, reverb_stem_of_every_track(&project));
}

#[test]
fn the_mixdown_passes_the_master_effects_before_the_master_fader() {
    let (project, _) = a_soft_synth();

    let mixdown = render_to_the_end_through(&with_the_master_at(project, HALF_WAY_ON_THE_MASTER), &[], through_the_master(ONLY_A_QUARTER));

    let a_quarter_through_the_fader_half_way = ONLY_A_QUARTER.then_raised_by * saw_core::level_of_the_master(f32::from(HALF_WAY_ON_THE_MASTER));
    let expected = Stereo { left: a_quarter_through_the_fader_half_way, right: a_quarter_through_the_fader_half_way };
    assert!(to_the_projects_end(&mixdown).iter().all(|frame| furthest_apart(&[*frame], &[expected]) < ROUNDING), "every frame is {expected:?}");
}

#[test]
fn the_limiter_comes_after_the_master_effects_in_the_mixdown_and_its_ring_out() {
    let (project, _) = a_soft_synth();

    let mixdown = render_to_the_end_through(&project, &[], through_the_master(ONLY_EIGHT_TIMES_FULL_SCALE));

    assert!(peak(&mixdown.frames) <= FULL_SCALE, "the limiter holds the mix within full scale, at {}", peak(&mixdown.frames));
    assert!(peak(&mixdown.frames) > FULL_SCALE / 2.0, "the limiter turns the mix down, not off, at {}", peak(&mixdown.frames));
}

#[test]
fn a_latent_master_effect_leaves_the_mixdown_in_time_from_bar_1_to_the_last_of_its_ring_out() {
    let (project, _) = a_soft_synth();
    let dry = render_to_the_end(&project, &[]);

    let mixdown = render_to_the_end_through(&project, &[], through_the_master(HeardLater::by(A_LATENT_EFFECTS_FRAMES)));

    assert_eq!(mixdown.frames.len(), dry.frames.len());
    assert!(furthest_apart(&mixdown.frames, &dry.frames) < ROUNDING);
}

#[test]
fn a_master_fade_behind_a_latent_master_effect_lands_where_it_is_drawn_in_the_mixdown() {
    let (project, _) = a_soft_synth();
    let fading = with_the_master_faded_out_over(project, bar(1) + 2 * QUARTER, bar(1) + 3 * QUARTER);
    let without_the_effect = render_to_the_end(&fading, &[]);

    let mixdown = render_to_the_end_through(&fading, &[], through_the_master(HeardLater::by(A_LATENT_EFFECTS_FRAMES)));

    assert!(peak(&without_the_effect.frames[frame_of_bar(1) + 2 * QUARTER_FRAMES_AT_120_BPM..][..QUARTER_FRAMES_AT_120_BPM]) > AUDIBLE, "the fade is heard");
    let apart = furthest_apart(&mixdown.frames, &without_the_effect.frames);
    assert!(apart < ROUNDING, "the mixdown is {apart} from the same fade without the effect");
}
