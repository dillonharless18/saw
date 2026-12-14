use saw_core::{ClickSound, Command, Project, TimeSignature, TrackId};

use crate::each_track_on_its_own_strip::{SAMPLE_RATE, sequence_of};
use crate::metronome::{Click, Count, frames_of_a_click};
use crate::stereo::Stereo;
use crate::{AudioProcessor, EngineHandle, Metronome, create_engine};

const AT_120_BPM: f64 = 120.0;
const BEAT: usize = SAMPLE_RATE as usize / 2;
const A_BAR: usize = 4 * BEAT;
const HALF_A_BEAT: usize = BEAT / 2;
const SILENT_BEFORE_A_CLICK: usize = 16;
const HALF_WAY: u8 = 50;
const HALF_WAY_LEVEL: f32 = 0.25;
const TRACK: TrackId = TrackId(1);

fn quieter_lower_and_longer() -> ClickSound {
    ClickSound::new(40, -5, 60).unwrap()
}

fn silent_two_bars() -> Project {
    let meter = TimeSignature::new(4, 4);
    let mut p = Project::new(AT_120_BPM, meter);
    p.set_loop(0, 2 * meter.ticks_per_bar());
    p
}

fn stopped(p: &Project, metronome: Metronome) -> (EngineHandle, AudioProcessor) {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.metronome(metronome);
    handle.load(sequence_of(p));
    processor.apply_pending_commands();
    (handle, processor)
}

fn sent(handle: &mut EngineHandle, processor: &mut AudioProcessor, then: impl FnOnce(&mut EngineHandle)) {
    then(handle);
    processor.apply_pending_commands();
}

fn heard(processor: &mut AudioProcessor, frames: usize) -> Vec<Stereo> {
    (0..frames).map(|_| processor.next_frame()).collect()
}

fn a_click(count: Count, sound: ClickSound) -> Vec<Stereo> {
    let frames = frames_of_a_click(sound, SAMPLE_RATE) as usize;
    Click::struck(count, sound, SAMPLE_RATE).rung_for(frames).into_iter().map(Stereo::centred).collect()
}

fn onsets(heard: &[Stereo]) -> Vec<usize> {
    (0..heard.len())
        .filter(|&at| heard[at] != Stereo::SILENCE)
        .filter(|&at| heard[at.saturating_sub(SILENT_BEFORE_A_CLICK)..at].iter().all(|out| *out == Stereo::SILENCE))
        .collect()
}

fn click_at(heard: &[Stereo], at: usize, sound: ClickSound) -> Vec<Stereo> {
    heard[at..at + frames_of_a_click(sound, SAMPLE_RATE) as usize].to_vec()
}

#[test]
fn the_engine_starts_with_the_click_as_built_and_remembers_the_sound_it_was_last_sent() {
    let (mut handle, _processor) = create_engine(SAMPLE_RATE);
    assert_eq!(handle.click_sound(), ClickSound::AS_BUILT);

    handle.sound_the_click(quieter_lower_and_longer());

    assert_eq!(handle.click_sound(), quieter_lower_and_longer());
}

#[test]
fn a_sound_sent_while_playing_is_heard_from_the_next_click_and_the_one_ringing_rings_on() {
    let (mut handle, mut processor) = stopped(&silent_two_bars(), Metronome::On);
    sent(&mut handle, &mut processor, |handle| {
        handle.play();
    });
    let mut all = heard(&mut processor, 1);
    sent(&mut handle, &mut processor, |handle| handle.sound_the_click(quieter_lower_and_longer()));
    all.extend(heard(&mut processor, 2 * BEAT - 1));

    assert_eq!(onsets(&all), [0, BEAT]);
    assert_eq!(click_at(&all, 0, ClickSound::AS_BUILT), a_click(Count::Accented, ClickSound::AS_BUILT));
    assert_eq!(click_at(&all, BEAT, quieter_lower_and_longer()), a_click(Count::Plain, quieter_lower_and_longer()));
}

#[test]
fn the_count_in_clicks_with_the_sound_sent() {
    let (mut handle, mut processor) = stopped(&silent_two_bars(), Metronome::Off);
    sent(&mut handle, &mut processor, |handle| {
        handle.sound_the_click(quieter_lower_and_longer());
        handle.record_counting_in(TRACK);
    });
    let counted = heard(&mut processor, A_BAR);

    assert_eq!(onsets(&counted), [0, BEAT, 2 * BEAT, 3 * BEAT]);
    assert_eq!(click_at(&counted, 0, quieter_lower_and_longer()), a_click(Count::Accented, quieter_lower_and_longer()));
    assert_eq!(click_at(&counted, BEAT, quieter_lower_and_longer()), a_click(Count::Plain, quieter_lower_and_longer()));
}

#[test]
fn the_master_volume_still_turns_a_click_of_any_sound_down() {
    let mut p = silent_two_bars();
    p.apply(Command::SetMasterVolume { percent: HALF_WAY }).unwrap();
    let (mut handle, mut processor) = stopped(&p, Metronome::On);
    sent(&mut handle, &mut processor, |handle| {
        handle.sound_the_click(quieter_lower_and_longer());
        handle.play();
    });

    let click = heard(&mut processor, frames_of_a_click(quieter_lower_and_longer(), SAMPLE_RATE) as usize);

    let turned_down: Vec<Stereo> = a_click(Count::Accented, quieter_lower_and_longer()).into_iter().map(|out| out * HALF_WAY_LEVEL).collect();
    assert_eq!(click, turned_down);
}

#[test]
fn try_while_stopped_clicks_one_bar_with_the_first_accented_and_leaves_the_playhead_where_it_is() {
    let (mut handle, mut processor) = stopped(&silent_two_bars(), Metronome::Off);
    sent(&mut handle, &mut processor, |handle| {
        handle.sound_the_click(quieter_lower_and_longer());
        handle.try_the_click();
    });
    let tried = heard(&mut processor, 2 * A_BAR);

    assert_eq!(onsets(&tried), [0, BEAT, 2 * BEAT, 3 * BEAT]);
    assert_eq!(click_at(&tried, 0, quieter_lower_and_longer()), a_click(Count::Accented, quieter_lower_and_longer()));
    assert_eq!(click_at(&tried, 3 * BEAT, quieter_lower_and_longer()), a_click(Count::Plain, quieter_lower_and_longer()));
    assert_eq!(processor.position, 0);
    assert!(!handle.is_playing());
}

#[test]
fn try_while_playing_adds_nothing() {
    let (mut handle, mut processor) = stopped(&silent_two_bars(), Metronome::Off);
    sent(&mut handle, &mut processor, |handle| {
        handle.play();
        handle.try_the_click();
    });

    assert!(heard(&mut processor, A_BAR).iter().all(|out| *out == Stereo::SILENCE));
}

#[test]
fn play_or_stop_ends_a_try_part_way_through_its_bar() {
    for ending in [EngineHandle::play, EngineHandle::stop] {
        let (mut handle, mut processor) = stopped(&silent_two_bars(), Metronome::Off);
        sent(&mut handle, &mut processor, |handle| handle.try_the_click());
        heard(&mut processor, HALF_A_BEAT);
        sent(&mut handle, &mut processor, |handle| {
            ending(handle);
        });

        assert!(heard(&mut processor, A_BAR).iter().all(|out| *out == Stereo::SILENCE));
    }
}
