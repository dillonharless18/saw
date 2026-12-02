use std::convert::Infallible;
use std::thread;

use saw_core::{Note, PassJoined, Session, TrackId};
use saw_engine::{Recorded, RecordedNote, RecordedNotes};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::keyboard::keys_go_to;
use crate::reporter::REPORT_INTERVAL;
use crate::{AppState, ProjectView, lock, play_session};

const RECORDED_EVENT: &str = "recorded";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RecordedView {
    project: ProjectView,
    left_out: String,
}

#[tauri::command]
pub(crate) fn record(state: tauri::State<'_, AppState>, track_id: u32) -> Result<(), String> {
    begin_recording(&state, track_id)
}

fn begin_recording(state: &AppState, track_id: u32) -> Result<(), String> {
    let track = recordable(&*lock(&state.session, "session")?, track_id)?;
    if state.keys.record_onto(track) {
        lock(&state.engine, "engine")?.record(track);
    }
    Ok(())
}

fn recordable(session: &Session, track_id: u32) -> Result<TrackId, String> {
    keys_go_to(session, Some(track_id)).ok_or_else(|| format!("track {track_id} cannot be recorded onto: it is not an instrument track of this project"))
}

pub(crate) fn spawn_recorder(app: AppHandle, recorded: RecordedNotes) {
    thread::spawn(move || {
        let Err(error) = hand_over_each_take(&app, recorded);
        eprintln!("takes are no longer recorded: {error}");
    });
}

fn hand_over_each_take(app: &AppHandle, mut recorded: RecordedNotes) -> Result<Infallible, String> {
    let mut gathering = Vec::new();
    loop {
        thread::sleep(REPORT_INTERVAL);
        for recorded_view in takes_handed_over(&app.state::<AppState>(), &mut gathering, &mut recorded)? {
            let _ = app.emit(RECORDED_EVENT, &recorded_view);
        }
    }
}

fn takes_handed_over(state: &AppState, gathering: &mut Vec<RecordedNote>, recorded: &mut RecordedNotes) -> Result<Vec<RecordedView>, String> {
    let (still_gathering, ended) = takes_ended(std::mem::take(gathering), recorded.by_ref());
    *gathering = still_gathering;
    let joined: Vec<Option<RecordedView>> = ended.iter().map(|take| take_joined(state, take)).collect::<Result<_, _>>()?;
    Ok(joined.into_iter().flatten().collect())
}

fn takes_ended(gathering: Vec<RecordedNote>, drained: impl Iterator<Item = Recorded>) -> (Vec<RecordedNote>, Vec<Vec<RecordedNote>>) {
    drained.fold((gathering, Vec::new()), |(mut gathering, mut ended), recorded| {
        match recorded {
            Recorded::Note(note) => gathering.push(note),
            Recorded::EndOfPass => {}
            Recorded::EndOfTake => ended.push(std::mem::take(&mut gathering)),
        }
        (gathering, ended)
    })
}

fn take_joined(state: &AppState, take: &[RecordedNote]) -> Result<Option<RecordedView>, String> {
    let Some(track) = state.keys.take_ended() else { return Ok(None) };
    let played = played_on(track, take);
    if played.is_empty() {
        return Ok(None);
    }
    joined(state, track, &played)
}

