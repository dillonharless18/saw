use std::collections::HashSet;

use saw_core::{ClickSound, Command, FrameClock, PADS, Project, Sound, TimeSignature, TrackSetting};

use crate::each_track_on_its_own_strip::{ROUNDING, SAMPLE_RATE, apart, peak, sequence_of, two_tracks};
use crate::metronome::{Click, Count, frames_of_a_click};
use crate::reverb::given::LARGE_AND_LOUD;
use crate::pan::Pan;
use crate::stereo::Stereo;
use crate::{AudioProcessor, EngineHandle, Metronome, Sequence, create_engine};

const AT_120_BPM: f64 = 120.0;
const AT_90_BPM: f64 = 90.0;
const A_BEAT_AT_120: u64 = SAMPLE_RATE as u64 / 2;
const AN_EIGHTH_AT_120: u64 = A_BEAT_AT_120 / 2;
const A_BAR_OF_4_4_AT_120: u64 = 4 * A_BEAT_AT_120;
const A_BAR_OF_6_8_AT_120: u64 = 6 * AN_EIGHTH_AT_120;
const BEAT: usize = A_BEAT_AT_120 as usize;
const HALF_A_BEAT: usize = BEAT / 2;
const COUNTS_IN_TWO_BARS_AND_A_HALF_OF_4_4: u64 = 10;
const COUNTS_IN_TWO_BARS_AND_A_HALF_OF_6_8: u64 = 15;
const COUNTS_IN_TWO_BARS_OF_4_4: u64 = 8;
const ALL_THE_WAY: f32 = 1.0;
const SILENT_FADER: f32 = 0.0;
const SILENT_BEFORE_A_CLICK: usize = 16;
const TWO_BARS_AND_A_HALF_OF_4_4: usize = 5 * A_BAR_OF_4_4_AT_120 as usize / 2;
const TWO_BARS_AND_A_HALF_OF_6_8: usize = 5 * A_BAR_OF_6_8_AT_120 as usize / 2;
const HALF_WAY: u8 = 50;
const HALF_WAY_LEVEL: f32 = 0.25;
const A_SECOND: usize = SAMPLE_RATE as usize;
const LOUDEST: u8 = 127;
const FULL_SCALE: f32 = 1.0;
const TIMES_STRUCK: usize = 16;
const STRUCK_EVERY: usize = BEAT / 8;

fn click_frames() -> usize {
    frames_of_a_click(ClickSound::AS_BUILT, SAMPLE_RATE) as usize
}

struct Heard {
    position: u64,
    out: Stereo,
}

fn silent_two_bars(meter: TimeSignature) -> Project {
    let mut p = Project::new(AT_120_BPM, meter);
    p.set_loop(0, 2 * meter.ticks_per_bar());
    p
}

fn playing_with_the_metronome(sequence: Sequence, metronome: Metronome) -> (EngineHandle, AudioProcessor) {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.metronome(metronome);
    handle.load(sequence);
    handle.play();
    processor.apply_pending_commands();
    (handle, processor)
}

fn clicking(p: &Project) -> (EngineHandle, AudioProcessor) {
    playing_with_the_metronome(sequence_of(p), Metronome::On)
}

fn heard(processor: &mut AudioProcessor, frames: usize) -> Vec<Heard> {
    (0..frames)
        .map(|_| {
            let position = processor.position;
            Heard { position, out: processor.next_frame() }
        })
        .collect()
}

fn heard_with(mut processor: AudioProcessor, frames: usize) -> Vec<Heard> {
    heard(&mut processor, frames)
}

fn outs(heard: &[Heard]) -> Vec<Stereo> {
    heard.iter().map(|h| h.out).collect()
}

fn onsets(heard: &[Heard]) -> Vec<usize> {
    (0..heard.len())
        .filter(|&at| heard[at].out != Stereo::SILENCE)
        .filter(|&at| heard[at.saturating_sub(SILENT_BEFORE_A_CLICK)..at].iter().all(|h| h.out == Stereo::SILENCE))
        .collect()
}

fn positions_of(heard: &[Heard], at: &[usize]) -> Vec<u64> {
    at.iter().map(|&at| heard[at].position).collect()
}

