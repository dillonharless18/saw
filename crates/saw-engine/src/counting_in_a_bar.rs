use saw_core::{ClickSound, Clip, FrameClock, Note, Project, Sound, TimeSignature, TrackId};

use crate::metronome::{Click, Count, frames_of_a_click};
use crate::stereo::Stereo;
use crate::{AudioProcessor, EngineHandle, KeyEvent, LiveKeys, Metronome, Moment, OutputTimestamp, Recorded, RecordedNote, RecordedNotes, Sequence, create_engine};

const SAMPLE_RATE: u32 = 16_000;
const CHANNELS: usize = 2;
const BEAT: u64 = 960;
const A_BEAT: usize = SAMPLE_RATE as usize / 2;
const A_BAR: usize = 4 * A_BEAT;
const A_BAR_OF_6_8: usize = 3 * A_BEAT;
const PLAYHEAD: u64 = A_BEAT as u64;
const PLAYHEAD_TICK: u64 = BEAT;
const BLOCK: usize = A_BEAT / 4;
const NANOS_A_BLOCK: u64 = 1_000_000_000 * BLOCK as u64 / SAMPLE_RATE as u64;
const A_LATENCY_OF_25_MS: u64 = 25_000_000;
const LATENCY_FRAMES: u64 = SAMPLE_RATE as u64 / 40;
const LOUD: u8 = 110;
const C4: u8 = 60;
const E4: u8 = 64;
const G4: u8 = 67;

struct Engine {
    handle: EngineHandle,
    processor: AudioProcessor,
    keys: LiveKeys,
    recorded: RecordedNotes,
    blocks_rendered: u64,
}

impl Engine {
    fn at_the_playhead(p: &Project, metronome: Metronome) -> Engine {
        let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
        let keys = handle.take_live_keys().expect("the live keys are handed out once");
        let recorded = handle.take_recorded().expect("the recorded notes are handed out once");
        handle.metronome(metronome);
        handle.load(Sequence::from_project(p, SAMPLE_RATE));
        handle.seek(PLAYHEAD);
        processor.apply_pending_commands();
        Engine { handle, processor, keys, recorded, blocks_rendered: 0 }
    }

    fn sent<R>(&mut self, then: impl FnOnce(&mut EngineHandle) -> R) -> R {
        let answer = then(&mut self.handle);
        self.processor.apply_pending_commands();
        answer
    }

    fn down(&mut self, track: TrackId, pitch: u8) {
        self.keys.key(track, KeyEvent::Down { pitch, velocity: LOUD });
        self.processor.apply_pending_commands();
    }

    fn up(&mut self, track: TrackId, pitch: u8) {
        self.keys.key(track, KeyEvent::Up { pitch });
        self.processor.apply_pending_commands();
    }

    fn frames(&mut self, frames: usize) -> Vec<Stereo> {
        (0..frames).map(|_| self.processor.next_frame()).collect()
    }

    fn block(&mut self) {
        let mut block = vec![0.0; BLOCK * CHANNELS];
        self.processor.process(&mut block, CHANNELS);
    }

    fn blocks_heard_late(&mut self, blocks: usize) {
        let mut block = vec![0.0; BLOCK * CHANNELS];
        for _ in 0..blocks {
            let callback = Moment::from_nanos(self.blocks_rendered * NANOS_A_BLOCK);
            let playback = Moment::from_nanos(self.blocks_rendered * NANOS_A_BLOCK + A_LATENCY_OF_25_MS);
            self.processor.process_heard_at(&mut block, CHANNELS, OutputTimestamp { callback, playback });
            self.blocks_rendered += 1;
        }
    }

    fn so_far(&mut self) -> Vec<Recorded> {
        self.recorded.by_ref().collect()
    }

    fn ended_so_far(&mut self) -> Vec<Recorded> {
        self.so_far().into_iter().filter(|recorded| !matches!(recorded, Recorded::Held(_))).collect()
    }
}

fn two_bars(meter: TimeSignature, notes: Vec<Note>) -> (Project, TrackId) {
    let mut p = Project::new(120.0, meter);
    let two_bars = 2 * meter.ticks_per_bar();
    p.set_loop(0, two_bars);
    let clip = p.add_clip(Clip::midi(two_bars, notes));
    let track = p.add_track_playing("Recorded", Sound::Synth);
    p.place_clip(track, clip, 0);
    (p, track)
}

fn a_note_at_the_playhead() -> (Project, TrackId) {
    two_bars(TimeSignature::new(4, 4), vec![Note::new(C4, PLAYHEAD_TICK, BEAT, LOUD)])
}