fn joined(state: &AppState, track: TrackId, played: &[Note]) -> Result<Option<RecordedView>, String> {
    let mut session = lock(&state.session, "session")?;
    let joined = session.record_pass(track, played);
    play_session(state, &session)?;
    match joined {
        Ok(PassJoined { left_out, .. }) => Ok(Some(RecordedView { project: ProjectView::of(&session), left_out: left_out.in_words() })),
        Err(refused) => {
            eprintln!("a take of {} notes was not kept: {refused}", played.len());
            Ok(None)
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
    use std::sync::{Arc, Mutex};

    use saw_core::{Project, Sound, TimeSignature, TrackKind, TrackSetting};
    use saw_engine::{AudioProcessor, FakeKeyboard, Sequence, create_engine, play_keys};

    use super::*;
    use crate::where_saved::WhereSaved;

    const SAMPLE_RATE: u32 = 48_000;
    const STEREO: usize = 2;
    const BLOCK_FRAMES: usize = 480;
    const FRAMES_A_TICK: u64 = 25;
    const BEAT: u64 = 960;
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

    struct Recording {
        state: AppState,
        processor: AudioProcessor,
        recorded: RecordedNotes,
        gathering: Vec<RecordedNote>,
        keyboard: FakeKeyboard,
        tracks: [TrackId; 2],
    }

    impl Recording {
        fn of_two_synths_with_the_second_muted() -> Recording {
            let mut project = Project::new(120.0, TimeSignature::new(4, 4));
            let tracks = [project.add_track_of_kind("One", SYNTH), project.add_track_of_kind("Two", SYNTH)];
            let mut session = Session::new(project);
            session.set_track_setting(tracks[1], TrackSetting::Muted(true)).unwrap();
            let (mut handle, processor) = create_engine(SAMPLE_RATE);
            handle.load(Sequence::from_project(&session.audible(), SAMPLE_RATE));
            let recorded = handle.take_recorded().unwrap();
            let keyboard = FakeKeyboard::named(&[KEYS]);
            let (keys, keyboards) = play_keys(keyboard.clone(), handle.take_live_keys().unwrap());
            let state = AppState {
                engine: Arc::new(Mutex::new(handle)),
                keys,
                keyboards: Mutex::new(keyboards),
                session: Arc::new(Mutex::new(session)),
                where_saved: Mutex::new(WhereSaved::NotYet),
                launch_notice: Mutex::new(None),
                sample_rate: SAMPLE_RATE,
            };
            Recording { state, processor, recorded, gathering: Vec::new(), keyboard, tracks }
        }

        fn show(&self, index: usize) {
            self.state.keys.show(Some(self.tracks[index]));
        }

        fn record_the_track_showing(&self, index: usize) {
            self.show(index);
            begin_recording(&self.state, self.tracks[index].0).unwrap();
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
            let mut block = vec![0.0; BLOCK_FRAMES * STEREO];
            let mut loudest: f32 = 0.0;
            for _ in 0..frames / BLOCK_FRAMES {
                self.processor.process(&mut block, STEREO);
                loudest = block.iter().fold(loudest, |loudest, sample| loudest.max(sample.abs()));
            }
            loudest
        }

        fn hand_over(&mut self) -> Vec<RecordedView> {
            self.run(BLOCK_FRAMES);
            takes_handed_over(&self.state, &mut self.gathering, &mut self.recorded).unwrap()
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

    #[test]
    fn a_take_is_the_notes_before_its_end_with_every_pass_in_it_and_the_next_take_starts_empty() {
        let drained = [
            Recorded::Note(recorded(C4, 0)),
            Recorded::EndOfPass,
            Recorded::Note(recorded(E4, BEAT)),
            Recorded::EndOfTake,
            Recorded::Note(recorded(G4, 0)),
        ];

        let (gathering, ended) = takes_ended(Vec::new(), drained.into_iter());

        assert_eq!(ended, vec![vec![recorded(C4, 0), recorded(E4, BEAT)]]);
        assert_eq!(gathering, vec![recorded(G4, 0)]);
        assert_eq!(takes_ended(gathering, [Recorded::EndOfTake].into_iter()).1, vec![vec![recorded(G4, 0)]]);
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
        recording.state.session.lock().unwrap().undo().unwrap();
        assert_eq!(recording.notes_on(0), vec![], "one undo takes the whole take away");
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

        begin_recording(&recording.state, recording.tracks[1].0).unwrap();
        recording.play_a_beat_of(E4);
        recording.stop();
        recording.hand_over();

        assert_eq!(recording.notes_on(0), vec![(C4, 0, BEAT), (E4, BEAT, BEAT)]);
        assert_eq!(recording.notes_on(1), vec![]);
    }

    #[test]
    fn after_stop_the_playhead_goes_back_to_where_recording_began() {
        let mut recording = Recording::of_two_synths_with_the_second_muted();
        recording.state.engine.lock().unwrap().seek(BEAT * FRAMES_A_TICK);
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
        assert_eq!(recording.state.session.lock().unwrap().undo().unwrap(), None, "no step to undo");
    }

    #[test]
    fn a_take_with_notes_past_the_project_end_hands_over_how_many_were_left_out_and_why() {
        let recording = Recording::of_two_synths_with_the_second_muted();
        recording.record_the_track_showing(0);
        let end = recording.state.session.lock().unwrap().project().length_ticks();
        let track = recording.tracks[0];
        let take = [RecordedNote { track, ..recorded(C4, 0) }, RecordedNote { track, ..recorded(E4, end) }, RecordedNote { track, ..recorded(G4, end + BEAT) }];

        let handed = take_joined(&recording.state, &take).unwrap().expect("the take is handed over");

        assert_eq!(handed.left_out, "2 notes were left out: 2 past the project's end.");
        assert_eq!(recording.notes_on(0), vec![(C4, 0, BEAT)]);
    }

    #[test]
    fn a_take_with_nothing_left_out_hands_over_no_words() {
        let recording = Recording::of_two_synths_with_the_second_muted();
        recording.record_the_track_showing(0);
        let take = [RecordedNote { track: recording.tracks[0], ..recorded(C4, 0) }];

        assert_eq!(take_joined(&recording.state, &take).unwrap().expect("the take is handed over").left_out, "");
    }

    #[test]
    fn a_track_that_takes_no_notes_cannot_be_recorded_onto() {
        let recording = Recording::of_two_synths_with_the_second_muted();
        let not_there = recording.tracks[1].0 + 1;

        assert!(begin_recording(&recording.state, not_there).is_err());
        assert_eq!(recording.state.keys.recording(), None);
    }
}
