use std::sync::{Arc, Mutex};

use saw_core::{Clip, Command, Note, Project, Sound, TimeSignature, TrackId};
use saw_engine::{
    AudioProcessor, Effect, EngineHandle, HeardLater, Instrument, Looped, NoteEvent, PlayingThrough, Sequence, Stereo, Transport, create_engine,
    render_to_the_end_through,
};

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const BEAT: u64 = 960;
const BAR: u64 = 4 * BEAT;
const FRAMES_A_BEAT: u64 = 24_000;
const LOOP_FRAMES: u64 = 8 * FRAMES_A_BEAT;
const LOUD: u8 = 100;
const C4: u8 = 60;
const A_CALL: usize = 700;
const LATENCY: u32 = 100;
const SEEK_TO: u64 = 30_000;
const TWO_LOOPED_BARS: Looped = Looped { start: 0, end: LOOP_FRAMES };

#[derive(Debug, Clone, Copy, PartialEq)]
struct Run {
    now: Transport,
    frames: usize,
}

type Log = Arc<Mutex<Vec<Run>>>;

struct ToldInstrument {
    log: Log,
    now: Transport,
    latency: u32,
}

impl Instrument for ToldInstrument {
    fn hear(&mut self, _at: usize, _event: NoteEvent) {}

    fn told(&mut self, now: Transport) {
        self.now = now;
    }

    fn will_process(&mut self, frames: usize) {
        self.log.lock().unwrap().push(Run { now: self.now, frames });
    }

    fn process(&mut self, out: &mut [Stereo]) {
        out.fill(Stereo::SILENCE);
    }

    fn reset(&mut self) {}

    fn latency_frames(&self) -> u32 {
        self.latency
    }
}

struct ToldEffect {
    log: Log,
    now: Transport,
    latency: u32,
}

impl Effect for ToldEffect {
    fn told(&mut self, now: Transport) {
        self.now = now;
    }

    fn will_process(&mut self, audio: &[Stereo]) {
        self.log.lock().unwrap().push(Run { now: self.now, frames: audio.len() });
    }

    fn process(&mut self, _audio: &mut [Stereo]) {}

    fn reset(&mut self) {}

    fn latency_frames(&self) -> u32 {
        self.latency
    }
}

fn told_instrument(log: &Log) -> Box<dyn Instrument> {
    Box::new(ToldInstrument { log: Arc::clone(log), now: Transport::STOPPED_AT_THE_START, latency: 0 })
}

fn told_effect(log: &Log) -> Box<dyn Effect> {
    Box::new(ToldEffect { log: Arc::clone(log), now: Transport::STOPPED_AT_THE_START, latency: 0 })
}

fn notes_starting_inside_runs() -> Vec<Note> {
    (0..16).map(|eighth| Note::new(C4, eighth * BEAT / 2 + 7, BEAT / 3, LOUD)).collect()
}

fn a_song_at(tempo_bpm: f64) -> (Project, TrackId) {
    let mut p = Project::new(tempo_bpm, TimeSignature::new(3, 4));
    let clip = p.add_clip(Clip::midi(2 * BAR, notes_starting_inside_runs()));
    let track = p.add_track_playing("Track", Sound::Synth);
    p.place_clip(track, clip, 0);
    p.set_loop(0, 2 * BAR);
    (p, track)
}

fn rendered(processor: &mut AudioProcessor, frames: usize) {
    let mut buffer = vec![0.0; A_CALL * CHANNELS];
    let mut left = frames;
    while left > 0 {
        let call = left.min(A_CALL);
        processor.process(&mut buffer[..call * CHANNELS], CHANNELS);
        left -= call;
    }
}

fn taken(log: &Log) -> Vec<Run> {
    std::mem::take(&mut *log.lock().unwrap())
}

fn an_engine_through(project: &Project, track: TrackId) -> (EngineHandle, AudioProcessor, Log) {
    let log = Log::default();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.play_through(track, told_instrument(&log));
    handle.load(Sequence::from_project(project, SAMPLE_RATE));
    rendered(&mut processor, 1);
    taken(&log);
    (handle, processor, log)
}

