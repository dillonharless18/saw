use saw_core::{Command, Cycling, Pad, Project, Sound, TimeSignature, TrackId};

use crate::effect::HeardLater;
use crate::recording::RECORDED_QUEUE_CAPACITY;
use crate::{AudioProcessor, EngineHandle, HeldNote, KeyEvent, LiveKeys, Moment, OutputTimestamp, PlayNumber, Recorded, RecordedNote, RecordedNotes, Sequence, create_engine};

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const BLOCK_FRAMES: usize = 100;
const FRAMES_A_TICK: usize = 25;
const BEAT: u64 = 960;
const BAR: u64 = 4 * BEAT;
const A_BEAT_OF_FRAMES: usize = BEAT as usize * FRAMES_A_TICK;
const A_BAR_OF_FRAMES: usize = BAR as usize * FRAMES_A_TICK;
const A_BLOCK_TO_HEAR_THE_LAST_WRAP: usize = BLOCK_FRAMES;
const NO_LATENCY: u64 = 0;
const A_LATENCY_OF_25_MS: u64 = 25_000_000;
const LATENCY_FRAMES: usize = 1_200;
const LATENCY_TICKS: u64 = (LATENCY_FRAMES / FRAMES_A_TICK) as u64;
const NANOS_A_BLOCK: u64 = 1_000_000_000 * BLOCK_FRAMES as u64 / SAMPLE_RATE as u64;
const LOUD: u8 = 110;
const SOFT: u8 = 40;
const C4: u8 = 60;
const E4: u8 = 64;
const SLOWER_BPM: f64 = 60.0;
const FRAMES_A_TICK_AT_THE_SLOWER_TEMPO: u64 = 2 * FRAMES_A_TICK as u64;

struct Take {
    handle: EngineHandle,
    processor: AudioProcessor,
    keys: LiveKeys,
    recorded: RecordedNotes,
    latency_nanos: u64,
    blocks: u64,
    taking: PlayNumber,
}

impl Take {
    fn of(p: &Project, latency_nanos: u64) -> Take {
        let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
        let keys = handle.take_live_keys().expect("the live keys are handed out once");
        let recorded = handle.take_recorded().expect("the recorded notes are handed out once");
        handle.load(sequence_of(p));
        processor.apply_pending_commands();
        Take { handle, processor, keys, recorded, latency_nanos, blocks: 0, taking: PlayNumber::default() }
    }

    fn sent<R>(&mut self, then: impl FnOnce(&mut EngineHandle) -> R) -> R {
        let answer = then(&mut self.handle);
        self.processor.apply_pending_commands();
        answer
    }

    fn down(&mut self, track: TrackId, pitch: u8) {
        self.down_at(track, pitch, LOUD);
    }

    fn down_at(&mut self, track: TrackId, pitch: u8, velocity: u8) {
        self.keys.key(track, KeyEvent::Down { pitch, velocity });
        self.processor.apply_pending_commands();
    }

    fn up(&mut self, track: TrackId, pitch: u8) {
        self.keys.key(track, KeyEvent::Up { pitch });
        self.processor.apply_pending_commands();
    }

    fn all_up(&mut self) {
        self.keys.all_keys_up();
        self.processor.apply_pending_commands();
    }

    fn run(&mut self, frames: usize) {
        let mut block = vec![0.0; BLOCK_FRAMES * CHANNELS];
        for _ in 0..frames / BLOCK_FRAMES {
            let callback = Moment::from_nanos(self.blocks * NANOS_A_BLOCK);
            let playback = Moment::from_nanos(self.blocks * NANOS_A_BLOCK + self.latency_nanos);
            self.processor.process_heard_at(&mut block, CHANNELS, OutputTimestamp { callback, playback });
            self.blocks += 1;
        }
    }

    fn so_far(&mut self) -> Vec<Recorded> {
        self.recorded.by_ref().collect()
    }

    fn ended_so_far(&mut self) -> Vec<Recorded> {
        self.so_far().into_iter().filter(|recorded| !matches!(recorded, Recorded::Held(_))).collect()
    }
}