fn frames_of_the_counts(clock: FrameClock, meter: TimeSignature, counts: u64) -> HashSet<u64> {
    (0..counts).map(|count| clock.frame_at(count * meter.ticks_per_beat())).collect()
}

fn counts_passed(heard: &[Heard], counts: &HashSet<u64>) -> Vec<u64> {
    heard.iter().map(|h| h.position).filter(|position| counts.contains(position)).collect()
}

fn a_click(count: Count) -> Vec<Stereo> {
    Click::struck(count, ClickSound::AS_BUILT, SAMPLE_RATE).rung_for(click_frames()).into_iter().map(Stereo::centred).collect()
}

fn click_at(heard: &[Heard], at: usize) -> Vec<Stereo> {
    outs(&heard[at..at + click_frames()])
}

fn assert_each_bar_starts_accented_and_every_other_count_is_plain(heard: &[Heard], a_bar: u64) {
    for at in onsets(heard) {
        let count = if heard[at].position.is_multiple_of(a_bar) { Count::Accented } else { Count::Plain };
        assert_eq!(click_at(heard, at), a_click(count), "the click at position {}", heard[at].position);
    }
}

#[test]
fn in_4_4_a_click_falls_on_every_quarter_note_round_the_cycle_and_each_bar_starts_accented() {
    let meter = TimeSignature::new(4, 4);
    let heard = heard(&mut clicking(&silent_two_bars(meter)).1, TWO_BARS_AND_A_HALF_OF_4_4);

    let quarters: Vec<u64> = (0..COUNTS_IN_TWO_BARS_AND_A_HALF_OF_4_4).map(|n| n * A_BEAT_AT_120 % (2 * A_BAR_OF_4_4_AT_120)).collect();
    assert_eq!(positions_of(&heard, &onsets(&heard)), quarters);
    assert_eq!(onsets(&heard), (0..COUNTS_IN_TWO_BARS_AND_A_HALF_OF_4_4 as usize).map(|n| n * BEAT).collect::<Vec<_>>());
    assert_each_bar_starts_accented_and_every_other_count_is_plain(&heard, A_BAR_OF_4_4_AT_120);
}

#[test]
fn in_6_8_a_click_falls_on_every_eighth_note_round_the_cycle_and_each_bar_starts_accented() {
    let meter = TimeSignature::new(6, 8);
    let heard = heard(&mut clicking(&silent_two_bars(meter)).1, TWO_BARS_AND_A_HALF_OF_6_8);

    let eighths: Vec<u64> = (0..COUNTS_IN_TWO_BARS_AND_A_HALF_OF_6_8).map(|n| n * AN_EIGHTH_AT_120 % (2 * A_BAR_OF_6_8_AT_120)).collect();
    assert_eq!(positions_of(&heard, &onsets(&heard)), eighths);
    assert_each_bar_starts_accented_and_every_other_count_is_plain(&heard, A_BAR_OF_6_8_AT_120);
}

#[test]
fn between_the_clicks_and_with_the_metronome_off_a_silent_project_is_silent() {
    let p = silent_two_bars(TimeSignature::new(4, 4));
    let heard = heard(&mut clicking(&p).1, TWO_BARS_AND_A_HALF_OF_4_4);
    for at in onsets(&heard) {
        let after = (at + click_frames())..(at + BEAT).min(heard.len());
        assert!(heard[after].iter().all(|h| h.out == Stereo::SILENCE), "after the click at {at}");
    }

    let off = heard_with(playing_with_the_metronome(sequence_of(&p), Metronome::Off).1, TWO_BARS_AND_A_HALF_OF_4_4);
    assert!(off.iter().all(|h| h.out == Stereo::SILENCE));
}