fn each_run_starts_where_the_last_ended(runs: &[Run]) {
    for pair in runs.windows(2) {
        assert_eq!(pair[1].now.frame, pair[0].now.frame + pair[0].frames as u64, "{pair:?}");
    }
}

#[test]
fn while_playing_each_run_is_told_playing_at_its_first_frame_with_the_tempo_time_signature_and_loop() {
    let (project, track) = a_song_at(120.0);
    let (mut handle, mut processor, log) = an_engine_through(&project, track);
    handle.play();
    rendered(&mut processor, 3 * A_CALL);

    let runs = taken(&log);
    assert_eq!(runs.len(), 3 * A_CALL.div_ceil(512), "runs are cut inside callbacks at the most a block holds, not at the notes");
    assert_eq!(runs[0].now, Transport { playing: true, frame: 0, tempo_bpm: 120.0, meter: TimeSignature::new(3, 4), looped: Some(TWO_LOOPED_BARS) });
    each_run_starts_where_the_last_ended(&runs);
}

#[test]
fn a_time_signature_changed_while_playing_is_told_on_the_next_run_with_the_cycle_where_it_was() {
    let (mut project, track) = a_song_at(120.0);
    let (mut handle, mut processor, log) = an_engine_through(&project, track);
    handle.play();
    rendered(&mut processor, A_CALL);
    project.apply(Command::SetTimeSignature { time_signature: TimeSignature::new(6, 8) }).unwrap();

    handle.load(Sequence::from_project(&project, SAMPLE_RATE));
    taken(&log);
    rendered(&mut processor, A_CALL);

    let now = taken(&log)[0].now;
    assert_eq!((now.meter, now.looped), (TimeSignature::new(6, 8), Some(TWO_LOOPED_BARS)));
}

#[test]
fn a_loop_wrap_is_told_on_the_next_run_from_the_loops_start() {
    let (project, track) = a_song_at(120.0);
    let (mut handle, mut processor, log) = an_engine_through(&project, track);
    handle.play();
    rendered(&mut processor, LOOP_FRAMES as usize + A_CALL);

    let runs = taken(&log);
    let wrap = runs.iter().position(|run| run.now.frame + run.frames as u64 == LOOP_FRAMES).expect("a run ends at the loop's end");
    assert_eq!(runs[wrap + 1].now.frame, 0);
    each_run_starts_where_the_last_ended(&runs[..=wrap]);
    each_run_starts_where_the_last_ended(&runs[wrap + 1..]);
}

#[test]
fn stopped_every_run_is_told_not_playing_at_the_playhead_and_a_seek_moves_it() {
    let (project, track) = a_song_at(120.0);
    let (mut handle, mut processor, log) = an_engine_through(&project, track);
    rendered(&mut processor, A_CALL);
    assert!(taken(&log).iter().all(|run| !run.now.playing && run.now.frame == 0));

    handle.seek(SEEK_TO);
    rendered(&mut processor, A_CALL);
    assert!(taken(&log).iter().all(|run| !run.now.playing && run.now.frame == SEEK_TO));
}

#[test]
fn a_seek_while_playing_is_told_on_the_next_run() {
    let (project, track) = a_song_at(120.0);
    let (mut handle, mut processor, log) = an_engine_through(&project, track);
    handle.play();
    rendered(&mut processor, A_CALL);
    taken(&log);

    handle.seek(SEEK_TO);
    rendered(&mut processor, A_CALL);
    let runs = taken(&log);
    assert_eq!((runs[0].now.playing, runs[0].now.frame), (true, SEEK_TO));
    each_run_starts_where_the_last_ended(&runs);
}

#[test]
fn stop_is_told_to_instruments_and_effects_on_the_next_run_while_the_music_fades() {
    let (project, track) = a_song_at(120.0);
    let log = Log::default();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.play_through(track, told_instrument(&log));
    handle.put_switched_effects_on_master(vec![told_effect(&log)], &[]);
    handle.load(Sequence::from_project(&project, SAMPLE_RATE));
    handle.play();
    rendered(&mut processor, A_CALL);
    taken(&log);

    handle.stop();
    rendered(&mut processor, A_CALL);
    assert!(taken(&log).iter().all(|run| !run.now.playing));
}