fn silent(meter: TimeSignature) -> (Project, TrackId) {
    two_bars(meter, Vec::new())
}

fn clicks_on(counts: usize, apart: usize, frames: usize) -> Vec<Stereo> {
    let mut heard = vec![Stereo::SILENCE; frames];
    for n in 0..counts {
        let count = if n == 0 { Count::Accented } else { Count::Plain };
        let click = Click::struck(count, ClickSound::AS_BUILT, SAMPLE_RATE).rung_for(frames_of_a_click(ClickSound::AS_BUILT, SAMPLE_RATE) as usize);
        for (at, sample) in click.into_iter().enumerate() {
            heard[n * apart + at] = Stereo::centred(sample);
        }
    }
    heard
}

fn note(track: TrackId, pitch: u8, start_tick: u64, duration_ticks: u64) -> Recorded {
    Recorded::Note(RecordedNote { track, pitch, velocity: LOUD, start_tick, duration_ticks })
}

#[test]
fn a_count_in_clicks_one_bar_with_the_first_accented_whatever_the_metronome_says_then_plays_from_the_playhead_as_record_at_once_does() {
    let (p, track) = a_note_at_the_playhead();
    for metronome in [Metronome::Off, Metronome::On] {
        let mut counted = Engine::at_the_playhead(&p, metronome);
        counted.sent(|handle| handle.record_counting_in(track));

        assert_eq!(counted.frames(A_BAR), clicks_on(4, A_BEAT, A_BAR), "{metronome:?}: the count-in");
        assert_eq!(counted.processor.position, PLAYHEAD, "{metronome:?}: the transport has not moved");

        let mut at_once = Engine::at_the_playhead(&p, metronome);
        at_once.sent(|handle| handle.record(track));
        let from_the_playhead = at_once.frames(A_BEAT);
        assert!(from_the_playhead.iter().any(|frame| *frame != Stereo::SILENCE), "{metronome:?}: the note at the playhead sounds");
        assert_eq!(counted.frames(A_BEAT), from_the_playhead, "{metronome:?}: after the count-in");
        assert!(counted.processor.recording.is_some(), "{metronome:?}: recording");
    }
}

#[test]
fn in_6_8_a_count_in_clicks_six_eighths() {
    let (p, track) = silent(TimeSignature::new(6, 8));
    let mut counted = Engine::at_the_playhead(&p, Metronome::Off);
    counted.sent(|handle| handle.record_counting_in(track));

    assert_eq!(counted.frames(A_BAR_OF_6_8), clicks_on(6, A_BEAT / 2, A_BAR_OF_6_8));
    assert!(counted.processor.recording.is_some(), "the frame after the bar is recorded");
    assert_eq!(counted.processor.position, PLAYHEAD, "from the playhead");
}

#[test]
fn keys_played_during_the_count_in_are_heard_but_not_stamped_and_keys_after_it_are() {
    let (p, track) = silent(TimeSignature::new(4, 4));
    let mut quiet = Engine::at_the_playhead(&p, Metronome::Off);
    let mut played = Engine::at_the_playhead(&p, Metronome::Off);
    for engine in [&mut quiet, &mut played] {
        engine.sent(|handle| handle.record_counting_in(track));
        engine.frames(A_BEAT + A_BEAT / 2);
    }

    played.down(track, E4);
    assert_ne!(played.frames(A_BEAT), quiet.frames(A_BEAT), "the key is heard");
    played.up(track, E4);
    played.down(track, C4);
    played.frames(A_BAR - 2 * A_BEAT - A_BEAT / 2 + A_BEAT);
    played.up(track, C4);
    played.down(track, G4);
    played.frames(A_BEAT);
    played.up(track, G4);

    assert_eq!(played.ended_so_far(), vec![note(track, G4, PLAYHEAD_TICK + BEAT, BEAT)], "only the key after the count-in");
}

#[test]
fn stop_during_the_count_in_leaves_the_playhead_where_it_was_records_nothing_ends_the_take_that_never_began_and_counts_no_further() {
    let (p, track) = silent(TimeSignature::new(4, 4));
    let mut counted = Engine::at_the_playhead(&p, Metronome::Off);
    let take = counted.sent(|handle| handle.record_counting_in(track));
    counted.frames(A_BEAT + A_BEAT / 2);

    counted.sent(EngineHandle::stop);
    let after = counted.frames(2 * A_BAR);

    assert_eq!(counted.processor.position, PLAYHEAD);
    assert!(after.iter().all(|frame| *frame == Stereo::SILENCE), "no click after the stop");
    assert!(counted.processor.recording.is_none() && !counted.processor.playing);
    assert_eq!(counted.ended_so_far(), vec![Recorded::EndOfTake(take)], "no notes, and the take that never began is over");
}