#[test]
fn after_a_seek_between_counts_and_onto_one_the_clicks_stay_on_the_count() {
    let meter = TimeSignature::new(4, 4);
    let (mut handle, mut processor) = clicking(&silent_two_bars(meter));
    let mut all = heard(&mut processor, HALF_A_BEAT);

    handle.seek(3 * A_BEAT_AT_120 + A_BEAT_AT_120 / 3);
    processor.apply_pending_commands();
    all.extend(heard(&mut processor, 2 * BEAT));
    handle.seek(6 * A_BEAT_AT_120);
    processor.apply_pending_commands();
    all.extend(heard(&mut processor, 2 * BEAT));

    let counts = frames_of_the_counts(FrameClock::new(AT_120_BPM, SAMPLE_RATE), meter, COUNTS_IN_TWO_BARS_OF_4_4);
    assert_eq!(positions_of(&all, &onsets(&all)), counts_passed(&all, &counts));
    assert_eq!(positions_of(&all, &onsets(&all)), [0, 4, 5, 6, 7].map(|beat| beat * A_BEAT_AT_120), "the first, then the bar after the first seek, then each beat from the second");
    assert_each_bar_starts_accented_and_every_other_count_is_plain(&all, A_BAR_OF_4_4_AT_120);
}

#[test]
fn after_a_load_at_a_new_tempo_the_clicks_fall_on_the_counts_of_the_new_tempo_and_keep_the_bar() {
    let meter = TimeSignature::new(4, 4);
    let mut p = silent_two_bars(meter);
    let (mut handle, mut processor) = clicking(&p);
    let before = heard(&mut processor, BEAT + HALF_A_BEAT);

    p.apply(Command::SetTempo { bpm: AT_90_BPM }).unwrap();
    handle.load(sequence_of(&p));
    processor.apply_pending_commands();
    let after = heard(&mut processor, 3 * BEAT);

    let at_120 = frames_of_the_counts(FrameClock::new(AT_120_BPM, SAMPLE_RATE), meter, COUNTS_IN_TWO_BARS_OF_4_4);
    let at_90 = frames_of_the_counts(FrameClock::new(AT_90_BPM, SAMPLE_RATE), meter, COUNTS_IN_TWO_BARS_OF_4_4);
    assert_eq!(positions_of(&before, &onsets(&before)), counts_passed(&before, &at_120));
    assert_eq!(positions_of(&after, &onsets(&after)), counts_passed(&after, &at_90));
    assert_eq!(onsets(&after).len(), 2, "the third and fourth beats");
    for at in onsets(&after) {
        assert_eq!(click_at(&after, at), a_click(Count::Plain));
    }
}

#[test]
fn a_load_at_the_same_tempo_mid_click_lets_the_click_ring_on_as_it_was() {
    let p = silent_two_bars(TimeSignature::new(4, 4));
    let (mut handle, mut processor) = clicking(&p);
    let mut reloaded = heard(&mut processor, click_frames() / 2);
    handle.load(sequence_of(&p));
    processor.apply_pending_commands();
    reloaded.extend(heard(&mut processor, click_frames() / 2));

    assert_eq!(outs(&reloaded), a_click(Count::Accented));
}

fn with_the_master_at(mut p: Project, percent: u8) -> Project {
    p.apply(Command::SetMasterVolume { percent }).unwrap();
    p
}

#[test]
fn with_the_master_volume_at_50_the_click_is_turned_down_as_much_as_the_music() {
    let (music, _) = two_tracks(Sound::Synth, Sound::Strings);
    let full = outs(&heard(&mut clicking(&music).1, A_SECOND));
    let halved = outs(&heard(&mut clicking(&with_the_master_at(music.clone(), HALF_WAY)).1, A_SECOND));
    let unclicked = outs(&heard_with(playing_with_the_metronome(sequence_of(&music), Metronome::Off).1, A_SECOND));

    assert!(peak(full.iter().copied()) < FULL_SCALE, "the limiter is not at work");
    let furthest = full.iter().zip(&halved).map(|(f, h)| apart(*f * HALF_WAY_LEVEL, *h)).fold(0.0, f32::max);
    assert!(furthest < ROUNDING, "they differ by {furthest}");
    assert_ne!(full, unclicked, "the click is heard over the music");

    let silent = silent_two_bars(TimeSignature::new(4, 4));
    let click_alone = outs(&heard(&mut clicking(&with_the_master_at(silent, HALF_WAY)).1, click_frames()));
    let turned_down: Vec<Stereo> = a_click(Count::Accented).into_iter().map(|f| f * HALF_WAY_LEVEL).collect();
    assert_eq!(click_alone, turned_down);
}