#[test]
fn a_tempo_change_is_told_on_the_next_run() {
    let (project, track) = a_song_at(120.0);
    let (mut handle, mut processor, log) = an_engine_through(&project, track);
    handle.play();
    rendered(&mut processor, A_CALL);
    let (faster, _) = a_song_at(150.0);
    handle.load(Sequence::from_project(&faster, SAMPLE_RATE));
    rendered(&mut processor, 1);
    taken(&log);

    rendered(&mut processor, A_CALL);
    assert!(taken(&log).iter().all(|run| run.now.tempo_bpm == 150.0));
}

#[test]
fn an_instrument_with_latency_is_told_the_frame_its_notes_are_taken_from() {
    let (project, track) = a_song_at(120.0);
    let log = Log::default();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.play_through(track, Box::new(ToldInstrument { log: Arc::clone(&log), now: Transport::STOPPED_AT_THE_START, latency: LATENCY }));
    handle.load(Sequence::from_project(&project, SAMPLE_RATE));
    handle.play();
    rendered(&mut processor, A_CALL);

    let playing: Vec<Run> = taken(&log).into_iter().filter(|run| run.now.playing).collect();
    assert_eq!(playing[0].now.frame, u64::from(LATENCY));
    each_run_starts_where_the_last_ended(&playing);
}

fn first_told_to_effects(put_on: impl FnOnce(&mut EngineHandle, TrackId, &Log)) -> Vec<Run> {
    let (project, track) = a_song_at(120.0);
    let log = Log::default();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    put_on(&mut handle, track, &log);
    handle.load(Sequence::from_project(&project, SAMPLE_RATE));
    handle.play();
    rendered(&mut processor, 4 * A_CALL);
    taken(&log)
}

fn latent(frames: u32) -> Box<dyn Effect> {
    Box::new(HeardLater::by(frames as usize))
}

#[test]
fn an_effect_is_told_each_run_where_it_begins() {
    let runs = first_told_to_effects(|handle, _, log| handle.put_switched_effects_on_master(vec![told_effect(log)], &[]));
    let playing: Vec<Run> = runs.into_iter().filter(|run| run.now.playing).collect();
    assert_eq!(playing[0].now.frame, 0);
    assert_eq!(playing[0].now.looped, Some(TWO_LOOPED_BARS));
    each_run_starts_where_the_last_ended(&playing);
}

#[test]
fn an_effect_on_a_track_is_told_where_the_audio_reaching_it_is_from_after_the_latency_ahead_of_it() {
    let runs = first_told_to_effects(|handle, track, log| handle.put_effects_on(track, vec![told_effect(log), latent(LATENCY)]));
    let playing: Vec<Run> = runs.into_iter().filter(|run| run.now.playing).collect();
    assert_eq!(playing[0].now.frame, u64::from(LATENCY));
    each_run_starts_where_the_last_ended(&playing);
}

#[test]
fn a_master_effect_after_a_latent_one_is_told_where_the_audio_reaching_it_is_from() {
    let runs = first_told_to_effects(|handle, _, log| handle.put_switched_effects_on_master(vec![latent(LATENCY), told_effect(log)], &[]));
    let playing: Vec<Run> = runs.into_iter().filter(|run| run.now.playing).collect();
    let began_at = playing.iter().scan(0, |frame, run| Some(std::mem::replace(frame, *frame + run.frames as u64)));
    let told: Vec<u64> = playing.iter().map(|run| run.now.frame).collect();
    assert_eq!(told, began_at.map(|frame| frame.saturating_sub(u64::from(LATENCY))).collect::<Vec<_>>());
    assert!(told.iter().any(|frame| *frame > 0));
}

#[test]
fn an_export_tells_each_run_playing_from_the_start_with_its_tempo() {
    let (project, track) = a_song_at(120.0);
    let log = Log::default();
    render_to_the_end_through(&project, &[], PlayingThrough::instruments(vec![(track, told_instrument(&log))]));

    let runs = taken(&log);
    let playing: Vec<Run> = runs.into_iter().filter(|run| run.now.playing).collect();
    assert_eq!((playing[0].now.frame, playing[0].now.tempo_bpm, playing[0].now.looped), (0, 120.0, None));
    each_run_starts_where_the_last_ended(&playing);
}