fn sequence_of(p: &Project) -> Sequence {
    Sequence::from_project(p, SAMPLE_RATE)
}

fn cycling(bars: u64) -> Project {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.set_loop(0, bars * BAR);
    p
}

fn with_a_track(bars: u64, sound: Sound) -> (Project, TrackId) {
    let mut p = cycling(bars);
    let track = p.add_track_playing("Recorded", sound);
    (p, track)
}

fn recording_a_synth_track(bars: u64, latency_nanos: u64) -> (Take, TrackId) {
    let (p, track) = with_a_track(bars, Sound::Synth);
    let mut take = Take::of(&p, latency_nanos);
    take.taking = take.sent(|handle| handle.record(track));
    (take, track)
}

fn note(track: TrackId, pitch: u8, start_tick: u64, duration_ticks: u64) -> Recorded {
    Recorded::Note(RecordedNote { track, pitch, velocity: LOUD, start_tick, duration_ticks })
}

#[test]
fn a_key_held_from_beat_1_to_beat_2_while_recording_comes_back_as_one_note_a_beat_long_at_beat_1() {
    let (mut take, track) = recording_a_synth_track(2, NO_LATENCY);

    take.down(track, C4);
    take.run(A_BEAT_OF_FRAMES);
    assert_eq!(take.ended_so_far(), vec![], "nothing comes back while the key is held");
    take.up(track, C4);

    assert_eq!(take.ended_so_far(), vec![note(track, C4, 0, BEAT)]);
}

#[test]
fn a_key_down_while_recording_sends_its_note_held_from_where_it_is_heard_and_its_up_sends_the_note() {
    let (mut take, track) = recording_a_synth_track(2, A_LATENCY_OF_25_MS);
    take.run(2 * A_BEAT_OF_FRAMES);

    take.down_at(track, C4, SOFT);
    let held_from = 2 * BEAT - LATENCY_TICKS;
    assert_eq!(take.so_far(), vec![Recorded::Held(HeldNote { track, pitch: C4, velocity: SOFT, start_tick: held_from })]);

    take.run(A_BEAT_OF_FRAMES);
    take.up(track, C4);
    assert_eq!(take.so_far(), vec![Recorded::Note(RecordedNote { track, pitch: C4, velocity: SOFT, start_tick: held_from, duration_ticks: BEAT })]);
}

#[test]
fn a_key_down_on_a_track_not_being_recorded_sends_nothing() {
    let (p, track) = with_a_track(2, Sound::Synth);
    let mut take = Take::of(&p, NO_LATENCY);
    let other = TrackId(track.0 + 1);
    take.sent(|handle| handle.record(track));

    take.down(other, C4);

    assert_eq!(take.so_far(), vec![]);
}

#[test]
fn a_note_keeps_the_velocity_its_key_went_down_with() {
    let (mut take, track) = recording_a_synth_track(2, NO_LATENCY);

    take.down_at(track, C4, SOFT);
    take.run(A_BEAT_OF_FRAMES);
    take.up(track, C4);

    assert_eq!(take.ended_so_far(), vec![Recorded::Note(RecordedNote { track, pitch: C4, velocity: SOFT, start_tick: 0, duration_ticks: BEAT })]);
}

fn a_beat_held_from_beat_3(latency_nanos: u64) -> (TrackId, Vec<Recorded>) {
    let (take, track) = recording_a_synth_track(2, latency_nanos);
    a_beat_held_from_beat_3_in(take, track)
}

fn a_beat_held_from_beat_3_in(mut take: Take, track: TrackId) -> (TrackId, Vec<Recorded>) {
    take.run(2 * A_BEAT_OF_FRAMES);
    take.down(track, C4);
    take.run(A_BEAT_OF_FRAMES);
    take.up(track, C4);
    (track, take.ended_so_far())
}

#[test]
fn with_an_output_latency_the_stamp_is_that_many_frames_earlier() {
    let (track, with_none) = a_beat_held_from_beat_3(NO_LATENCY);
    assert_eq!(with_none, vec![note(track, C4, 2 * BEAT, BEAT)]);

    let (track, with_25_ms) = a_beat_held_from_beat_3(A_LATENCY_OF_25_MS);
    assert_eq!(with_25_ms, vec![note(track, C4, 2 * BEAT - LATENCY_TICKS, BEAT)]);
}

