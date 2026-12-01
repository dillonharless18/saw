use saw_core::{Session, TrackId};
use saw_engine::{Keyboards, KeysShowing, LiveKeys, MidiInputs, play_keys};

use crate::{AppState, lock};

#[tauri::command]
pub(crate) fn track_showing(state: tauri::State<'_, AppState>, track_id: Option<u32>) -> Result<(), String> {
    keys_follow(&*lock(&state.session, "session")?, &state.keys, track_id);
    Ok(())
}

#[tauri::command]
pub(crate) fn keyboards(state: tauri::State<'_, AppState>) -> Result<Vec<String>, String> {
    Ok(names_opened(&*lock(&state.keyboards, "keyboards")?))
}

fn names_opened(keyboards: &Keyboards) -> Vec<String> {
    keyboards.names().to_vec()
}

pub(crate) fn open_keyboards(live_keys: LiveKeys) -> (KeysShowing, Keyboards) {
    let (keys, keyboards) = play_keys(MidiInputs, live_keys);
    keyboard_words(keyboards.names()).iter().for_each(|words| eprintln!("{words}"));
    (keys, keyboards)
}

fn keyboard_words(names: &[String]) -> Vec<String> {
    match names {
        [] => vec!["midi input: none".to_string()],
        names => names.iter().map(|name| format!("midi input: {name}")).collect(),
    }
}

fn keys_follow(session: &Session, keys: &KeysShowing, track_id: Option<u32>) {
    keys.show(keys_go_to(session, track_id));
}

fn keys_go_to(session: &Session, track_id: Option<u32>) -> Option<TrackId> {
    track_id.map(TrackId).filter(|track| session.project().tracks().iter().any(|there| there.id == *track))
}

#[cfg(test)]
mod tests {
    use saw_core::{Project, Sound, TimeSignature, TrackSetting};
    use saw_engine::{AudioProcessor, FakeKeyboard, Port, Sequence, create_engine, play_keys};

    use super::*;

    const SAMPLE_RATE: u32 = 48_000;
    const STEREO: usize = 2;
    const A_TENTH_OF_A_SECOND: usize = SAMPLE_RATE as usize / 10;
    const PAST_A_RELEASE: usize = SAMPLE_RATE as usize / 2;
    const HEARD: f32 = 0.01;
    const NOTE_ON: u8 = 0x90;
    const NOTE_OFF: u8 = 0x80;
    const MIDDLE_C: u8 = 60;
    const FIRM: u8 = 100;
    const KEYBOARD: Port = 0;

    fn opened(keyboard: FakeKeyboard) -> Keyboards {
        let (mut handle, _processor) = create_engine(SAMPLE_RATE);
        play_keys(keyboard, handle.take_live_keys().unwrap()).1
    }

    struct Playing {
        session: Session,
        processor: AudioProcessor,
        keys: KeysShowing,
        keyboard: FakeKeyboard,
        tracks: [TrackId; 2],
    }

    impl Playing {
        fn with_muted(muted: usize) -> Playing {
            let mut project = Project::new(120.0, TimeSignature::new(4, 4));
            let tracks = [project.add_track_playing("One", Sound::Synth), project.add_track_playing("Two", Sound::Synth)];
            let mut session = Session::new(project);
            session.set_track_setting(tracks[muted], TrackSetting::Muted(true)).unwrap();
            let (mut handle, processor) = create_engine(SAMPLE_RATE);
            handle.load(Sequence::from_project(&session.audible(), SAMPLE_RATE));
            let keyboard = FakeKeyboard::named(&["Keys"]);
            let (keys, _opened) = play_keys(keyboard.clone(), handle.take_live_keys().unwrap());
            Playing { session, processor, keys, keyboard, tracks }
        }

        fn show(&mut self, track: Option<u32>) -> &mut Self {
            keys_follow(&self.session, &self.keys, track);
            self
        }

        fn show_track(&mut self, index: usize) -> &mut Self {
            self.show(Some(self.tracks[index].0))
        }

        fn loudest_while_a_key_is_held(&mut self) -> f32 {
            self.keyboard.send(KEYBOARD, &[NOTE_ON, MIDDLE_C, FIRM]);
            let loudest = self.loudest_over(A_TENTH_OF_A_SECOND);
            self.keyboard.send(KEYBOARD, &[NOTE_OFF, MIDDLE_C, 0]);
            self.loudest_over(PAST_A_RELEASE);
            loudest
        }

        fn loudest_over(&mut self, frames: usize) -> f32 {
            let mut out = vec![0.0; frames * STEREO];
            self.processor.process(&mut out, STEREO);
            out.iter().fold(0.0, |loudest, sample| loudest.max(sample.abs()))
        }
    }

    #[test]
    fn a_key_plays_the_track_showing_and_not_another() {
        let mut playing = Playing::with_muted(1);

        assert!(playing.show_track(0).loudest_while_a_key_is_held() > HEARD);
        assert_eq!(playing.show_track(1).loudest_while_a_key_is_held(), 0.0);
    }

    #[test]
    fn after_another_track_comes_to_show_the_keys_play_that_one() {
        let mut playing = Playing::with_muted(0);

        assert_eq!(playing.show_track(0).loudest_while_a_key_is_held(), 0.0);
        assert!(playing.show_track(1).loudest_while_a_key_is_held() > HEARD);
    }

    #[test]
    fn with_no_track_showing_a_key_is_silent() {
        let mut playing = Playing::with_muted(1);

        assert_eq!(playing.show_track(0).show(None).loudest_while_a_key_is_held(), 0.0);
    }

    #[test]
    fn each_midi_input_opened_is_named_in_the_log_or_none_is_said() {
        let opened = |names: &[&str]| keyboard_words(opened(FakeKeyboard::named(names)).names());

        assert_eq!(opened(&["Keystation 49", "SAW scale"]), ["midi input: Keystation 49", "midi input: SAW scale"]);
        assert_eq!(opened(&[]), ["midi input: none"]);
    }

    #[test]
    fn the_keyboards_sent_name_each_input_opened_in_the_order_opened() {
        let sent = |names: &[&str]| names_opened(&opened(FakeKeyboard::named(names)));

        assert_eq!(sent(&["Keystation 49", "SAW scale"]), ["Keystation 49", "SAW scale"]);
        assert_eq!(sent(&[]), Vec::<String>::new());
    }

    #[test]
    fn an_input_that_would_not_open_is_not_among_the_keyboards_sent() {
        let one_refusing = FakeKeyboard::named(&["Keystation 49", "Broken", "SAW scale"]).refusing(&["Broken"]);

        assert_eq!(names_opened(&opened(one_refusing)), ["Keystation 49", "SAW scale"]);
    }

    #[test]
    fn a_track_the_project_does_not_have_takes_no_keys() {
        let Playing { session, tracks, .. } = Playing::with_muted(1);
        let not_there = tracks.iter().map(|track| track.0).max().unwrap() + 1;

        assert_eq!(keys_go_to(&session, Some(not_there)), None);
        assert_eq!(keys_go_to(&session, None), None);
        assert_eq!(keys_go_to(&session, Some(tracks[0].0)), Some(tracks[0]));
    }
}
