use std::convert::Infallible;
use std::thread;

use saw_core::{CommandError, Note, PassJoined, Session, TrackId};
use saw_engine::{EngineHandle, HeldNote, PlayNumber, Recorded, RecordedNote, RecordedNotes};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::humming::{BeatboxPassHeard, Heard, PassHeard, HitsCounted, VoiceTake, VoiceTakeEnded, MicHeard, NotStarted, PassesHeard, TakeMoment, heard_passes, listens_for, mic_heard, voice_take_onto};
use crate::keyboard::keys_go_to;
use crate::leaving::Wait;
use crate::reporter::REPORT_INTERVAL;
use crate::takes::{PassJoins, TakeEnded};
use crate::{AppState, ProjectView, grid_step_sent, lock, session_taken_now, play_session};

const RECORDED_EVENT: &str = "recorded";
const MIC_REFUSED_EVENT: &str = "mic-refused";
const MIC_HEARD_EVENT: &str = "mic-heard";
const LIVE_NOTES_EVENT: &str = "live-notes";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RecordedView {
    project: ProjectView,
    left_out: String,
    beatbox: Option<HitsCounted>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum RecordAnswer {
    Recording,
    NoMicrophone,
}

pub(crate) enum HandedOver {
    Recorded(Box<RecordedView>),
    MicRefused,
    MicHeard(MicHeard),
    LiveNotes(LiveNotesView),
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LiveNotesView {
    track_id: Option<u32>,
    notes: Vec<LiveNoteView>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LiveNoteView {
    pitch: u8,
    start_tick: u64,
    duration_ticks: u64,
    velocity: u8,
}

pub(crate) struct Gathering {
    recorded: RecordedNotes,
    gathered: Gathered,
    live_shown: LiveNotesView,
}

impl Gathering {
    pub(crate) fn from(recorded: RecordedNotes) -> Gathering {
        Gathering { recorded, gathered: Gathered::default(), live_shown: LiveNotesView::default() }
    }

    fn live_to_send(&mut self, now: LiveNotesView) -> Option<LiveNotesView> {
        let sent = live_notes_to_send(&self.live_shown, now)?;
        self.live_shown = sent.clone();
        Some(sent)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Gathered {
    notes: Vec<RecordedNote>,
    held: Vec<HeldNote>,
}

impl Gathered {
    fn ended(&mut self, note: RecordedNote) {
        self.held.retain(|held| held.pitch != note.pitch);
        self.notes.push(note);
    }

    fn held(&mut self, held: HeldNote) {
        self.held.retain(|other| other.pitch != held.pitch);
        self.held.push(held);
    }

    fn pass_ended(&mut self) -> Vec<RecordedNote> {
        self.held.clear();
        std::mem::take(&mut self.notes)
    }
}

const SHORTEST_LIVE_NOTE_TICKS: u64 = 1;

fn live_notes(gathered: &Gathered, track: TrackId, now_tick: u64) -> LiveNotesView {
    let ended = gathered.notes.iter().filter(|note| note.track == track).map(LiveNoteView::ended);
    let held = gathered.held.iter().filter(|held| held.track == track).map(|held| LiveNoteView::held_until(held, now_tick));
    let notes: Vec<LiveNoteView> = ended.chain(held).collect();
    if notes.is_empty() { LiveNotesView::default() } else { LiveNotesView { track_id: Some(track.0), notes } }
}

impl LiveNoteView {
    fn ended(note: &RecordedNote) -> LiveNoteView {
        LiveNoteView { pitch: note.pitch, start_tick: note.start_tick, duration_ticks: note.duration_ticks, velocity: note.velocity }
    }

    fn held_until(held: &HeldNote, now_tick: u64) -> LiveNoteView {
        let duration_ticks = now_tick.saturating_sub(held.start_tick).max(SHORTEST_LIVE_NOTE_TICKS);
        LiveNoteView { pitch: held.pitch, start_tick: held.start_tick, duration_ticks, velocity: held.velocity }
    }
}

fn live_notes_to_send(shown: &LiveNotesView, now: LiveNotesView) -> Option<LiveNotesView> {
    (*shown != now).then_some(now)
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Ended {
    Pass(PlayNumber, Vec<RecordedNote>),
    Take(PlayNumber, Vec<RecordedNote>),
}

#[tauri::command]
pub(crate) fn record(state: tauri::State<'_, AppState>, track_id: u32, count_in: bool) -> Result<RecordAnswer, String> {
    begin_recording(&state, track_id, count_in)
}

fn begin_recording(state: &AppState, track_id: u32, count_in: bool) -> Result<RecordAnswer, String> {
    let (track, voice_take) = {
        let session = session_taken_now(&state.session)?;
        let track = recordable(&session, track_id)?;
        (track, voice_take_onto(session.project(), track))
    };
    let saw_folder = lock(&state.voice, "voice")?.saw_folder();
    let listens = voice_take.map(|take| listens_for(take, saw_folder));
    let mut engine = lock(&state.engine, "engine")?;
    let mut takes = lock(&state.takes, "takes")?;
    if takes.current().is_some_and(|take| engine.is_still_taking(take)) {
        return Ok(RecordAnswer::Recording);
    }
    let mut voice = lock(&state.voice, "voice")?;
    if let Some(stopped_on) = state.keys.take_ended() {
        takes.set_aside(stopped_on, voice.end());
    }
    if let Some(listens) = listens
        && let Err(not_started) = voice.start(listens)
    {
        return answer_when_the_mic_did_not_open(not_started);
    }
    takes.began(start_the_take(&mut engine, track, how_the_take_starts(count_in)));
    state.keys.record_onto(track);
    Ok(RecordAnswer::Recording)
}

fn start_the_take(engine: &mut EngineHandle, track: TrackId, start: TakeStart) -> PlayNumber {
    match start {
        TakeStart::CountingIn => engine.record_counting_in(track),
        TakeStart::AtOnce => engine.record(track),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TakeStart {
    CountingIn,
    AtOnce,
}

fn how_the_take_starts(count_in: bool) -> TakeStart {
    if count_in { TakeStart::CountingIn } else { TakeStart::AtOnce }
}

fn answer_when_the_mic_did_not_open(not_started: NotStarted) -> Result<RecordAnswer, String> {
    match not_started {
        NotStarted::NoMicrophone => Ok(RecordAnswer::NoMicrophone),
        NotStarted::Teaching => Err(format!("SAW is listening for sounds to teach in {}: stop that first", crate::teach_sounds_window::WINDOW_NAME)),
        NotStarted::Failed(why) => Err(format!("the microphone did not open: {why}")),
    }
}

fn recordable(session: &Session, track_id: u32) -> Result<TrackId, String> {
    keys_go_to(session, Some(track_id)).ok_or_else(|| format!("track {track_id} cannot be recorded onto: it is not an instrument track of this project"))
}

pub(crate) fn spawn_recorder(app: AppHandle) {
    thread::spawn(move || {
        let Err(error) = hand_over_each_take(&app);
        eprintln!("takes are no longer recorded: {error}");
    });
}

fn hand_over_each_take(app: &AppHandle) -> Result<Infallible, String> {
    loop {
        thread::sleep(REPORT_INTERVAL);
        for handed_over in takes_handed_over(&app.state::<AppState>())? {
            emit_handed_over(app, handed_over);
        }
    }
}

pub(crate) fn take_kept(state: &AppState, mut wait: impl FnMut() -> Wait) -> Result<Vec<HandedOver>, String> {
    end_any_take(state)?;
    let mut handed_over = Vec::new();
    loop {
        {
            let mut gathering = lock(&state.recorder, "recorder")?;
            handed_over.extend(takes_handed_over_from(state, &mut gathering)?);
            if lock(&state.takes, "takes")?.none_waiting() {
                return Ok(handed_over);
            }
        }
        if wait() == Wait::GiveUp {
            eprintln!("a take had not reached the project when SAW stopped waiting for it");
            return Ok(handed_over);
        }
    }
}

fn end_any_take(state: &AppState) -> Result<(), String> {
    let mut engine = lock(&state.engine, "engine")?;
    if lock(&state.takes, "takes")?.current().is_some_and(|take| engine.is_still_taking(take)) {
        engine.stop();
    }
    Ok(())
}

pub(crate) fn emit_handed_over(app: &AppHandle, handed_over: HandedOver) {
    let _ = match handed_over {
        HandedOver::Recorded(recorded_view) => app.emit(RECORDED_EVENT, &recorded_view),
        HandedOver::MicRefused => app.emit(MIC_REFUSED_EVENT, ()),
        HandedOver::MicHeard(heard) => app.emit(MIC_HEARD_EVENT, heard),
        HandedOver::LiveNotes(live) => app.emit(LIVE_NOTES_EVENT, live),
    };
}

fn takes_handed_over(state: &AppState) -> Result<Vec<HandedOver>, String> {
    takes_handed_over_from(state, &mut *lock(&state.recorder, "recorder")?)
}

fn takes_handed_over_from(state: &AppState, gathering: &mut Gathering) -> Result<Vec<HandedOver>, String> {
    listen(state)?;
    let heard = mic_readout(state)?.map(HandedOver::MicHeard);
    let keys_take = keys_take_now(state)?;
    let (still_gathering, ended) = passes_ended(std::mem::take(&mut gathering.gathered), gathering.recorded.by_ref());
    gathering.gathered = still_gathering;
    let joined: Vec<Vec<HandedOver>> = ended.iter().map(|ended| ended_joined(state, ended)).collect::<Result<_, _>>()?;
    let by_voice = voice_passes_over(state)?;
    let live_sent = gathering.live_to_send(live_notes_now(keys_take, &gathering.gathered));
    Ok(heard.into_iter().chain(joined.into_iter().flatten()).chain(by_voice).chain(live_sent.map(HandedOver::LiveNotes)).collect())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct KeysTake {
    track: TrackId,
    now_tick: u64,
}

fn keys_take_now(state: &AppState) -> Result<Option<KeysTake>, String> {
    let (recording, now_tick) = {
        let engine = lock(&state.engine, "engine")?;
        (engine.is_recording(), engine.playhead_tick())
    };
    if !recording || lock(&state.voice, "voice")?.is_taking() {
        return Ok(None);
    }
    Ok(state.keys.recording().map(|track| KeysTake { track, now_tick }))
}

fn live_notes_now(keys_take: Option<KeysTake>, gathered: &Gathered) -> LiveNotesView {
    keys_take.map_or_else(LiveNotesView::default, |take| live_notes(gathered, take.track, take.now_tick))
}

fn listen(state: &AppState) -> Result<(), String> {
    let moment = take_moment(&*lock(&state.engine, "engine")?);
    if lock(&state.voice, "voice")?.hear(moment) == Heard::RefusedJustNow {
        lock(&state.engine, "engine")?.stop();
    }
    Ok(())
}

fn take_moment(engine: &EngineHandle) -> TakeMoment {
    let anchor = engine.when_heard();
    if engine.is_recording() {
        TakeMoment::Recording(anchor)
    } else if engine.count_in_beat().is_some() {
        TakeMoment::CountingIn(anchor)
    } else {
        TakeMoment::NoTake
    }
}

fn mic_readout(state: &AppState) -> Result<Option<MicHeard>, String> {
    if take_moment(&*lock(&state.engine, "engine")?) == TakeMoment::NoTake {
        return Ok(None);
    }
    let Some(lately) = lock(&state.voice, "voice")?.heard_lately() else { return Ok(None) };
    Ok(Some(mic_heard(lately, session_taken_now(&state.session)?.project())))
}

fn passes_ended(gathering: Gathered, drained: impl Iterator<Item = Recorded>) -> (Gathered, Vec<Ended>) {
    drained.fold((gathering, Vec::new()), |(mut gathering, mut ended), recorded| {
        match recorded {
            Recorded::Note(note) => gathering.ended(note),
            Recorded::Held(held) => gathering.held(held),
            Recorded::EndOfPass(take) => ended.push(Ended::Pass(take, gathering.pass_ended())),
            Recorded::EndOfTake(take) => ended.push(Ended::Take(take, gathering.pass_ended())),
        }
        (gathering, ended)
    })
}

fn ended_joined(state: &AppState, ended: &Ended) -> Result<Vec<HandedOver>, String> {
    match ended {
        Ended::Pass(take, pass) => pass_joined(state, *take, pass),
        Ended::Take(take, last_pass) => take_joined(state, *take, last_pass),
    }
}

fn pass_joined(state: &AppState, take: PlayNumber, pass: &[RecordedNote]) -> Result<Vec<HandedOver>, String> {
    let Some(track) = track_the_pass_joins(state, take)? else { return Ok(Vec::new()) };
    passes_joined(state, track, &PassesHeard::played(played_on(track, pass)))
}

fn track_the_pass_joins(state: &AppState, take: PlayNumber) -> Result<Option<TrackId>, String> {
    let takes = lock(&state.takes, "takes")?;
    match takes.pass_joins(take) {
        PassJoins::Current => {
            let mut voice = lock(&state.voice, "voice")?;
            if voice.is_taking() {
                voice.pass_ended();
                return Ok(None);
            }
            Ok(state.keys.recording())
        }
        PassJoins::Onto(track) => Ok(Some(track)),
        PassJoins::Nowhere => Ok(None),
    }
}

fn voice_passes_over(state: &AppState) -> Result<Vec<HandedOver>, String> {
    let Some(track) = state.keys.recording() else { return Ok(Vec::new()) };
    if !lock(&state.voice, "voice")?.waits_on_a_pass() {
        return Ok(Vec::new());
    }
    let project = session_taken_now(&state.session)?.project().clone();
    let Some((to_join, listens)) = lock(&state.voice, "voice")?.passes_to_join(&project, state.sample_rate) else { return Ok(Vec::new()) };
    let heard = heard_passes(&to_join, &listens, &project, track, state.sample_rate);
    let hits = lock(&state.voice, "voice")?.counted(heard.hits);
    passes_joined(state, track, &PassesHeard { hits, ..heard })
}

fn take_joined(state: &AppState, take: PlayNumber, last_pass: &[RecordedNote]) -> Result<Vec<HandedOver>, String> {
    let Some((track, by_voice)) = what_the_take_leaves(state, take)? else { return Ok(Vec::new()) };
    let Some(by_voice) = by_voice else { return passes_joined(state, track, &PassesHeard::played(played_on(track, last_pass))) };
    let project = session_taken_now(&state.session)?.project().clone();
    match by_voice.ended(&project, track, state.sample_rate) {
        VoiceTakeEnded::Refused => Ok(vec![HandedOver::MicRefused]),
        VoiceTakeEnded::Passes(heard) => {
            lock(&state.voice, "voice")?.landed(track, heard.hits);
            passes_joined(state, track, &heard)
        }
    }
}

fn what_the_take_leaves(state: &AppState, take: PlayNumber) -> Result<Option<(TrackId, Option<VoiceTake>)>, String> {
    let mut takes = lock(&state.takes, "takes")?;
    match takes.ended(take) {
        TakeEnded::Current => {
            let Some(track) = state.keys.take_ended() else { return Ok(None) };
            Ok(Some((track, lock(&state.voice, "voice")?.end())))
        }
        TakeEnded::SetAside { track, by_voice } => Ok(Some((track, by_voice.map(|by_voice| *by_voice)))),
        TakeEnded::Unknown => Ok(None),
    }
}

fn passes_joined(state: &AppState, track: TrackId, heard: &PassesHeard) -> Result<Vec<HandedOver>, String> {
    let joined: Vec<Option<RecordedView>> = heard
        .passes
        .iter()
        .map(|pass| match pass {
            PassHeard::Played(played) => joined(state, played.len(), heard.hits, |session, step| Ok((session.record_pass(track, played, step)?, ()))).map(|(view, _)| view),
            PassHeard::Beatboxed(beatboxed) => beatbox_joined(state, track, beatboxed, heard.hits),
        })
        .collect::<Result<_, _>>()?;
    Ok(joined.into_iter().flatten().map(|view| HandedOver::Recorded(Box::new(view))).collect())
}

fn beatbox_joined(state: &AppState, track: TrackId, beatboxed: &BeatboxPassHeard, hits: Option<HitsCounted>) -> Result<Option<RecordedView>, String> {
    let (view, landed) = joined(state, beatboxed.pass.notes.len(), hits, |session, step| session.record_beatbox_pass(track, &beatboxed.pass, step))?;
    if let Some(landed) = landed {
        lock(&state.voice, "voice")?.beatbox_pass_landed(track, landed, beatboxed.hits.clone());
    }
    Ok(view)
}

fn joined<Kept>(
    state: &AppState,
    played: usize,
    beatbox: Option<HitsCounted>,
    land: impl FnOnce(&mut Session, Option<u64>) -> Result<(PassJoined, Kept), CommandError>,
) -> Result<(Option<RecordedView>, Option<Kept>), String> {
    if played == 0 {
        return Ok((None, None));
    }
    let mut session = session_taken_now(&state.session)?;
    let joined = land(&mut session, grid_step_sent(state));
    let session = play_session(state, session)?;
    match joined {
        Ok((PassJoined { left_out, .. }, kept)) => Ok((Some(RecordedView { project: ProjectView::of(&session), left_out: left_out.in_words(), beatbox }), Some(kept))),
        Err(refused) => {
            eprintln!("a pass of {played} notes was not kept: {refused}");
            Ok((None, None))
        }
    }
}

fn played_on(track: TrackId, take: &[RecordedNote]) -> Vec<Note> {
    take.iter()
        .filter(|note| note.track == track)
        .map(|note| Note::new(note.pitch, note.start_tick, note.duration_ticks, note.velocity))
        .collect()
}

#[cfg(test)]
mod tests {
    use saw_core::{Command, Cycling, Key, KeyChange, Pad, Project, ProjectSettings, RecordInput, Sound, TimeSignature, TrackKind, TrackSetting};
    use saw_engine::{
        AudioProcessor, FakeKeyboard, Moment, OutputTimestamp, Sequence, create_engine,
    };

    use super::*;
    use crate::dictating::begin_dictation;
    use crate::dictation::fake::FakeRecognizer;
    use crate::dictation::{Dictation, DictationAnswer};
    use crate::humming::Voice;
    use crate::testing::app_state_on;
    use crate::testing::synthetic_hits::{A_HIT, MIC_RATE, SUNG, TemporaryFolder, burst, mic_hearing, silence, sine, thump, tick};

    const SAMPLE_RATE: u32 = 48_000;
    const STEREO: usize = 2;
    const BLOCK_FRAMES: usize = 480;
    const FRAMES_A_TICK: u64 = 25;
    const BEAT: u64 = 960;
    const BAR: u64 = 4 * BEAT;
    const A_BEAT_OF_FRAMES: usize = (BEAT * FRAMES_A_TICK) as usize;
    const PAST_A_RELEASE: usize = SAMPLE_RATE as usize / 2;
    const HEARD: f32 = 0.01;
    const NOTE_ON: u8 = 0x90;
    const NOTE_OFF: u8 = 0x80;
    const C4: u8 = 60;
    const E4: u8 = 64;
    const G4: u8 = 67;
    const FIRM: u8 = 100;
    const KEYS: &str = "Keys";
    const SYNTH: TrackKind = TrackKind::Instrument(Sound::Synth);
    const DRUMS: TrackKind = TrackKind::Instrument(Sound::DrumKit);
    const KIT: usize = 2;
    const C4_HZ: f32 = 261.63;
    const E4_HZ: f32 = 329.63;
    const G4_HZ: f32 = 392.0;
    const C5: u8 = 72;
    const C_SHARP4: u8 = 61;
    const D4: u8 = 62;
    const C_SHARP4_HZ: f32 = 277.18;
    const A4: u8 = 69;
    const A4_HZ: f32 = 440.0;
    const BELOW_THE_QUIET_LEVEL: f32 = 0.0005;
    const A_SIXTEENTH: u64 = BEAT / 4;
    const LEAD_IN: u64 = BEAT / 5;
    const BLOCK_TICKS: u64 = BLOCK_FRAMES as u64 / FRAMES_A_TICK;
    const CLOCK_STARTS: Moment = Moment::from_nanos(5_000_000_000);
    const AN_EIGHTH_OF_SECONDS: f32 = 0.25;
    const BEFORE_THE_FIRST_HIT: f32 = 0.1;

    struct Recording {
        state: AppState,
        processor: AudioProcessor,
        keyboard: FakeKeyboard,
        recognizer: FakeRecognizer,
        tracks: [TrackId; 3],
        rendered: u64,
    }

    const A_SECOND_OF_BLOCKS: usize = SAMPLE_RATE as usize / BLOCK_FRAMES;

    fn rendered_for(processor: &mut AudioProcessor, rendered: &mut u64, frames: usize) -> f32 {
        let mut block = vec![0.0; BLOCK_FRAMES * STEREO];
        let mut loudest: f32 = 0.0;
        for _ in 0..frames / BLOCK_FRAMES {
            let now = CLOCK_STARTS.after_samples(*rendered, SAMPLE_RATE);
            processor.process_heard_at(&mut block, STEREO, OutputTimestamp { callback: now, playback: now });
            *rendered += BLOCK_FRAMES as u64;
            loudest = block.iter().fold(loudest, |loudest, sample| loudest.max(sample.abs()));
        }
        loudest
    }

    fn c_e_g_a_beat_each() -> Vec<f32> {
        [silence(0.1), sine(C4_HZ, 0.4), silence(0.1), sine(E4_HZ, 0.4), silence(0.1), sine(G4_HZ, 0.4), silence(0.5)].concat()
    }

    impl Recording {
        fn of_two_synths_with_the_second_muted() -> Recording {
            Self::with_keyboards(&[KEYS])
        }

        fn cycling_a_bar() -> Recording {
            Self::built(&[KEYS], |project| project.set_loop(0, BAR))
        }

        fn a_bar_long_with_the_cycle_off() -> Recording {
            Self::a_bar_long_with_the_cycle_off_over(BAR)
        }

        fn a_bar_long_with_the_cycle_off_over(cycle_end: u64) -> Recording {
            Self::built(&[KEYS], |project| {
                project.apply(Command::SetLength { bars: 1 }).unwrap();
                project.set_loop(0, cycle_end);
                project.apply(Command::SetCycling { cycling: Cycling::Off }).unwrap();
            })
        }

        fn with_keyboards(names: &[&str]) -> Recording {
            Self::built(names, |_| {})
        }

        fn built(names: &[&str], cycle: impl FnOnce(&mut Project)) -> Recording {
            let mut project = Project::new(120.0, TimeSignature::new(4, 4));
            cycle(&mut project);
            let tracks = [project.add_track_of_kind("One", SYNTH), project.add_track_of_kind("Two", SYNTH), project.add_track_of_kind("Kit", DRUMS)];
            let mut session = Session::new(project);
            session.set_track_setting(tracks[1], TrackSetting::Muted(true)).unwrap();
            let (mut handle, processor) = create_engine(SAMPLE_RATE);
            handle.load(Sequence::from_project(&session.audible(), SAMPLE_RATE));
            let keyboard = FakeKeyboard::named(names);
            let recognizer = FakeRecognizer::granted();
            let mut state = app_state_on(handle, keyboard.clone(), session, SAMPLE_RATE);
            *state.dictation.get_mut().unwrap() = Dictation::from(Box::new(recognizer.clone()), Box::new(mic_hearing(&sine(A4_HZ, 1.0), CLOCK_STARTS)));
            Recording { state, processor, keyboard, recognizer, tracks, rendered: 0 }
        }

        fn records_voice(&self) {
            self.state.session.lock().unwrap().set_record_input(RecordInput::Voice);
        }

        fn in_c_major_with_key_snap(&self, on: bool) {
            let mut session = self.state.session.lock().unwrap();
            let c_major = KeyChange::Set(Key::new(0, "major").unwrap());
            session.set_project(ProjectSettings { key: Some(c_major), ..ProjectSettings::default() }).unwrap();
            session.set_key_snap(on);
        }

        fn mic_will_hear(&self, samples: &[f32]) {
            *self.state.voice.lock().unwrap() = Voice::from(Box::new(mic_hearing(samples, self.now())));
        }

        fn now(&self) -> Moment {
            CLOCK_STARTS.after_samples(self.rendered, SAMPLE_RATE)
        }

        fn hum_onto(&mut self, index: usize, samples: &[f32]) -> Vec<HandedOver> {
            self.mic_will_hear(samples);
            self.record_the_track_showing(index);
            self.run(A_BEAT_OF_FRAMES);
            let while_humming = self.hand_over();
            assert!(while_humming.is_empty(), "nothing joins before stop");
            self.run(samples.len() * SAMPLE_RATE as usize / MIC_RATE as usize);
            self.stop();
            self.hand_over()
        }

        fn current_take(&self) -> PlayNumber {
            self.state.takes.lock().unwrap().current().expect("a take")
        }

        fn is_taking(&self) -> bool {
            self.state.voice.lock().unwrap().is_taking()
        }

        fn undo(&self) -> Option<Vec<saw_core::NoteRef>> {
            self.state.session.lock().unwrap().undo().unwrap()
        }

        fn is_recording(&self) -> bool {
            self.state.engine.lock().unwrap().is_recording()
        }

        fn show(&self, index: usize) {
            self.state.keys.show(Some(self.tracks[index]));
        }

        fn record_the_track_showing(&self, index: usize) {
            self.show(index);
            begin_recording(&self.state, self.tracks[index].0, false).unwrap();
        }

        fn count_in_and_record_the_track_showing(&self, index: usize) {
            self.show(index);
            begin_recording(&self.state, self.tracks[index].0, true).unwrap();
        }

        fn count_in_beat(&self) -> Option<u32> {
            self.state.engine.lock().unwrap().count_in_beat()
        }

        fn is_playing(&self) -> bool {
            self.state.engine.lock().unwrap().is_playing()
        }

        fn seek_to_tick(&self, tick: u64) {
            self.state.engine.lock().unwrap().seek(tick * FRAMES_A_TICK);
        }

        fn play(&self) {
            self.state.engine.lock().unwrap().toggle();
        }

        fn stop(&self) {
            self.state.engine.lock().unwrap().toggle();
        }

        fn play_a_beat_of(&mut self, pitch: u8) -> f32 {
            self.keyboard.send(KEYS, &[NOTE_ON, pitch, FIRM]);
            let loudest = self.run(A_BEAT_OF_FRAMES);
            self.keyboard.send(KEYS, &[NOTE_OFF, pitch, 0]);
            loudest
        }

        fn run(&mut self, frames: usize) -> f32 {
            rendered_for(&mut self.processor, &mut self.rendered, frames)
        }

        fn leaving<T>(&mut self, leave: impl FnOnce(&AppState, &mut dyn FnMut() -> Wait) -> T) -> T {
            let Recording { state, processor, rendered, .. } = self;
            let mut blocks_left = A_SECOND_OF_BLOCKS;
            let mut the_audio_thread_plays_on = || {
                rendered_for(processor, rendered, BLOCK_FRAMES);
                blocks_left -= 1;
                if blocks_left == 0 { Wait::GiveUp } else { Wait::Again }
            };
            leave(state, &mut the_audio_thread_plays_on)
        }

        fn saved_as_it_is(&self) {
            let mut session = self.state.session.lock().unwrap();
            let point = session.save_point();
            session.mark_saved(point);
            *self.state.where_saved.lock().unwrap() = crate::where_saved::WhereSaved::In(std::path::PathBuf::from("/Music/SAW/Song.saw"));
        }

        fn hand_over_all(&mut self) -> Vec<HandedOver> {
            self.run(BLOCK_FRAMES);
            self.drain_all()
        }

        fn drain_all(&mut self) -> Vec<HandedOver> {
            takes_handed_over(&self.state).unwrap()
        }

        fn hand_over(&mut self) -> Vec<HandedOver> {
            self.run(BLOCK_FRAMES);
            self.drain()
        }

        fn drain(&mut self) -> Vec<HandedOver> {
            self.drain_all().into_iter().filter(|handed_over| !matches!(handed_over, HandedOver::MicHeard(_) | HandedOver::LiveNotes(_))).collect()
        }

        fn live_notes_sent(&mut self) -> Vec<LiveNotesView> {
            self.hand_over_all()
                .into_iter()
                .filter_map(|handed_over| match handed_over {
                    HandedOver::LiveNotes(live) => Some(live),
                    _ => None,
                })
                .collect()
        }

        fn readouts(&mut self) -> Vec<MicHeard> {
            self.hand_over_all()
                .into_iter()
                .filter_map(|handed_over| match handed_over {
                    HandedOver::MicHeard(heard) => Some(heard),
                    _ => None,
                })
                .collect()
        }

        fn rest(&mut self, beats: usize) -> f32 {
            self.run(beats * A_BEAT_OF_FRAMES)
        }

        fn a_pass_beginning_with(&mut self, pitch: u8) -> Vec<HandedOver> {
            self.play_a_beat_of(pitch);
            let handed_over = self.drain();
            self.rest(3);
            handed_over
        }

        fn undone_one_at_a_time(&self, index: usize) -> Vec<Vec<u8>> {
            std::iter::from_fn(|| self.undo().map(|_| self.notes_on(index).into_iter().map(|(pitch, _, _)| pitch).collect())).collect()
        }

        fn velocities_on(&self, index: usize, pitch: u8) -> Vec<u8> {
            let session = self.state.session.lock().unwrap();
            let mut notes: Vec<(u64, u8)> = session
                .project()
                .timeline_notes()
                .into_iter()
                .filter(|note| note.track == self.tracks[index] && note.pitch == pitch)
                .map(|note| (note.start_tick, note.velocity))
                .collect();
            notes.sort();
            notes.into_iter().map(|(_, velocity)| velocity).collect()
        }

        fn notes_on(&self, index: usize) -> Vec<(u8, u64, u64)> {
            let session = self.state.session.lock().unwrap();
            let track = self.tracks[index];
            let mut notes: Vec<(u8, u64, u64)> = session
                .project()
                .timeline_notes()
                .into_iter()
                .filter(|note| note.track == track)
                .map(|note| (note.pitch, note.start_tick, note.duration_ticks))
                .collect();
            notes.sort();
            notes
        }

        fn playhead_tick(&self) -> u64 {
            self.state.engine.lock().unwrap().playhead_tick()
        }
    }

    fn recorded(pitch: u8, start_tick: u64) -> RecordedNote {
        RecordedNote { track: TrackId(1), pitch, velocity: FIRM, start_tick, duration_ticks: BEAT }
    }

    fn live(pitch: u8, start_tick: u64, duration_ticks: u64) -> LiveNoteView {
        LiveNoteView { pitch, start_tick, duration_ticks, velocity: FIRM }
    }

    fn held_note(pitch: u8, start_tick: u64) -> HeldNote {
        HeldNote { track: TrackId(1), pitch, velocity: FIRM, start_tick }
    }

    fn live_on(track: TrackId, notes: Vec<LiveNoteView>) -> LiveNotesView {
        LiveNotesView { track_id: Some(track.0), notes }
    }

    #[test]
    fn the_live_notes_are_the_pass_so_far_on_the_track_recorded_and_each_held_note_up_to_now() {
        let take = PlayNumber::default();
        let on_another_track = RecordedNote { track: TrackId(2), ..recorded(G4, 0) };
        let drained = [Recorded::Note(recorded(C4, 0)), Recorded::Note(on_another_track), Recorded::Held(held_note(E4, BEAT))];

        let (gathered, _) = passes_ended(Gathered::default(), drained.into_iter());

        assert_eq!(live_notes(&gathered, TrackId(1), BEAT + 100), live_on(TrackId(1), vec![live(C4, 0, BEAT), live(E4, BEAT, 100)]));
        assert_eq!(live_notes(&gathered, TrackId(1), BEAT + 300).notes[1], live(E4, BEAT, 300), "a held note grows with the playhead");
        assert_eq!(live_notes(&gathered, TrackId(1), BEAT - 50).notes[1], live(E4, BEAT, 1), "never shorter than a tick");

        let (gathered, _) = passes_ended(gathered, [Recorded::Note(recorded(E4, BEAT))].into_iter());
        assert_eq!(live_notes(&gathered, TrackId(1), 9 * BEAT).notes, vec![live(C4, 0, BEAT), live(E4, BEAT, BEAT)], "the key came up: its note, no longer held");

        let (gathered, _) = passes_ended(gathered, [Recorded::Held(held_note(G4, 2 * BEAT)), Recorded::EndOfPass(take)].into_iter());
        assert_eq!(live_notes(&gathered, TrackId(1), 9 * BEAT), LiveNotesView::default(), "a new pass starts with nothing live");
    }

    #[test]
    fn live_notes_are_sent_only_when_they_change() {
        let shown = live_on(TrackId(1), vec![live(C4, 0, BEAT)]);
        assert_eq!(live_notes_to_send(&shown, shown.clone()), None);
        assert_eq!(live_notes_to_send(&shown, LiveNotesView::default()), Some(LiveNotesView::default()));
        assert_eq!(live_notes_to_send(&LiveNotesView::default(), LiveNotesView::default()), None);
    }

    #[test]
    fn while_recording_the_notes_heard_so_far_and_the_held_ones_up_to_now_are_sent_and_after_stop_one_empty_then_none() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        let track = recording.tracks[0];
        recording.record_the_track_showing(0);
        recording.play_a_beat_of(C4);
        recording.keyboard.send(KEYS, &[NOTE_ON, E4, FIRM]);
        recording.rest(1);

        let while_held = recording.live_notes_sent();
        let now = recording.playhead_tick();
        assert_eq!(while_held, vec![live_on(track, vec![live(C4, 0, BEAT), live(E4, BEAT, now - BEAT)])]);
        assert!(now - BEAT >= BEAT, "the held note has grown a beat");

        recording.keyboard.send(KEYS, &[NOTE_OFF, E4, 0]);
        recording.stop();
        assert_eq!(recording.live_notes_sent(), vec![LiveNotesView::default()], "at stop the live notes go");
        assert_eq!(recording.live_notes_sent(), vec![], "and none are sent after");
        assert_eq!(recording.notes_on(0).len(), 2, "the take landed");
    }

    #[test]
    fn on_a_cycle_a_pass_joins_the_track_at_its_end_and_the_next_pass_is_live_with_only_its_own_notes() {
        let mut recording = Recording::cycling_a_bar();
        let track = recording.tracks[0];
        recording.record_the_track_showing(0);
        recording.play_a_beat_of(C4);
        recording.rest(3);
        recording.play_a_beat_of(E4);

        let sent = recording.live_notes_sent();

        assert_eq!(recording.notes_on(0), vec![(C4, 0, BEAT)], "pass one has joined");
        assert_eq!(sent.last(), Some(&live_on(track, vec![live(E4, 0, BEAT)])), "pass two is live over it");
    }

    #[test]
    fn playing_keys_without_recording_sends_no_live_notes() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.show(0);
        recording.play();
        recording.play_a_beat_of(C4);
        assert_eq!(recording.live_notes_sent(), vec![]);
    }

    #[test]
    fn with_no_microphone_the_answer_is_that_there_is_none() {
        assert_eq!(answer_when_the_mic_did_not_open(NotStarted::NoMicrophone), Ok(RecordAnswer::NoMicrophone));
    }

    #[test]
    fn while_saw_listens_for_sounds_to_teach_a_take_is_refused_and_told_where_to_stop_it() {
        assert_eq!(
            answer_when_the_mic_did_not_open(NotStarted::Teaching),
            Err("SAW is listening for sounds to teach in Teach Your Sounds: stop that first".to_string())
        );
    }

    #[test]
    fn a_microphone_that_failed_to_open_is_refused_with_its_reason() {
        assert_eq!(
            answer_when_the_mic_did_not_open(NotStarted::Failed("the device is busy".to_string())),
            Err("the microphone did not open: the device is busy".to_string())
        );
    }

    #[test]
    fn each_pass_ends_at_its_marker_the_take_at_its_own_and_the_next_take_starts_empty() {
        let take = PlayNumber::default();
        let drained = [
            Recorded::Note(recorded(C4, 0)),
            Recorded::EndOfPass(take),
            Recorded::Note(recorded(E4, BEAT)),
            Recorded::EndOfTake(take),
            Recorded::Note(recorded(G4, 0)),
        ];

        let (gathering, ended) = passes_ended(Gathered::default(), drained.into_iter());

        assert_eq!(ended, vec![Ended::Pass(take, vec![recorded(C4, 0)]), Ended::Take(take, vec![recorded(E4, BEAT)])]);
        assert_eq!(gathering.notes, vec![recorded(G4, 0)]);
        assert_eq!(passes_ended(gathering, [Recorded::EndOfTake(take)].into_iter()).1, vec![Ended::Take(take, vec![recorded(G4, 0)])]);
    }

    #[test]
    fn notes_played_between_record_and_stop_join_the_track_showing_as_one_undo_step_that_undo_takes_away() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.record_the_track_showing(0);

        recording.play_a_beat_of(C4);
        recording.play_a_beat_of(E4);
        recording.play_a_beat_of(G4);
        assert_eq!(recording.hand_over().len(), 0, "nothing joins before stop");
        recording.stop();
        let sent = recording.hand_over();

        assert_eq!(sent.len(), 1, "the page is sent the project once");
        assert_eq!(recording.notes_on(0), vec![(C4, 0, BEAT), (E4, BEAT, BEAT), (G4, 2 * BEAT, BEAT)]);
        assert_eq!(recording.notes_on(1), vec![]);
        recording.undo();
        assert_eq!(recording.notes_on(0), vec![], "one undo takes the whole take away");
    }

    fn recording_a_beat_of_c4_into_a_saved_unchanged_project() -> Recording {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.saved_as_it_is();
        recording.record_the_track_showing(0);
        recording.play_a_beat_of(C4);
        assert!(recording.hand_over().is_empty(), "nothing joins while the take runs");
        assert!(!crate::quit::has_unsaved_work_in(&recording.state.session, &recording.state.where_saved), "the take is not counted while it runs");
        recording
    }

    #[test]
    fn quitting_while_recording_into_a_saved_unchanged_project_keeps_the_take_and_then_reports_unsaved_changes() {
        let mut recording = recording_a_beat_of_c4_into_a_saved_unchanged_project();
        let mut shown = Vec::new();

        let unsaved = recording.leaving(|state, wait| crate::quit::unsaved_once_the_take_is_kept(state, wait, |handed_over| shown.push(handed_over)));

        assert!(unsaved, "the prompt counts the take");
        assert!(!recording.is_recording(), "the recording ended, as Stop ends it");
        assert_eq!(recording.notes_on(0), vec![(C4, 0, BEAT)]);
        assert_eq!(shown.iter().filter(|handed_over| matches!(handed_over, HandedOver::Recorded(_))).count(), 1, "the page is sent the take");
        recording.undo();
        assert_eq!(recording.notes_on(0), vec![], "the take is one undo step");
    }

    #[test]
    fn a_macos_quit_request_while_recording_keeps_the_take_before_the_quit_check_so_macos_waits_for_the_prompt() {
        let mut recording = recording_a_beat_of_c4_into_a_saved_unchanged_project();
        assert_eq!(crate::quit::on_macos_request(crate::quit::MacosQuit::NotWaiting), crate::quit::OnMacosRequest::AskThePage);

        let asked = recording.leaving(|state, wait| crate::quit::unsaved_once_the_take_is_kept(state, wait, |_| {}));

        assert_eq!(crate::quit::after_asking_the_page(asked), (crate::quit::MacosQuit::Waiting, crate::quit::ToMacos::Later), "macOS waits for the answer instead of quitting now");
        assert_eq!(recording.notes_on(0), vec![(C4, 0, BEAT)]);
    }

    #[test]
    fn new_or_open_while_recording_keeps_the_take_before_the_save_prompt() {
        let mut recording = recording_a_beat_of_c4_into_a_saved_unchanged_project();

        let settled = recording.leaving(|state, wait| crate::leaving::settled_before_leaving(state, wait, |_| {})).unwrap();

        let settled = serde_json::to_value(settled).unwrap();
        assert_eq!(settled["unsaved"], true, "the save prompt counts the take");
        assert_eq!(settled["notes"].as_array().map(Vec::len), Some(1), "the page is shown the take");
        assert!(!recording.is_recording());
        assert_eq!(recording.notes_on(0), vec![(C4, 0, BEAT)]);
    }

    #[test]
    fn leaving_while_only_playing_keeps_playing_and_waits_for_nothing() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.play();
        recording.run(BLOCK_FRAMES);
        let mut waited = 0;

        let kept = take_kept(&recording.state, || {
            waited += 1;
            Wait::GiveUp
        })
        .unwrap();

        assert!(kept.is_empty());
        assert_eq!(waited, 0);
        recording.run(BLOCK_FRAMES);
        assert!(recording.is_playing(), "a quit that is called off leaves the music playing");
    }

    #[test]
    fn leaving_while_the_audio_thread_has_stopped_gives_up_and_keeps_nothing_yet() {
        let mut recording = recording_a_beat_of_c4_into_a_saved_unchanged_project();
        let mut waited = 0;

        let kept = take_kept(&recording.state, || {
            waited += 1;
            if waited < 3 { Wait::Again } else { Wait::GiveUp }
        })
        .unwrap();

        assert!(kept.is_empty());
        assert_eq!(waited, 3);
        assert_eq!(recording.notes_on(0), vec![]);
        assert_eq!(recording.hand_over().len(), 1, "the take still joins once the audio thread plays on");
        assert_eq!(recording.notes_on(0), vec![(C4, 0, BEAT)]);
    }

    #[test]
    fn leaving_during_the_count_in_ends_it_with_nothing_kept_and_nothing_left_waiting() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.saved_as_it_is();
        recording.count_in_and_record_the_track_showing(0);
        recording.run(BLOCK_FRAMES);
        assert!(recording.count_in_beat().is_some());

        let settled = recording.leaving(|state, wait| crate::leaving::settled_before_leaving(state, wait, |_| {})).unwrap();

        assert_eq!(serde_json::to_value(settled).unwrap()["unsaved"], false);
        assert!(recording.state.takes.lock().unwrap().none_waiting());
        assert!(!recording.is_playing());
    }

    #[test]
    fn leaving_after_a_take_ran_to_the_projects_end_keeps_it_though_the_engine_has_already_stopped() {
        let mut recording = Recording::a_bar_long_with_the_cycle_off();
        recording.saved_as_it_is();
        recording.record_the_track_showing(0);
        recording.play_a_beat_of(C4);
        recording.rest(4);
        assert!(!recording.is_playing(), "the take ended at the project's end");

        let unsaved = recording.leaving(|state, wait| crate::quit::unsaved_once_the_take_is_kept(state, wait, |_| {}));

        assert!(unsaved);
        assert_eq!(recording.notes_on(0), vec![(C4, 0, BEAT)]);
    }

    const TEN_BLOCKS: usize = 10 * BLOCK_FRAMES;
    const TEN_BLOCKS_OF_TICKS: u64 = 192;

    fn a_beat_of_c4_played_ten_blocks_in(snap: bool, steps_sent: &[u64]) -> Vec<(u8, u64, u64)> {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.state.session.lock().unwrap().set_record_snap(snap);
        for step in steps_sent {
            crate::keep_grid_step(&recording.state, *step);
        }
        recording.record_the_track_showing(0);
        recording.run(TEN_BLOCKS);
        recording.play_a_beat_of(C4);
        recording.stop();
        recording.hand_over();
        recording.notes_on(0)
    }

    #[test]
    fn with_snap_on_a_pass_lands_its_starts_on_the_grid_step_the_page_sent_last_and_keeps_its_lengths() {
        assert_eq!(a_beat_of_c4_played_ten_blocks_in(true, &[A_SIXTEENTH]), vec![(C4, A_SIXTEENTH, BEAT)]);
        assert_eq!(a_beat_of_c4_played_ten_blocks_in(true, &[A_SIXTEENTH, BEAT / 2]), vec![(C4, 0, BEAT)]);
    }

    #[test]
    fn with_snap_off_or_no_step_sent_a_pass_keeps_its_timing_as_played() {
        assert_eq!(a_beat_of_c4_played_ten_blocks_in(false, &[A_SIXTEENTH]), vec![(C4, TEN_BLOCKS_OF_TICKS, BEAT)]);
        assert_eq!(a_beat_of_c4_played_ten_blocks_in(true, &[]), vec![(C4, TEN_BLOCKS_OF_TICKS, BEAT)]);
    }

    #[test]
    fn showing_another_track_while_recording_leaves_the_keys_and_the_take_on_the_track_being_recorded() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.record_the_track_showing(0);

        recording.show(1);
        let loudest = recording.play_a_beat_of(C4);
        recording.stop();
        recording.hand_over();

        assert!(loudest > HEARD, "the keys play the heard track being recorded, not the muted one showing");
        assert_eq!(recording.notes_on(0), vec![(C4, 0, BEAT)]);
        assert_eq!(recording.notes_on(1), vec![]);
    }

    #[test]
    fn after_the_take_the_keys_play_the_track_showing_again() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.record_the_track_showing(0);
        recording.show(1);
        recording.stop();
        recording.hand_over();
        recording.run(PAST_A_RELEASE);

        assert_eq!(recording.state.keys.recording(), None);
        assert_eq!(recording.play_a_beat_of(C4), 0.0, "the muted track showing");
    }

    #[test]
    fn record_while_recording_changes_nothing() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.record_the_track_showing(0);
        recording.play_a_beat_of(C4);

        begin_recording(&recording.state, recording.tracks[1].0, false).unwrap();
        recording.play_a_beat_of(E4);
        recording.stop();
        recording.hand_over();

        assert_eq!(recording.notes_on(0), vec![(C4, 0, BEAT), (E4, BEAT, BEAT)]);
        assert_eq!(recording.notes_on(1), vec![]);
    }

    #[test]
    fn dictation_cannot_start_while_recording() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.record_the_track_showing(0);
        recording.play_a_beat_of(C4);

        assert_eq!(begin_dictation(&recording.state), Ok(DictationAnswer::Recording));
        assert!(!recording.state.dictation.lock().unwrap().is_listening());
    }

    #[test]
    fn dictation_cannot_start_while_counting_in() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.count_in_and_record_the_track_showing(0);
        recording.run(BLOCK_FRAMES);

        assert_eq!(begin_dictation(&recording.state), Ok(DictationAnswer::Recording));
        assert!(!recording.state.dictation.lock().unwrap().is_listening());
    }

    #[test]
    fn dictation_cannot_start_while_humming() {
        let recording = Recording::of_two_synths_with_the_second_muted();
        recording.records_voice();
        recording.mic_will_hear(&sine(A4_HZ, 1.0));
        recording.record_the_track_showing(0);

        assert!(recording.is_taking());
        assert_eq!(begin_dictation(&recording.state), Ok(DictationAnswer::Recording));
    }

    #[test]
    fn dictation_starts_while_stopped_and_after_recording_stops() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.record_the_track_showing(0);
        recording.play_a_beat_of(C4);
        recording.stop();
        recording.hand_over();

        assert_eq!(begin_dictation(&recording.state), Ok(DictationAnswer::Listening));
    }

    #[test]
    fn dictation_hints_follow_a_renamed_track_the_next_time_it_starts() {
        let recording = Recording::of_two_synths_with_the_second_muted();
        begin_dictation(&recording.state).unwrap();
        let first = recording.recognizer.hints();
        recording.state.dictation.lock().unwrap().stop();

        let renamed = Command::RenameTrack { track: recording.tracks[0], name: "Lead Synth".to_string() };
        recording.state.session.lock().unwrap().edit(vec![renamed]).unwrap();
        begin_dictation(&recording.state).unwrap();
        let second = recording.recognizer.hints();

        assert!(first.contains(&"One".to_string()) && first.contains(&"Kit".to_string()), "the tracks' names are hints: {first:?}");
        assert!(second.contains(&"Lead Synth".to_string()), "the new name is a hint: {second:?}");
        assert!(!second.contains(&"One".to_string()), "the old name is not: {second:?}");
    }

    #[test]
    fn after_stop_the_playhead_goes_back_to_where_recording_began() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.seek_to_tick(BEAT);
        recording.record_the_track_showing(0);
        recording.play_a_beat_of(C4);
        assert!(recording.playhead_tick() > BEAT);

        recording.stop();
        recording.hand_over();
        recording.run(PAST_A_RELEASE);

        assert_eq!(recording.playhead_tick(), BEAT);
        assert_eq!(recording.notes_on(0), vec![(C4, BEAT, BEAT)]);
    }

    #[test]
    fn a_take_with_nothing_played_makes_no_step_and_sends_nothing() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.record_the_track_showing(0);
        recording.run(A_BEAT_OF_FRAMES);
        recording.stop();

        assert_eq!(recording.hand_over().len(), 0);
        assert_eq!(recording.state.keys.recording(), None, "the take is over");
        assert_eq!(recording.undo(), None, "no step to undo");
    }

    #[test]
    fn a_take_with_notes_past_the_project_end_hands_over_how_many_were_left_out_and_why() {
        let recording = Recording::of_two_synths_with_the_second_muted();
        recording.record_the_track_showing(0);
        let end = recording.state.session.lock().unwrap().project().length_ticks();
        let track = recording.tracks[0];
        let take = [RecordedNote { track, ..recorded(C4, 0) }, RecordedNote { track, ..recorded(E4, end) }, RecordedNote { track, ..recorded(G4, end + BEAT) }];

        let handed_over = take_joined(&recording.state, recording.current_take(), &take).unwrap();
        let [HandedOver::Recorded(handed)] = handed_over.as_slice() else { panic!("the take is handed over") };

        assert_eq!(handed.left_out, "2 notes were left out: 2 past the project's end.");
        assert_eq!(recording.notes_on(0), vec![(C4, 0, BEAT)]);
    }

    #[test]
    fn a_take_with_nothing_left_out_hands_over_no_words() {
        let recording = Recording::of_two_synths_with_the_second_muted();
        recording.record_the_track_showing(0);
        let take = [RecordedNote { track: recording.tracks[0], ..recorded(C4, 0) }];

        let handed_over = take_joined(&recording.state, recording.current_take(), &take).unwrap();
        let [HandedOver::Recorded(handed)] = handed_over.as_slice() else { panic!("the take is handed over") };
        assert_eq!(handed.left_out, "");
    }

    #[test]
    fn r_counts_in_a_bar_with_the_transport_held_then_records_the_keys_played_after_it_from_the_playhead() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.seek_to_tick(BEAT);
        recording.count_in_and_record_the_track_showing(0);
        recording.run(BLOCK_FRAMES);
        assert_eq!(recording.count_in_beat(), Some(1));
        assert!(!recording.is_playing() && !recording.is_recording());

        recording.play_a_beat_of(E4);
        recording.run(3 * A_BEAT_OF_FRAMES - BLOCK_FRAMES);
        assert_eq!(recording.count_in_beat(), None);
        assert!(recording.is_recording());
        recording.play_a_beat_of(C4);
        recording.stop();
        recording.hand_over();

        assert_eq!(recording.notes_on(0), vec![(C4, BEAT, BEAT)], "only the key after the count-in, from where recording began");
    }

    #[test]
    fn space_during_the_count_in_cancels_it_with_no_undo_step_and_frees_the_keys_for_the_next_take() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.count_in_and_record_the_track_showing(0);
        recording.play_a_beat_of(C4);

        recording.stop();
        let handed_over = recording.hand_over();
        recording.rest(4);

        assert_eq!(handed_over.len(), 0, "nothing is sent to the page");
        assert_eq!(recording.undo(), None, "no step to undo");
        assert_eq!(recording.state.keys.recording(), None, "the take that never began is over");
        assert!(!recording.is_playing() && !recording.is_recording());
        assert_eq!(recording.count_in_beat(), None);
        assert_eq!(recording.notes_on(0), vec![]);

        recording.record_the_track_showing(0);
        recording.play_a_beat_of(E4);
        recording.stop();
        recording.hand_over();
        assert_eq!(recording.notes_on(0), vec![(E4, 0, BEAT)], "R records again after a cancelled count-in");
    }

    #[test]
    fn play_never_counts_in() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();

        recording.play();
        recording.run(BLOCK_FRAMES);

        assert!(recording.is_playing());
        assert_eq!(recording.count_in_beat(), None);
        assert!(recording.playhead_tick() > 0, "the transport moves at once");
    }

    #[test]
    fn a_track_that_takes_no_notes_cannot_be_recorded_onto() {
        let recording = Recording::of_two_synths_with_the_second_muted();
        let not_there = recording.tracks[KIT].0 + 1;

        assert!(begin_recording(&recording.state, not_there, false).is_err());
        assert_eq!(recording.state.keys.recording(), None);
    }

    fn pitches_on(recording: &Recording, index: usize) -> Vec<u8> {
        let mut by_start = recording.notes_on(index);
        by_start.sort_by_key(|(_, start, _)| *start);
        by_start.into_iter().map(|(pitch, _, _)| pitch).collect()
    }

    #[test]
    fn a_phrase_hummed_between_record_and_stop_joins_the_track_showing_as_one_undo_step_that_undo_takes_away() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.records_voice();

        let sent = recording.hum_onto(0, &c_e_g_a_beat_each());

        assert!(matches!(sent.as_slice(), [HandedOver::Recorded(_)]), "the page is sent the project once");
        assert_eq!(pitches_on(&recording, 0), vec![C4, E4, G4]);
        let starts: Vec<u64> = recording.notes_on(0).iter().map(|(_, start, _)| *start).collect();
        for (start, sung_at) in starts.iter().zip([BEAT / 5, BEAT * 6 / 5, BEAT * 11 / 5]) {
            assert!(start.abs_diff(sung_at) <= A_SIXTEENTH, "{starts:?}");
        }
        assert!(!recording.is_taking(), "the mic is closed");
        assert!(recording.undo().is_some());
        assert_eq!(recording.notes_on(0), vec![], "one undo takes the whole hum away");
    }

    #[test]
    fn while_a_steady_a4_is_hummed_each_readout_names_a4_with_a_level_and_none_comes_after_stop() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.records_voice();
        recording.mic_will_hear(&sine(A4_HZ, 1.0));
        recording.record_the_track_showing(0);

        let while_humming = recording.readouts();
        recording.stop();
        let after_stop = recording.readouts();

        assert_eq!(while_humming.iter().map(|heard| heard.pitch).collect::<Vec<_>>(), vec![Some(A4)]);
        assert!((while_humming[0].level - SUNG / 2f32.sqrt()).abs() < 0.05, "{while_humming:?}");
        assert_eq!(after_stop, vec![]);
    }

    #[test]
    fn while_the_mic_hears_only_quiet_each_readout_has_a_level_and_no_note() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.records_voice();
        let quiet: Vec<f32> = sine(A4_HZ, 1.0).iter().map(|sample| sample * BELOW_THE_QUIET_LEVEL / SUNG).collect();
        recording.mic_will_hear(&quiet);
        recording.record_the_track_showing(0);

        let heard = recording.readouts();

        assert_eq!(heard.len(), 1, "{heard:?}");
        assert_eq!(heard[0].pitch, None);
        assert!(heard[0].level > 0.0);
    }

    fn hummed_c_sharp_in_c_major(key_snap: bool) -> (Vec<u8>, Vec<MicHeard>) {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.records_voice();
        recording.in_c_major_with_key_snap(key_snap);
        let hum = sine(C_SHARP4_HZ, 0.6);
        recording.mic_will_hear(&hum);
        recording.record_the_track_showing(0);
        recording.run(A_BEAT_OF_FRAMES);
        let readouts = recording.readouts();
        recording.run(hum.len() * SAMPLE_RATE as usize / MIC_RATE as usize);
        recording.stop();
        recording.hand_over();
        (pitches_on(&recording, 0), readouts)
    }

    #[test]
    fn with_key_snap_on_in_c_major_a_hummed_c_sharp_lands_on_c_or_d_and_the_readout_says_so() {
        let (landed, readouts) = hummed_c_sharp_in_c_major(true);

        assert!(matches!(landed.as_slice(), [C4 | D4]), "{landed:?}");
        assert_eq!(readouts.iter().map(|heard| heard.pitch).collect::<Vec<_>>(), vec![Some(landed[0])]);
    }

    #[test]
    fn with_key_snap_off_a_hummed_c_sharp_lands_on_c_sharp_and_the_readout_says_so() {
        let (landed, readouts) = hummed_c_sharp_in_c_major(false);

        assert_eq!(landed, vec![C_SHARP4]);
        assert_eq!(readouts.iter().map(|heard| heard.pitch).collect::<Vec<_>>(), vec![Some(C_SHARP4)]);
    }

    #[test]
    fn with_key_snap_on_in_c_major_a_c_sharp_played_on_the_keys_stays_c_sharp() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.in_c_major_with_key_snap(true);
        recording.record_the_track_showing(0);

        recording.play_a_beat_of(C_SHARP4);
        recording.stop();
        recording.hand_over();

        assert_eq!(pitches_on(&recording, 0), vec![C_SHARP4]);
    }

    #[test]
    fn a_keys_take_sends_no_readout() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.mic_will_hear(&sine(A4_HZ, 1.0));
        recording.record_the_track_showing(0);

        assert_eq!(recording.readouts(), vec![]);
    }

    #[test]
    fn keys_played_during_a_voice_take_sound_but_are_not_in_the_take() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.records_voice();
        recording.mic_will_hear(&c_e_g_a_beat_each());
        recording.record_the_track_showing(0);

        let loudest = recording.play_a_beat_of(C5);
        let live_while_humming = recording.live_notes_sent();
        recording.run(4 * A_BEAT_OF_FRAMES);
        recording.stop();
        recording.hand_over();

        assert!(loudest > HEARD, "the keys sound");
        assert_eq!(live_while_humming, vec![], "nor are they drawn as they are played");
        assert_eq!(pitches_on(&recording, 0), vec![C4, E4, G4]);
    }

    #[test]
    fn a_take_counts_in_only_when_asked() {
        assert_eq!(how_the_take_starts(true), TakeStart::CountingIn);
        assert_eq!(how_the_take_starts(false), TakeStart::AtOnce);
    }

    #[test]
    fn r_with_voice_and_the_count_in_off_records_the_hum_at_once() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.records_voice();
        recording.mic_will_hear(&sine(A4_HZ, 1.0));

        recording.record_the_track_showing(0);
        recording.run(BLOCK_FRAMES);

        assert!(recording.is_taking() && recording.is_recording());
        assert_eq!(recording.count_in_beat(), None);
    }

    #[test]
    fn r_with_voice_counts_in_a_bar_leaves_out_what_was_hummed_during_it_and_lands_the_hum_after_it_from_where_recording_began() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.records_voice();
        recording.seek_to_tick(BAR);
        let during_the_count_in = [sine(A4_HZ, 1.5), silence(0.5)].concat();
        recording.mic_will_hear(&[during_the_count_in, c_e_g_a_beat_each()].concat());

        recording.count_in_and_record_the_track_showing(0);
        recording.rest(1);
        assert!(recording.drain().is_empty());
        assert!(recording.is_taking() && recording.count_in_beat().is_some(), "the mic is open while counting in");
        recording.rest(3);
        assert!(recording.is_recording());
        recording.rest(1);
        assert!(recording.drain().is_empty(), "nothing joins before stop");
        recording.rest(3);
        recording.stop();
        recording.hand_over();

        assert_eq!(pitches_on(&recording, 0), vec![C4, E4, G4]);
        let starts: Vec<u64> = recording.notes_on(0).iter().map(|(_, start, _)| *start).collect();
        for (start, sung_at) in starts.iter().zip([0, BEAT, 2 * BEAT].map(|nth| BAR + LEAD_IN + nth)) {
            assert!(start.abs_diff(sung_at) <= A_SIXTEENTH, "{starts:?}");
        }
    }

    #[test]
    fn while_a_hum_counts_in_the_readout_follows_the_mic() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.records_voice();
        recording.mic_will_hear(&sine(A4_HZ, 2.0));

        recording.count_in_and_record_the_track_showing(0);
        recording.rest(1);
        let heard = recording.readouts();

        assert!(recording.count_in_beat().is_some());
        assert!(!heard.is_empty() && heard.iter().all(|heard| heard.pitch == Some(A4) && heard.level > 0.0), "{heard:?}");
    }

    #[test]
    fn a_mic_refused_during_the_count_in_ends_it_with_nothing_added_and_says_so() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.records_voice();
        recording.mic_will_hear(&silence(2.0));
        recording.count_in_and_record_the_track_showing(0);

        let when_heard = recording.hand_over();
        recording.rest(1);
        let after = recording.hand_over();
        recording.rest(4);

        assert!(when_heard.is_empty());
        assert!(matches!(after.as_slice(), [HandedOver::MicRefused]), "{}", after.len());
        assert_eq!(recording.count_in_beat(), None, "the count-in ended");
        assert!(!recording.is_recording() && !recording.is_taking());
        assert_eq!(recording.notes_on(0), vec![]);
        assert_eq!(recording.undo(), None, "no step to undo");
    }

    #[test]
    fn r_with_voice_while_playing_asking_for_a_count_in_records_the_hum_at_once_where_it_was_sung() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.records_voice();
        recording.show(0);
        recording.play();
        recording.rest(1);
        recording.mic_will_hear(&c_e_g_a_beat_each());

        recording.count_in_and_record_the_track_showing(0);
        recording.run(A_BEAT_OF_FRAMES);
        assert_eq!(recording.count_in_beat(), None);
        assert!(recording.drain().is_empty());
        recording.rest(3);
        recording.stop();
        recording.hand_over();

        assert_eq!(pitches_on(&recording, 0), vec![C4, E4, G4]);
        let starts: Vec<u64> = recording.notes_on(0).iter().map(|(_, start, _)| *start).collect();
        for (start, sung_at) in starts.iter().zip([0, BEAT, 2 * BEAT].map(|nth| BEAT + LEAD_IN + nth)) {
            assert!(start.abs_diff(sung_at) <= A_SIXTEENTH, "{starts:?}");
        }
    }

    #[test]
    fn space_during_a_hums_count_in_closes_the_mic_and_adds_nothing() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.records_voice();
        recording.mic_will_hear(&sine(A4_HZ, 2.0));
        recording.count_in_and_record_the_track_showing(0);
        recording.rest(1);
        recording.drain();

        recording.stop();
        let handed_over = recording.hand_over();

        assert!(handed_over.is_empty(), "{}", handed_over.len());
        assert!(!recording.is_taking(), "the mic is closed");
        assert_eq!(recording.notes_on(0), vec![]);
        assert_eq!(recording.undo(), None, "no step to undo");
    }

    #[test]
    fn with_no_keyboard_connected_r_with_voice_records_the_hum() {
        let mut recording = Recording::with_keyboards(&[]);
        recording.records_voice();

        recording.hum_onto(0, &c_e_g_a_beat_each());

        assert_eq!(pitches_on(&recording, 0), vec![C4, E4, G4]);
    }

    fn on_eighths(hits: &[Vec<f32>]) -> Vec<f32> {
        let gap = silence(AN_EIGHTH_OF_SECONDS - A_HIT);
        let each: Vec<Vec<f32>> = hits.iter().flat_map(|hit| [hit.clone(), gap.clone()]).collect();
        [vec![silence(BEFORE_THE_FIRST_HIT)], each, vec![silence(0.5)]].concat().concat()
    }

    fn taught_alone(hit: &[f32]) -> saw_core::HitSound {
        let alone = [silence(0.1), hit.to_vec(), silence(0.3)].concat();
        let heard = saw_engine::hits(&alone, MIC_RATE);
        assert_eq!(heard.len(), 1, "{heard:?}");
        heard[0].sound
    }

    fn saw_folder_taught(name: &str, taught: &[(Pad, Vec<f32>)]) -> TemporaryFolder {
        let folder = TemporaryFolder(std::env::temp_dir().join(format!("saw-beatbox-{}-{name}", std::process::id())));
        let _ = std::fs::remove_dir_all(&folder.0);
        let sounds = taught.iter().fold(saw_core::TaughtSounds::default(), |sounds, (pad, hit)| sounds.taught(*pad, vec![taught_alone(hit)]).expect("taught").0);
        saw_engine::keep_taught_sounds(&folder.0, &sounds, &[]).expect("kept");
        folder
    }

    fn a_beatbox() -> Vec<f32> {
        on_eighths(&[thump(0.2), tick(0.4), burst(0.5), tick(0.4), thump(0.9)])
    }

    fn beatbox_onto_the_kit(snap: bool, name: &str) -> (Recording, Vec<HandedOver>) {
        let (recording, _, sent) = beatbox_taught_onto_the_kit(snap, name, &[(Pad::Kick, thump(0.5)), (Pad::Clap, burst(0.5)), (Pad::ClosedHat, tick(0.5))]);
        (recording, sent)
    }

    fn beatbox_taught_onto_the_kit(snap: bool, name: &str, taught: &[(Pad, Vec<f32>)]) -> (Recording, TemporaryFolder, Vec<HandedOver>) {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.records_voice();
        recording.state.session.lock().unwrap().set_record_snap(snap);
        crate::keep_grid_step(&recording.state, BEAT / 2);
        let folder = saw_folder_taught(name, taught);
        let sent = recording.beatbox_onto_the_kit_from(0, &folder);
        (recording, folder, sent)
    }

    impl Recording {
        fn beatbox_onto_the_kit_from(&mut self, tick: u64, folder: &TemporaryFolder) -> Vec<HandedOver> {
            let take = a_beatbox();
            self.mic_will_hear(&take);
            self.state.voice.lock().unwrap().taught_sounds_kept_in(folder.0.clone());
            self.seek_to_tick(tick);
            self.record_the_track_showing(KIT);
            assert!(self.is_taking(), "the mic is open");
            self.run(A_BEAT_OF_FRAMES);
            assert!(self.hand_over().is_empty(), "nothing joins before stop");
            self.run(take.len() * SAMPLE_RATE as usize / MIC_RATE as usize);
            self.stop();
            self.hand_over()
        }
    }

    fn pitches_in_order(recording: &Recording, index: usize) -> Vec<u8> {
        let mut notes = recording.notes_on(index);
        notes.sort_by_key(|(_, start, _)| *start);
        notes.into_iter().map(|(pitch, _, _)| pitch).collect()
    }

    fn kick_and_hat_taught() -> Vec<(Pad, Vec<f32>)> {
        vec![(Pad::Kick, thump(0.5)), (Pad::ClosedHat, tick(0.5))]
    }

    fn the_unclear_hit(take: &crate::fixing_the_take::TakeView) -> usize {
        let unclear: Vec<usize> = (0..take.hits.len()).filter(|&hit| take.hits[hit].unclear).collect();
        assert_eq!(unclear.len(), 1, "{take:?}");
        unclear[0]
    }

    #[test]
    fn a_take_with_an_unclear_hit_taught_on_the_screen_lands_again_with_the_taught_pad_as_one_undo_step_that_undo_restores() {
        use crate::fixing_the_take::{take_hit_taught, take_relanded, take_shown};
        let (recording, folder, sent) = beatbox_taught_onto_the_kit(false, "fixed", &kick_and_hat_taught());
        let [HandedOver::Recorded(view)] = sent.as_slice() else { panic!("the page is sent the project once") };
        assert_eq!(view.beatbox, Some(HitsCounted { hits: 5, unclear: 1 }));
        let as_landed = pitches_in_order(&recording, KIT);
        let take = take_shown(&recording.state).unwrap().expect("the take is kept for the screen");
        assert_eq!(take.track, "Kit");
        assert_eq!(take.hits.len(), 5);
        let burst = the_unclear_hit(&take);
        assert_eq!(burst, 2, "{take:?}");

        let taught = take_hit_taught(&recording.state, burst, "snare").unwrap().expect("the take is still kept");
        assert_eq!((taught.hits[burst].pad, taught.hits[burst].unclear), ("snare", false));
        let sound = taught.hits[burst].sound.expect("the hit is heard as the sound it taught");
        assert_eq!(saw_engine::clips_of(&folder.0, saw_core::TaughtSoundId(sound)).len(), 1, "the hit's clip is kept with the sound");
        assert_eq!(pitches_in_order(&recording, KIT), as_landed, "teaching alone changes no drums");
        let relanded = take_relanded(&recording.state).unwrap();

        assert!(relanded.is_some(), "the page is sent the project");
        assert_eq!(pitches_in_order(&recording, KIT), [Pad::Kick, Pad::ClosedHat, Pad::Snare, Pad::ClosedHat, Pad::Kick].map(Pad::pitch));
        assert_eq!(recording.state.voice.lock().unwrap().beatbox_landed().map(|landed| landed.hits.unclear), Some(0), "Claude's word on the take is brought up to date");
        assert!(recording.undo().is_some());
        assert_eq!(pitches_in_order(&recording, KIT), as_landed, "one undo restores the take as it landed");
        assert!(recording.undo().is_some());
        assert_eq!(recording.notes_on(KIT), vec![], "and the next takes the take away");
    }

    #[test]
    fn fixing_a_take_changes_neither_an_older_take_nor_another_track() {
        use crate::fixing_the_take::{take_hit_taught, take_relanded, take_shown};
        let (mut recording, folder, _) = beatbox_taught_onto_the_kit(false, "older", &kick_and_hat_taught());
        recording.state.session.lock().unwrap().record_pass(recording.tracks[0], &[Note::new(C4, 0, BEAT, FIRM), Note::new(E4, BEAT, BEAT, FIRM)], None).unwrap();
        let older = pitches_in_order(&recording, KIT);
        let keys = recording.notes_on(0);
        recording.beatbox_onto_the_kit_from(2 * BAR, &folder);
        let take = take_shown(&recording.state).unwrap().expect("the later take is kept");

        take_hit_taught(&recording.state, the_unclear_hit(&take), "snare").unwrap();
        take_relanded(&recording.state).unwrap();

        let mut notes = recording.notes_on(KIT);
        notes.sort_by_key(|(_, start, _)| *start);
        let (before, after): (Vec<_>, Vec<_>) = notes.into_iter().partition(|(_, start, _)| *start < 2 * BAR);
        assert_eq!(before.into_iter().map(|(pitch, _, _)| pitch).collect::<Vec<_>>(), older, "the older take is as it landed, its burst still unclear");
        assert_eq!(after.into_iter().map(|(pitch, _, _)| pitch).collect::<Vec<_>>(), [Pad::Kick, Pad::ClosedHat, Pad::Snare, Pad::ClosedHat, Pad::Kick].map(Pad::pitch));
        assert_eq!(recording.notes_on(0), keys);
        assert_eq!(keys.len(), 2);
    }

    #[test]
    fn a_hit_taught_on_the_drum_it_landed_on_changes_no_note_but_claude_hears_it_is_clear_now() {
        use crate::fixing_the_take::{take_hit_taught, take_relanded, take_shown};
        let (recording, _folder, _) = beatbox_taught_onto_the_kit(false, "clear-now", &kick_and_hat_taught());
        let take = take_shown(&recording.state).unwrap().expect("kept");
        let burst = the_unclear_hit(&take);
        let as_landed = pitches_in_order(&recording, KIT);

        take_hit_taught(&recording.state, burst, take.hits[burst].pad).unwrap();

        assert!(take_relanded(&recording.state).unwrap().is_none(), "no note changes");
        assert_eq!(pitches_in_order(&recording, KIT), as_landed);
        assert_eq!(recording.state.voice.lock().unwrap().beatbox_landed().map(|landed| landed.hits.unclear), Some(0));
    }

    #[test]
    fn the_takes_hits_are_dropped_when_what_was_taught_is_applied_and_by_the_next_take() {
        use crate::fixing_the_take::{take_relanded, take_shown};
        let (mut recording, folder, _) = beatbox_taught_onto_the_kit(false, "dropped", &kick_and_hat_taught());
        assert!(take_shown(&recording.state).unwrap().is_some());

        assert!(take_relanded(&recording.state).unwrap().is_none(), "nothing taught, so nothing in the take changes");
        assert_eq!(take_shown(&recording.state).unwrap(), None);
        recording.beatbox_onto_the_kit_from(2 * BAR, &folder);
        assert!(take_shown(&recording.state).unwrap().is_some());
        assert_eq!(recording.state.voice.lock().unwrap().start(crate::humming::Listens::Hum), Ok(()));
        assert_eq!(take_shown(&recording.state).unwrap(), None, "a new take drops the last one's hits");
    }

    #[test]
    fn with_voice_a_beatbox_taught_onto_the_cowbell_and_the_crash_lands_as_notes_on_those_pads() {
        let (recording, _folder, sent) =
            beatbox_taught_onto_the_kit(false, "lands-on-the-new-pads", &[(Pad::Kick, thump(0.5)), (Pad::Cowbell, burst(0.5)), (Pad::Crash, tick(0.5))]);

        let [HandedOver::Recorded(view)] = sent.as_slice() else { panic!("the page is sent the project once") };
        assert_eq!(view.beatbox, Some(HitsCounted { hits: 5, unclear: 0 }));
        assert_eq!(pitches_in_order(&recording, KIT), [Pad::Kick, Pad::Crash, Pad::Cowbell, Pad::Crash, Pad::Kick].map(Pad::pitch));
    }

    fn eighths_in(beats_counted: &[u64]) -> Vec<u64> {
        beats_counted.iter().map(|eighth| eighth * BEAT / 2).collect()
    }

    #[test]
    fn with_voice_a_beatbox_on_a_drum_track_lands_as_drum_notes_on_the_taught_pads_loud_hits_louder_as_one_undo_step() {
        let (recording, sent) = beatbox_onto_the_kit(false, "lands");

        let [HandedOver::Recorded(view)] = sent.as_slice() else { panic!("the page is sent the project once") };
        assert_eq!(view.beatbox, Some(HitsCounted { hits: 5, unclear: 0 }));
        let mut notes = recording.notes_on(KIT);
        notes.sort_by_key(|(_, start, _)| *start);
        assert_eq!(notes.iter().map(|(pitch, _, _)| *pitch).collect::<Vec<_>>(), [Pad::Kick, Pad::ClosedHat, Pad::Clap, Pad::ClosedHat, Pad::Kick].map(Pad::pitch));
        for ((_, start, length), played_at) in notes.iter().zip(eighths_in(&[0, 1, 2, 3, 4])) {
            assert!(start.abs_diff(played_at + BEAT / 5) <= A_SIXTEENTH / 2, "{notes:?}");
            assert!(*length <= A_SIXTEENTH, "{notes:?}");
        }
        let kicks: Vec<u8> = recording.velocities_on(KIT, Pad::Kick.pitch());
        assert_eq!(kicks, [60, 110], "the quiet kick and the loud one span the take's velocities");
        assert!(!recording.is_taking(), "the mic is closed");
        assert!(recording.undo().is_some());
        assert_eq!(recording.notes_on(KIT), vec![], "one undo takes the whole beatbox away");
    }

    #[test]
    fn with_snap_on_a_beatbox_lands_its_hits_on_the_grid_step() {
        let (recording, _) = beatbox_onto_the_kit(true, "snapped");

        let mut starts: Vec<u64> = recording.notes_on(KIT).iter().map(|(_, start, _)| *start).collect();
        starts.sort();
        assert_eq!(starts, eighths_in(&[0, 1, 2, 3, 4]));
    }

    #[test]
    fn while_beatboxing_each_readout_has_a_level_and_no_note() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.records_voice();
        recording.mic_will_hear(&sine(A4_HZ, 1.0));
        recording.record_the_track_showing(KIT);

        let heard = recording.readouts();

        assert_eq!(heard.len(), 1, "{heard:?}");
        assert_eq!(heard[0].pitch, None);
        assert!(heard[0].level > 0.0);
    }

    #[test]
    fn keys_played_during_a_beatbox_take_sound_but_are_not_recorded() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.records_voice();
        let quiet: Vec<f32> = sine(A4_HZ, 2.0).iter().map(|sample| sample * BELOW_THE_QUIET_LEVEL / SUNG).collect();
        recording.mic_will_hear(&quiet);
        recording.record_the_track_showing(KIT);

        let loudest = recording.play_a_beat_of(Pad::Kick.pitch());
        assert!(loudest > HEARD, "the kick sounds");
        assert!(recording.is_taking(), "the take still runs");
        recording.stop();
        recording.hand_over();

        assert_eq!(recording.notes_on(KIT), vec![]);
        assert_eq!(recording.state.voice.lock().unwrap().beatbox_landed(), None, "a take that heard no hits leaves no word for Claude");
    }

    #[test]
    fn after_a_beatbox_take_claudes_context_names_it_and_its_hits() {
        let (recording, _) = beatbox_onto_the_kit(false, "context");
        let nothing_selected = serde_json::from_str::<crate::tools::SelectedDto>(r#"{"notes":[]}"#).unwrap();

        let context = crate::tools::context_asked(&recording.state, nothing_selected, None).unwrap();

        assert!(context.contains("The user's last beatbox take put 5 hits on \"Kit\" as drum notes.\n"), "{context}");
    }

    #[test]
    fn a_refused_mic_ends_the_take_with_nothing_added_and_says_so() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.records_voice();
        recording.mic_will_hear(&silence(1.0));
        recording.record_the_track_showing(0);
        recording.play_a_beat_of(C4);

        let when_heard = recording.hand_over();
        let after = recording.hand_over();

        assert!(when_heard.is_empty());
        assert!(matches!(after.as_slice(), [HandedOver::MicRefused]));
        assert!(!recording.is_recording(), "the take ended");
        assert!(!recording.is_taking());
        assert_eq!(recording.notes_on(0), vec![]);
        assert_eq!(recording.undo(), None, "no step to undo");
    }

    #[test]
    fn with_no_microphone_r_with_voice_answers_so_and_records_nothing() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.records_voice();
        recording.show(0);

        assert_eq!(begin_recording(&recording.state, recording.tracks[0].0, false), Ok(RecordAnswer::NoMicrophone));
        recording.run(BLOCK_FRAMES);

        assert_eq!(recording.state.keys.recording(), None);
        assert!(!recording.is_recording());
    }

    #[test]
    fn with_the_cycle_off_recording_stops_by_itself_at_the_projects_end_ending_a_held_note_there_and_keeps_the_take_as_one_undo_step() {
        let mut recording = Recording::a_bar_long_with_the_cycle_off();
        recording.record_the_track_showing(0);

        recording.play_a_beat_of(C4);
        recording.play_a_beat_of(E4);
        recording.keyboard.send(KEYS, &[NOTE_ON, G4, FIRM]);
        recording.rest(2);
        let at_the_end = recording.hand_over();

        assert_eq!(at_the_end.len(), 1, "the take joins at the end with no stop");
        assert!(!recording.is_recording());
        assert!(!recording.state.engine.lock().unwrap().is_playing(), "the transport stopped itself");
        assert_eq!(recording.state.keys.recording(), None, "the take is over");
        assert_eq!(recording.notes_on(0), vec![(C4, 0, BEAT), (E4, BEAT, BEAT), (G4, 2 * BEAT, 2 * BEAT)], "the G4 still held ends at the end");
        assert_eq!(recording.state.session.lock().unwrap().project().length_bars(), 1, "the project is not lengthened");
        recording.undo();
        assert_eq!(recording.notes_on(0), vec![], "one undo takes the whole take away");
    }

    #[test]
    fn with_the_cycle_off_a_hum_past_the_cycles_bars_lands_where_it_was_sung_in_one_undo_step() {
        let mut recording = Recording::a_bar_long_with_the_cycle_off_over(2 * BEAT);
        recording.records_voice();
        let sung = [silence(0.1), sine(C4_HZ, 0.4), silence(0.1), sine(E4_HZ, 0.4), silence(0.1), sine(G4_HZ, 0.6), silence(0.3)].concat();
        recording.mic_will_hear(&sung);
        recording.record_the_track_showing(0);

        let mut at_the_end = Vec::new();
        for _ in 0..5 {
            recording.run(A_BEAT_OF_FRAMES - BLOCK_FRAMES);
            at_the_end.extend(recording.hand_over());
        }

        assert!(matches!(at_the_end.as_slice(), [HandedOver::Recorded(_)]), "the take joins once, at the end");
        assert!(!recording.is_taking(), "the mic is closed");
        assert_eq!(pitches_on(&recording, 0), vec![C4, E4, G4]);
        let starts: Vec<u64> = recording.notes_on(0).iter().map(|(_, start, _)| *start).collect();
        for (start, sung_at) in starts.iter().zip([BEAT / 5, BEAT * 6 / 5, BEAT * 11 / 5]) {
            assert!(start.abs_diff(sung_at) <= A_SIXTEENTH, "{starts:?}");
        }
        assert!(recording.undo().is_some());
        assert_eq!(recording.notes_on(0), vec![], "one undo takes the whole hum away");
    }

    #[test]
    fn three_passes_of_the_cycle_make_three_undo_steps_each_holding_only_its_own_notes() {
        let mut recording = Recording::cycling_a_bar();
        recording.record_the_track_showing(0);

        let first = recording.a_pass_beginning_with(C4);
        let second = recording.a_pass_beginning_with(E4);
        let third = recording.a_pass_beginning_with(G4);
        recording.stop();
        let at_stop = recording.hand_over();

        assert_eq!([first.len(), second.len(), third.len(), at_stop.len()], [0, 1, 1, 1], "each pass joins once the cycle goes round");
        assert_eq!(recording.notes_on(0), vec![(C4, 0, BEAT), (E4, 0, BEAT), (G4, 0, BEAT)]);
        assert_eq!(recording.undone_one_at_a_time(0), vec![vec![C4, E4], vec![C4], vec![]], "newest pass first");
    }

    #[test]
    fn notes_from_pass_one_are_in_the_sequence_the_engine_plays_during_pass_two() {
        let mut recording = Recording::cycling_a_bar();
        recording.record_the_track_showing(0);
        recording.rest(2);
        recording.play_a_beat_of(C4);
        recording.rest(1);

        assert_eq!(recording.hand_over().len(), 1, "pass one joins as pass two begins");
        recording.run(A_BEAT_OF_FRAMES - BLOCK_FRAMES);
        let before_the_note = recording.rest(1);
        let at_the_note = recording.rest(1);

        assert!(before_the_note < HEARD, "the keys are long released: {before_the_note}");
        assert!(at_the_note > HEARD, "pass one's C4 plays in pass two with no key down");
    }

    #[test]
    fn a_stop_part_way_through_pass_three_keeps_its_notes_as_a_third_step() {
        let mut recording = Recording::cycling_a_bar();
        recording.record_the_track_showing(0);
        recording.a_pass_beginning_with(C4);
        recording.a_pass_beginning_with(E4);

        recording.play_a_beat_of(G4);
        recording.stop();
        recording.hand_over();

        assert_eq!(recording.notes_on(0), vec![(C4, 0, BEAT), (E4, 0, BEAT), (G4, 0, BEAT)]);
        assert_eq!(recording.undone_one_at_a_time(0), vec![vec![C4, E4], vec![C4], vec![]]);
    }

    #[test]
    fn a_key_held_while_the_pass_before_joins_sounds_on_and_is_kept_whole_in_its_own_pass() {
        let mut recording = Recording::cycling_a_bar();
        recording.record_the_track_showing(0);
        recording.rest(2);
        recording.play_a_beat_of(C4);
        recording.rest(1);

        recording.keyboard.send(KEYS, &[NOTE_ON, E4, FIRM]);
        assert_eq!(recording.hand_over().len(), 1, "pass one joins while E4 is held");
        let after_the_reload = recording.run(A_BEAT_OF_FRAMES - BLOCK_FRAMES);
        recording.keyboard.send(KEYS, &[NOTE_OFF, E4, 0]);
        recording.rest(1);
        recording.stop();
        recording.hand_over();

        assert!(after_the_reload > HEARD, "the held key still sounds");
        assert_eq!(recording.notes_on(0), vec![(C4, 2 * BEAT, BEAT), (E4, 0, BEAT)]);
        assert_eq!(recording.undone_one_at_a_time(0), vec![vec![C4], vec![]]);
    }

    #[test]
    fn a_hum_over_three_passes_makes_three_undo_steps_newest_first() {
        let mut recording = Recording::cycling_a_bar();
        recording.records_voice();
        let a_pass_singing = |hz| [silence(0.1), sine(hz, 0.4), silence(1.5)].concat();
        recording.mic_will_hear(&[a_pass_singing(C4_HZ), a_pass_singing(E4_HZ), a_pass_singing(G4_HZ)].concat());
        recording.record_the_track_showing(0);

        let handed_over: Vec<usize> = (0..3)
            .map(|_| {
                let handed_over = recording.hand_over().len();
                recording.run(4 * A_BEAT_OF_FRAMES - BLOCK_FRAMES);
                handed_over
            })
            .collect();
        recording.stop();
        let at_stop = recording.hand_over().len();

        assert_eq!((handed_over, at_stop), (vec![0, 1, 1], 1), "each hummed pass joins once the next has begun");
        assert_eq!(recording.notes_on(0).into_iter().map(|(pitch, _, _)| pitch).collect::<Vec<_>>(), vec![C4, E4, G4]);
        assert_eq!(recording.undone_one_at_a_time(0), vec![vec![C4, E4], vec![C4], vec![]]);
    }

    #[test]
    fn r_while_playing_records_at_once_and_the_first_pass_holds_only_notes_played_after_r() {
        let mut recording = Recording::cycling_a_bar();
        recording.show(0);
        recording.seek_to_tick(BEAT);
        recording.play();
        recording.play_a_beat_of(C4);
        recording.keyboard.send(KEYS, &[NOTE_ON, E4, FIRM]);
        recording.run(BLOCK_FRAMES);

        recording.record_the_track_showing(0);
        let recording_began = 2 * BEAT + BLOCK_TICKS;
        recording.keyboard.send(KEYS, &[NOTE_OFF, E4, 0]);
        recording.play_a_beat_of(G4);
        let to_the_bar_end = A_BEAT_OF_FRAMES - BLOCK_FRAMES;
        recording.run(to_the_bar_end);
        recording.play_a_beat_of(A4);
        let first = recording.drain();
        recording.stop();
        let at_stop = recording.hand_over();
        recording.run(PAST_A_RELEASE);

        assert_eq!([first.len(), at_stop.len()], [1, 1], "the first pass joins as the cycle goes round, the second at stop");
        assert_eq!(recording.notes_on(0), vec![(G4, recording_began, BEAT), (A4, 0, BEAT)]);
        assert_eq!(recording.undone_one_at_a_time(0), vec![vec![G4], vec![]], "the second pass, then the first");
        assert_eq!(recording.playhead_tick(), BEAT, "stop goes back to where playback began");
    }

    #[test]
    fn r_with_voice_while_playing_records_the_hum_where_it_was_sung() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.records_voice();
        recording.show(0);
        recording.play();
        recording.rest(1);
        let recording_began = BEAT;

        let sent = recording.hum_onto(0, &c_e_g_a_beat_each());

        assert!(matches!(sent.as_slice(), [HandedOver::Recorded(_)]));
        assert_eq!(pitches_on(&recording, 0), vec![C4, E4, G4]);
        let starts: Vec<u64> = recording.notes_on(0).iter().map(|(_, start, _)| *start).collect();
        for (start, sung_at) in starts.iter().zip([0, BEAT, 2 * BEAT].map(|nth| recording_began + LEAD_IN + nth)) {
            assert!(start.abs_diff(sung_at) <= A_SIXTEENTH, "{starts:?}");
        }
    }

    fn a_project_of_one_synth() -> (Session, TrackId) {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let track = project.add_track_of_kind("New", SYNTH);
        (Session::new(project), track)
    }

    fn notes_on_track(recording: &Recording, track: TrackId) -> Vec<(u8, u64, u64)> {
        let session = recording.state.session.lock().unwrap();
        session.project().timeline_notes().into_iter().filter(|note| note.track == track).map(|note| (note.pitch, note.start_tick, note.duration_ticks)).collect()
    }

    fn a_take_begun_straight_after_new(began: impl FnOnce(&mut Recording)) -> Vec<(u8, u64, u64)> {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        began(&mut recording);
        let (session, track) = a_project_of_one_synth();
        crate::replace_session(&recording.state, session, None, saw_engine::AudioPool::new(SAMPLE_RATE)).unwrap();

        begin_recording(&recording.state, track.0, false).unwrap();
        recording.play_a_beat_of(E4);
        recording.stop();
        recording.hand_over();
        recording.hand_over();

        notes_on_track(&recording, track)
    }

    #[test]
    fn a_take_begun_straight_after_new_while_recording_is_kept() {
        let kept = a_take_begun_straight_after_new(|recording| {
            recording.record_the_track_showing(0);
            recording.play_a_beat_of(C4);
        });

        assert_eq!(kept, vec![(E4, 0, BEAT)]);
    }

    #[test]
    fn a_take_begun_straight_after_new_while_counting_in_is_kept() {
        let kept = a_take_begun_straight_after_new(|recording| {
            recording.count_in_and_record_the_track_showing(0);
            recording.rest(1);
        });

        assert_eq!(kept, vec![(E4, 0, BEAT)]);
    }

    #[test]
    fn r_straight_after_stop_records_and_the_stopped_take_is_kept_on_its_own_track() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.record_the_track_showing(0);
        recording.play_a_beat_of(C4);
        recording.stop();

        recording.record_the_track_showing(1);
        recording.play_a_beat_of(E4);
        recording.stop();
        recording.hand_over();

        assert_eq!(recording.notes_on(0), vec![(C4, 0, BEAT)]);
        assert_eq!(pitches_on(&recording, 1), vec![E4]);
        assert_eq!(recording.state.keys.recording(), None, "both takes are over");
    }

    #[test]
    fn r_straight_after_stopping_a_hum_records_and_the_hum_is_kept() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.records_voice();
        let sung = c_e_g_a_beat_each();
        recording.mic_will_hear(&sung);
        recording.record_the_track_showing(0);
        recording.run(A_BEAT_OF_FRAMES);
        recording.hand_over();
        recording.run(sung.len() * SAMPLE_RATE as usize / MIC_RATE as usize);
        recording.stop();
        recording.state.session.lock().unwrap().set_record_input(RecordInput::Keys);

        recording.record_the_track_showing(KIT);
        recording.play_a_beat_of(Pad::Kick.pitch());
        recording.stop();
        recording.hand_over();

        assert_eq!(pitches_on(&recording, 0), vec![C4, E4, G4]);
        assert_eq!(pitches_on(&recording, KIT), vec![Pad::Kick.pitch()]);
        assert!(!recording.is_taking(), "the mic is closed");
    }

    #[test]
    fn a_pass_of_a_take_stopped_just_before_r_joins_its_own_track() {
        let mut recording = Recording::cycling_a_bar();
        recording.record_the_track_showing(0);
        recording.play_a_beat_of(C4);
        recording.rest(3);
        recording.run(A_BEAT_OF_FRAMES / 2);
        recording.stop();

        recording.record_the_track_showing(1);
        recording.play_a_beat_of(E4);
        recording.stop();
        recording.hand_over();

        assert_eq!(recording.notes_on(0), vec![(C4, 0, BEAT)]);
        assert_eq!(pitches_on(&recording, 1), vec![E4]);
    }

    #[test]
    fn r_straight_after_a_take_ran_to_the_projects_end_records() {
        let mut recording = Recording::a_bar_long_with_the_cycle_off();
        recording.record_the_track_showing(0);
        recording.play_a_beat_of(C4);
        recording.rest(4);
        assert!(!recording.is_playing(), "the take ran to the end");

        recording.record_the_track_showing(1);
        recording.play_a_beat_of(E4);
        recording.stop();
        recording.hand_over();

        assert_eq!(pitches_on(&recording, 0), vec![C4]);
        assert_eq!(pitches_on(&recording, 1), vec![E4]);
    }
}