#[test]
fn with_a_latent_master_effect_the_stamp_is_that_many_frames_earlier() {
    let (mut take, track) = recording_a_synth_track(2, NO_LATENCY);
    take.sent(|handle| handle.put_switched_effects_on_master(vec![Box::new(HeardLater::by(LATENCY_FRAMES))], &[]));

    let (_, through_the_master) = a_beat_held_from_beat_3_in(take, track);

    assert_eq!(through_the_master, vec![note(track, C4, 2 * BEAT - LATENCY_TICKS, BEAT)]);
}

#[test]
fn a_key_pressed_before_anything_recorded_is_heard_is_stamped_where_recording_began() {
    let (mut take, track) = recording_a_synth_track(2, A_LATENCY_OF_25_MS);
    let before_it_is_heard = LATENCY_FRAMES / 2;
    take.run(before_it_is_heard);

    take.down(track, C4);
    take.run(A_BEAT_OF_FRAMES - before_it_is_heard);
    take.up(track, C4);

    assert_eq!(take.ended_so_far(), vec![note(track, C4, 0, BEAT - LATENCY_TICKS)]);
}

#[test]
fn a_note_held_over_a_wrap_ends_at_the_cycles_end_and_an_end_of_pass_marker_follows() {
    let (mut take, track) = recording_a_synth_track(1, NO_LATENCY);
    take.run(3 * A_BEAT_OF_FRAMES);

    take.down(track, C4);
    take.run(2 * A_BEAT_OF_FRAMES);
    assert_eq!(take.ended_so_far(), vec![note(track, C4, 3 * BEAT, BEAT), Recorded::EndOfPass(take.taking)]);

    take.up(track, C4);
    assert_eq!(take.ended_so_far(), vec![], "the key held over the wrap starts no note in the next pass");
}

#[test]
fn each_wrap_sends_a_marker_and_notes_of_the_next_pass_are_stamped_from_the_cycles_start() {
    let (mut take, track) = recording_a_synth_track(1, NO_LATENCY);
    take.run(A_BAR_OF_FRAMES + A_BEAT_OF_FRAMES);

    take.down(track, E4);
    take.run(A_BEAT_OF_FRAMES);
    take.up(track, E4);
    take.run(2 * A_BEAT_OF_FRAMES + A_BAR_OF_FRAMES + A_BLOCK_TO_HEAR_THE_LAST_WRAP);

    assert_eq!(take.ended_so_far(), vec![Recorded::EndOfPass(take.taking), note(track, E4, BEAT, BEAT), Recorded::EndOfPass(take.taking), Recorded::EndOfPass(take.taking)]);
}

#[test]
fn a_key_heard_just_before_a_wrap_belongs_to_the_pass_heard_and_the_marker_waits_until_the_wrap_is_heard() {
    let (mut take, track) = recording_a_synth_track(1, A_LATENCY_OF_25_MS);
    let after_the_wrap_is_rendered = LATENCY_FRAMES / 2;
    take.run(A_BAR_OF_FRAMES + after_the_wrap_is_rendered);

    take.down(track, C4);
    assert_eq!(take.ended_so_far(), vec![], "the wrap is rendered but not heard yet");
    take.run(LATENCY_FRAMES - after_the_wrap_is_rendered);
    assert_eq!(take.ended_so_far(), vec![], "the wrap is heard during this block");

    take.run(BLOCK_FRAMES);
    let heard_before_the_wrap = (after_the_wrap_is_rendered / FRAMES_A_TICK) as u64;
    assert_eq!(take.ended_so_far(), vec![note(track, C4, BAR - heard_before_the_wrap, heard_before_the_wrap), Recorded::EndOfPass(take.taking)]);
}