#[test]
fn play_during_the_count_in_ends_the_take_that_never_began_and_plays_without_recording() {
    let (p, track) = silent(TimeSignature::new(4, 4));
    let mut counted = Engine::at_the_playhead(&p, Metronome::Off);
    let take = counted.sent(|handle| handle.record_counting_in(track));
    counted.frames(A_BEAT);

    counted.sent(EngineHandle::play);
    counted.frames(A_BAR);

    assert!(counted.processor.playing && counted.processor.recording.is_none());
    assert_eq!(counted.ended_so_far(), vec![Recorded::EndOfTake(take)]);
}

#[test]
fn stop_with_no_count_in_and_no_take_sends_nothing() {
    let (p, _) = silent(TimeSignature::new(4, 4));
    let mut stopped = Engine::at_the_playhead(&p, Metronome::Off);
    stopped.sent(EngineHandle::play);
    stopped.frames(A_BEAT);

    stopped.sent(EngineHandle::stop);
    stopped.frames(A_BEAT);

    assert_eq!(stopped.ended_so_far(), vec![]);
}

#[test]
fn the_engine_publishes_the_count_in_beat_from_1_to_the_last_and_none_once_recording() {
    let (p, track) = silent(TimeSignature::new(4, 4));
    let mut counted = Engine::at_the_playhead(&p, Metronome::Off);
    counted.block();
    let mut beats = vec![counted.handle.count_in_beat()];

    counted.sent(|handle| handle.record_counting_in(track));
    for _ in 0..A_BAR / BLOCK {
        counted.block();
        beats.push(counted.handle.count_in_beat());
    }
    beats.dedup();

    assert_eq!(beats, vec![None, Some(1), Some(2), Some(3), Some(4), None]);
    assert!(counted.handle.is_recording() && counted.handle.is_playing());
}

#[test]
fn while_counting_in_the_engine_is_neither_playing_nor_recording_and_toggle_stops_it() {
    let (p, track) = silent(TimeSignature::new(4, 4));
    let mut counted = Engine::at_the_playhead(&p, Metronome::Off);
    counted.sent(|handle| handle.record_counting_in(track));
    counted.block();
    assert!(!counted.handle.is_playing() && !counted.handle.is_recording());

    counted.sent(EngineHandle::toggle);
    counted.block();
    assert_eq!(counted.handle.count_in_beat(), None);
    assert!(!counted.handle.is_playing());
}

#[test]
fn record_counting_in_while_playing_records_at_once_and_while_counting_in_changes_nothing() {
    let (mut p, track) = silent(TimeSignature::new(4, 4));
    let other = p.add_track_playing("Other", Sound::Synth);

    let mut playing = Engine::at_the_playhead(&p, Metronome::Off);
    playing.sent(EngineHandle::play);
    playing.sent(|handle| handle.record_counting_in(track));
    assert!(playing.processor.recording.is_some() && playing.processor.counting_in.is_none());

    let mut counted = Engine::at_the_playhead(&p, Metronome::Off);
    counted.sent(|handle| handle.record_counting_in(track));
    counted.frames(A_BEAT);
    counted.sent(|handle| handle.record_counting_in(other));
    counted.frames(A_BAR - A_BEAT);
    counted.down(track, C4);
    counted.frames(A_BEAT);
    counted.up(track, C4);

    assert_eq!(counted.ended_so_far(), vec![note(track, C4, PLAYHEAD_TICK, BEAT)], "the first track asked for, a bar after it was asked");
}

#[test]
fn with_an_output_latency_a_key_played_while_the_end_of_the_count_in_is_still_heard_is_not_stamped() {
    let (p, track) = silent(TimeSignature::new(4, 4));
    let mut counted = Engine::at_the_playhead(&p, Metronome::Off);
    counted.sent(|handle| handle.record_counting_in(track));
    counted.blocks_heard_late(A_BAR / BLOCK);
    assert!(counted.handle.is_recording(), "the take is rendered");

    counted.down(track, E4);
    counted.blocks_heard_late(1);
    counted.up(track, E4);
    counted.down(track, C4);
    counted.blocks_heard_late(1);
    counted.up(track, C4);

    let clock = FrameClock::new(120.0, SAMPLE_RATE);
    let pressed = PLAYHEAD + BLOCK as u64 - LATENCY_FRAMES;
    let (start, end) = (clock.tick_at(pressed), clock.tick_at(pressed + BLOCK as u64));
    assert_eq!(counted.ended_so_far(), vec![note(track, C4, start, end - start)], "only the key heard in the take");
}