#[test]
fn the_click_over_full_scale_music_and_previews_stays_within_full_scale() {
    let (music, _) = two_tracks(Sound::Synth, Sound::Strings);
    let (mut handle, mut processor) = clicking(&music);
    let mut over_full_scale_before_the_limiter = false;
    for _ in 0..TIMES_STRUCK {
        for pad in PADS {
            handle.audition(pad, LOUDEST);
        }
        processor.apply_pending_commands();
        for _ in 0..STRUCK_EVERY {
            let out = processor.next_frame();
            let summed = processor.strips.mixed() + processor.auditioned_strips.mixed();
            over_full_scale_before_the_limiter |= peak([summed].into_iter()) > FULL_SCALE;
            assert!(peak([out].into_iter()) <= FULL_SCALE, "{out:?}");
        }
    }
    assert!(over_full_scale_before_the_limiter, "the music and the previews together go past full scale");
}

#[test]
fn track_mute_solo_faders_pan_and_sends_leave_the_click_as_it_is_with_no_tracks() {
    let meter = TimeSignature::new(4, 4);
    let silent = silent_two_bars(meter);
    let alone = outs(&heard(&mut clicking(&silent).1, TWO_BARS_AND_A_HALF_OF_4_4));

    let (mut mixed, [first, second]) = two_tracks(Sound::Synth, Sound::Strings);
    mixed.set_track_setting(first, TrackSetting::Muted(true)).unwrap();
    mixed.set_track_setting(second, TrackSetting::Soloed(true)).unwrap();
    mixed.set_track_setting(second, TrackSetting::Volume(SILENT_FADER)).unwrap();
    let sequence = sequence_of(&mixed).panned(second, Pan::HARD_LEFT).sending(second, ALL_THE_WAY).sending(first, ALL_THE_WAY);
    let through_the_tracks = outs(&heard_with(playing_with_the_metronome(sequence, Metronome::On).1, TWO_BARS_AND_A_HALF_OF_4_4));

    assert_eq!(through_the_tracks, alone);
    assert!(alone.iter().all(|f| f.left == f.right), "the click is centred");
    assert!(peak(alone.iter().copied()) > 0.0);
}

#[test]
fn switched_off_mid_play_no_click_follows_and_switched_on_again_the_next_count_clicks() {
    let p = silent_two_bars(TimeSignature::new(4, 4));
    let (mut handle, mut processor) = clicking(&p);
    let mut all = heard(&mut processor, HALF_A_BEAT);
    handle.metronome(Metronome::Off);
    processor.apply_pending_commands();
    all.extend(heard(&mut processor, 2 * BEAT));
    handle.metronome(Metronome::On);
    processor.apply_pending_commands();
    all.extend(heard(&mut processor, BEAT));

    assert_eq!(positions_of(&all, &onsets(&all)), [0, 3 * A_BEAT_AT_120]);
}

#[test]
fn after_stop_no_new_click_is_struck_while_the_music_fades() {
    let p = silent_two_bars(TimeSignature::new(4, 4));
    let (mut handle, mut processor) = clicking(&p);
    heard(&mut processor, BEAT - 1);
    handle.stop();
    processor.apply_pending_commands();

    assert!(heard(&mut processor, BEAT).iter().all(|h| h.out == Stereo::SILENCE));
}

#[test]
fn a_click_never_reaches_the_reverb_however_large_and_loud_it_is() {
    let silent = silent_two_bars(TimeSignature::new(4, 4));
    let dry = outs(&heard(&mut clicking(&silent).1, TWO_BARS_AND_A_HALF_OF_4_4));
    let through_a_wet_reverb = sequence_of(&silent).with_reverb(LARGE_AND_LOUD);
    let wet = outs(&heard_with(playing_with_the_metronome(through_a_wet_reverb, Metronome::On).1, TWO_BARS_AND_A_HALF_OF_4_4));

    assert_eq!(wet, dry);
}