#[test]
fn stop_ends_held_notes_where_it_is_heard_and_sends_the_end_of_the_take() {
    let (mut take, track) = recording_a_synth_track(2, A_LATENCY_OF_25_MS);
    take.run(A_BEAT_OF_FRAMES);

    take.down(track, C4);
    take.down(track, E4);
    take.run(A_BEAT_OF_FRAMES);
    take.sent(EngineHandle::stop);

    let held_from = BEAT - LATENCY_TICKS;
    assert_eq!(take.ended_so_far(), vec![note(track, C4, held_from, BEAT), note(track, E4, held_from, BEAT), Recorded::EndOfTake(take.taking)]);
}

fn a_bar_long_with_the_cycle_off() -> (Project, TrackId) {
    let (mut p, track) = with_a_track(1, Sound::Synth);
    p.apply(Command::SetLength { bars: 1 }).unwrap();
    p.apply(Command::SetCycling { cycling: Cycling::Off }).unwrap();
    (p, track)
}

#[test]
fn with_the_cycle_off_a_note_held_at_the_projects_end_ends_there_and_the_end_of_the_take_follows() {
    let (p, track) = a_bar_long_with_the_cycle_off();
    let mut take = Take::of(&p, A_LATENCY_OF_25_MS);
    take.taking = take.sent(|handle| handle.record(track));
    take.run(A_BEAT_OF_FRAMES);

    take.down(track, C4);
    take.run(A_BAR_OF_FRAMES);
    let held_from = BEAT - LATENCY_TICKS;
    assert_eq!(take.ended_so_far(), vec![note(track, C4, held_from, BAR - held_from), Recorded::EndOfTake(take.taking)]);
    assert!(!take.handle.is_recording(), "the take is over at the end");

    take.up(track, C4);
    assert_eq!(take.ended_so_far(), vec![], "the key let go after the end starts and ends nothing");
}

#[test]
fn with_the_cycle_off_recording_from_the_projects_end_starts_from_its_start_as_play_does() {
    let (p, track) = a_bar_long_with_the_cycle_off();
    let mut take = Take::of(&p, NO_LATENCY);
    take.sent(|handle| handle.seek(A_BAR_OF_FRAMES as u64));
    take.taking = take.sent(|handle| handle.record(track));

    take.down(track, C4);
    take.run(A_BEAT_OF_FRAMES);
    take.up(track, C4);

    assert_eq!(take.ended_so_far(), vec![note(track, C4, 0, BEAT)]);
}

#[test]
fn live_keys_while_playing_but_not_recording_and_after_stop_are_not_stamped_and_stop_sends_no_marker() {
    let (p, track) = with_a_track(2, Sound::Synth);
    let mut take = Take::of(&p, NO_LATENCY);
    take.sent(EngineHandle::play);
    take.down(track, C4);
    take.run(A_BEAT_OF_FRAMES);
    take.up(track, C4);
    take.sent(EngineHandle::stop);
    assert_eq!(take.ended_so_far(), vec![], "playing");

    take.taking = take.sent(|handle| handle.record(track));
    take.sent(EngineHandle::stop);
    take.ended_so_far();
    take.down(track, C4);
    take.run(A_BEAT_OF_FRAMES);
    take.up(track, C4);
    take.sent(EngineHandle::stop);
    assert_eq!(take.ended_so_far(), vec![], "after stop");
}

#[test]
fn record_plays_from_the_playhead_and_record_while_recording_changes_nothing() {
    let (mut p, track) = with_a_track(2, Sound::Synth);
    let other = p.add_track_playing("Other", Sound::Synth);
    let mut take = Take::of(&p, NO_LATENCY);
    take.sent(|handle| handle.seek(A_BEAT_OF_FRAMES as u64));
    take.taking = take.sent(|handle| handle.record(track));
    take.sent(|handle| handle.record(other));

    take.down(track, C4);
    take.down(other, E4);
    take.run(A_BEAT_OF_FRAMES);
    take.all_up();

    assert!(take.handle.is_playing());
    assert_eq!(take.ended_so_far(), vec![note(track, C4, BEAT, BEAT)]);
}

#[test]
fn record_while_playing_starts_stamping_at_the_current_position_without_moving_the_playhead() {
    let (p, track) = with_a_track(2, Sound::Synth);
    let mut take = Take::of(&p, NO_LATENCY);
    take.sent(|handle| handle.seek(A_BEAT_OF_FRAMES as u64));
    take.sent(EngineHandle::play);
    take.run(2 * A_BEAT_OF_FRAMES);
    take.down(track, E4);
    assert_eq!(take.handle.playhead_tick(), 3 * BEAT);

    take.taking = take.sent(|handle| handle.record(track));
    take.up(track, E4);
    take.down(track, C4);
    take.run(A_BEAT_OF_FRAMES);
    take.up(track, C4);

    assert_eq!(take.handle.playhead_tick(), 4 * BEAT, "the playhead ran on from where it was");
    assert!(take.handle.is_recording());
    assert_eq!(take.ended_so_far(), vec![note(track, C4, 3 * BEAT, BEAT)], "the key held from before Record is not stamped");
}

#[test]
fn a_load_while_recording_keeps_a_held_notes_start() {
    let (mut p, track) = with_a_track(2, Sound::Synth);
    let mut take = Take::of(&p, NO_LATENCY);
    take.taking = take.sent(|handle| handle.record(track));
    take.run(A_BEAT_OF_FRAMES);
    take.down(track, C4);
    take.run(A_BEAT_OF_FRAMES);

    p.add_track_playing("Added before it is let go", Sound::Bass);
    p.apply(Command::SetTempo { bpm: SLOWER_BPM }).unwrap();
    take.sent(|handle| handle.load(sequence_of(&p)));
    take.run(2 * A_BEAT_OF_FRAMES);
    take.up(track, C4);

    assert_eq!(take.ended_so_far(), vec![note(track, C4, BEAT, 2 * BEAT)]);
}

#[test]
fn a_load_at_a_new_tempo_while_recording_with_latency_keeps_a_held_notes_start_and_ends_it_at_the_tick_heard_at_the_new_tempo() {
    let (mut p, track) = with_a_track(2, Sound::Synth);
    let mut take = Take::of(&p, A_LATENCY_OF_25_MS);
    take.taking = take.sent(|handle| handle.record(track));
    take.run(A_BEAT_OF_FRAMES);
    take.down(track, C4);
    take.run(A_BEAT_OF_FRAMES);

    p.apply(Command::SetTempo { bpm: SLOWER_BPM }).unwrap();
    take.sent(|handle| handle.load(sequence_of(&p)));
    take.run(2 * A_BEAT_OF_FRAMES);
    take.up(track, C4);

    let start = BEAT - LATENCY_TICKS;
    let heard_at_the_slower_tempo = (2 * A_BEAT_OF_FRAMES - LATENCY_FRAMES) as u64 / FRAMES_A_TICK_AT_THE_SLOWER_TEMPO;
    let end = 2 * BEAT + heard_at_the_slower_tempo;
    assert_eq!(take.ended_so_far(), vec![note(track, C4, start, end - start)]);
}

#[test]
fn keys_on_another_track_and_a_drum_tracks_keys_on_no_pad_are_not_stamped() {
    let (mut p, drums) = with_a_track(2, Sound::DrumKit);
    let other = p.add_track_playing("Other", Sound::Synth);
    let mut take = Take::of(&p, NO_LATENCY);
    take.taking = take.sent(|handle| handle.record(drums));

    let kick = Pad::Kick.pitch();
    let no_pad = kick - 1;
    let pressed = [(other, C4), (drums, no_pad), (drums, kick)];
    for (track, pitch) in pressed {
        take.down(track, pitch);
    }
    take.run(A_BEAT_OF_FRAMES);
    for (track, pitch) in pressed {
        take.up(track, pitch);
    }

    assert_eq!(take.ended_so_far(), vec![note(drums, kick, 0, BEAT)]);
}

#[test]
fn a_key_let_go_in_the_block_it_went_down_is_a_note_one_tick_long() {
    let (mut take, track) = recording_a_synth_track(2, NO_LATENCY);
    take.run(A_BEAT_OF_FRAMES);

    take.down(track, C4);
    take.up(track, C4);

    assert_eq!(take.ended_so_far(), vec![note(track, C4, BEAT, 1)]);
}

#[test]
fn a_full_ring_drops_held_marks_and_notes_and_counts_them_and_keeps_room_for_the_marker() {
    let (mut take, track) = recording_a_synth_track(2, NO_LATENCY);
    let pressed = RECORDED_QUEUE_CAPACITY + 10;
    let sent_for_each_press = 2;

    for _ in 0..pressed {
        take.down(track, C4);
        take.up(track, C4);
    }
    take.sent(EngineHandle::stop);

    let recorded = take.so_far();
    assert_eq!(recorded.len(), RECORDED_QUEUE_CAPACITY);
    assert_eq!(recorded.last(), Some(&Recorded::EndOfTake(take.taking)));
    assert_eq!(take.recorded.dropped(), (sent_for_each_press * pressed - (RECORDED_QUEUE_CAPACITY - 1)) as u64);
}

#[test]
fn the_engine_publishes_that_it_records_from_record_to_stop_and_play_alone_is_not_recording() {
    let (p, track) = with_a_track(2, Sound::Synth);
    let mut take = Take::of(&p, NO_LATENCY);
    take.run(BLOCK_FRAMES);
    assert!(!take.handle.is_recording(), "before anything");

    take.sent(EngineHandle::play);
    take.run(BLOCK_FRAMES);
    assert!(!take.handle.is_recording(), "playing");
    take.sent(EngineHandle::stop);

    take.taking = take.sent(|handle| handle.record(track));
    take.run(BLOCK_FRAMES);
    assert!(take.handle.is_recording() && take.handle.is_playing(), "recording plays");

    take.sent(EngineHandle::stop);
    take.run(BLOCK_FRAMES);
    assert!(!take.handle.is_recording(), "after stop");
}

fn ringing_out_past_the_end_of_a_bar() -> (Take, TrackId) {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.apply(Command::SetLength { bars: 1 }).unwrap();
    p.apply(Command::SetCycling { cycling: Cycling::Off }).unwrap();
    let crash = saw_core::Clip::midi(BAR, vec![saw_core::Note::new(Pad::Crash.pitch(), BAR - BEAT / 2, BEAT / 4, LOUD)]);
    let clip = p.add_clip(crash);
    let kit = p.add_track_playing("Kit", Sound::DrumKit);
    p.place_clip(kit, clip, 0);
    let track = p.add_track_playing("Recorded", Sound::Synth);
    let mut take = Take::of(&p, NO_LATENCY);
    take.sent(|handle| handle.play());
    take.run(A_BAR_OF_FRAMES + A_BEAT_OF_FRAMES / 5);
    assert!(!take.handle.is_playing() && take.processor.held_at_the_end, "ringing out past the end");
    (take, track)
}

#[test]
fn recording_started_while_the_song_rings_out_past_its_end_stamps_from_where_play_starts() {
    let (mut take, track) = ringing_out_past_the_end_of_a_bar();
    take.sent(|handle| handle.record(track));

    take.run(A_BEAT_OF_FRAMES / 2);
    take.down(track, C4);
    take.run(A_BEAT_OF_FRAMES);
    take.up(track, C4);

    assert_eq!(take.ended_so_far(), vec![note(track, C4, BEAT / 2, BEAT)]);
}

#[test]
fn a_count_in_started_while_the_song_rings_out_past_its_end_records_from_where_play_starts() {
    let (mut take, track) = ringing_out_past_the_end_of_a_bar();
    take.sent(|handle| handle.record_counting_in(track));
    take.run(A_BAR_OF_FRAMES);

    take.run(A_BEAT_OF_FRAMES / 2);
    take.down(track, C4);
    take.run(A_BEAT_OF_FRAMES);
    take.up(track, C4);

    assert_eq!(take.ended_so_far().into_iter().filter(|recorded| matches!(recorded, Recorded::Note(_))).collect::<Vec<_>>(), vec![note(track, C4, BEAT / 2, BEAT)]);
}
