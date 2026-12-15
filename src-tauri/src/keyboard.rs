use std::convert::Infallible;
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use saw_core::{Session, TrackId};
use saw_engine::{Keyboards, KeysShowing, LiveKeys, MidiInputs, play_keys};
use tauri::{AppHandle, Emitter, Manager};

use crate::{AppState, lock, session_taken_now};

const LOOK_AGAIN_EVERY: Duration = Duration::from_secs(1);
const KEYBOARDS_EVENT: &str = "keyboards";

#[tauri::command]
pub(crate) fn track_showing(state: tauri::State<'_, AppState>, track_id: Option<u32>) -> Result<(), String> {
    keys_follow(&*session_taken_now(&state.session)?, &state.keys, track_id);
    Ok(())
}

#[tauri::command]
pub(crate) fn keyboards(state: tauri::State<'_, AppState>) -> Result<Vec<String>, String> {
    Ok(lock(&state.keyboards, "keyboards")?.names())
}

pub(crate) fn open_keyboards(live_keys: LiveKeys) -> (KeysShowing, Keyboards) {
    let (keys, keyboards) = play_keys(MidiInputs::started(), live_keys);
    log_keyboards(&keyboards.names());
    (keys, keyboards)
}

pub(crate) fn spawn_keyboard_watcher(app: AppHandle) {
    thread::spawn(move || {
        let Err(error) = watch_keyboards(&app);
        eprintln!("midi inputs no longer looked for: {error}");
    });
}

fn watch_keyboards(app: &AppHandle) -> Result<Infallible, String> {
    loop {
        thread::sleep(LOOK_AGAIN_EVERY);
        if let Some(names) = look_again(&app.state::<AppState>().keyboards)? {
            log_keyboards(&names);
            let _ = app.emit(KEYBOARDS_EVENT, names);
        }
    }
}

fn look_again(keyboards: &Mutex<Keyboards>) -> Result<Option<Vec<String>>, String> {
    Ok(lock(keyboards, "keyboards")?.look_again())
}

fn log_keyboards(names: &[String]) {
    keyboard_words(names).iter().for_each(|words| eprintln!("{words}"));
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

pub(crate) fn keys_go_to(session: &Session, track_id: Option<u32>) -> Option<TrackId> {
    track_id.map(TrackId).filter(|track| session.project().tracks().iter().any(|there| there.id == *track && there.takes_notes()))
}

#[cfg(test)]
mod tests {
    use saw_core::{Project, Sound, TimeSignature, TrackKind, TrackSetting};
    use saw_engine::{AudioProcessor, FakeKeyboard, Sequence, create_engine, play_keys};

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
    const KEYS: &str = "Keys";
    const KEYSTATION: &str = "Keystation 49";
    const SAW_SCALE: &str = "SAW scale";
    const SYNTH: TrackKind = TrackKind::Instrument(Sound::Synth);

    fn opened(keyboard: FakeKeyboard) -> Keyboards {
        let (mut handle, _processor) = create_engine(SAMPLE_RATE);
        play_keys(keyboard, handle.take_live_keys().unwrap()).1
    }

    struct Playing {
        session: Session,
        processor: AudioProcessor,
        keys: KeysShowing,
        keyboard: FakeKeyboard,
        keyboards: Mutex<Keyboards>,
        tracks: [TrackId; 2],
    }

    impl Playing {
        fn with_muted(muted: usize) -> Playing {
            Playing::with_keyboards(muted, &[KEYS])
        }

        fn with_keyboards(muted: usize, names: &[&str]) -> Playing {
            Playing::of([SYNTH; 2], Some(muted), names)
        }

        fn with_an_audio_track_second() -> Playing {
            Playing::of([SYNTH, TrackKind::Audio], None, &[KEYS])
        }

        fn of(kinds: [TrackKind; 2], muted: Option<usize>, names: &[&str]) -> Playing {
            let mut project = Project::new(120.0, TimeSignature::new(4, 4));
            let tracks = [project.add_track_of_kind("One", kinds[0]), project.add_track_of_kind("Two", kinds[1])];
            let mut session = Session::new(project);
            if let Some(muted) = muted {
                session.set_track_setting(tracks[muted], TrackSetting::Muted(true)).unwrap();
            }
            let (mut handle, processor) = create_engine(SAMPLE_RATE);
            handle.load(Sequence::from_project(&session.audible(), SAMPLE_RATE));
            let keyboard = FakeKeyboard::named(names);
            let (keys, keyboards) = play_keys(keyboard.clone(), handle.take_live_keys().unwrap());
            Playing { session, processor, keys, keyboard, keyboards: Mutex::new(keyboards), tracks }
        }

        fn look_again(&self) -> Option<Vec<String>> {
            look_again(&self.keyboards).unwrap()
        }

        fn show(&mut self, track: Option<u32>) -> &mut Self {
            keys_follow(&self.session, &self.keys, track);
            self
        }

        fn show_track(&mut self, index: usize) -> &mut Self {
            self.show(Some(self.tracks[index].0))
        }

        fn loudest_while_a_key_is_held(&mut self) -> f32 {
            self.loudest_while_a_key_is_held_on(KEYS)
        }

        fn loudest_while_a_key_is_held_on(&mut self, keyboard: &str) -> f32 {
            self.press(keyboard);
            let loudest = self.loudest_over(A_TENTH_OF_A_SECOND);
            self.let_go(keyboard);
            self.let_the_release_ring_out();
            loudest
        }

        fn press(&self, keyboard: &str) {
            self.keyboard.send(keyboard, &[NOTE_ON, MIDDLE_C, FIRM]);
        }

        fn let_go(&self, keyboard: &str) {
            self.keyboard.send(keyboard, &[NOTE_OFF, MIDDLE_C, 0]);
        }

        fn let_the_release_ring_out(&mut self) {
            self.loudest_over(PAST_A_RELEASE);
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
        let opened = |names: &[&str]| keyboard_words(&opened(FakeKeyboard::named(names)).names());

        assert_eq!(opened(&[KEYSTATION, SAW_SCALE]), ["midi input: Keystation 49", "midi input: SAW scale"]);
        assert_eq!(opened(&[]), ["midi input: none"]);
    }

    #[test]
    fn the_keyboards_sent_name_each_input_opened_in_the_order_opened() {
        let sent = |names: &[&str]| opened(FakeKeyboard::named(names)).names();

        assert_eq!(sent(&[KEYSTATION, SAW_SCALE]), [KEYSTATION, SAW_SCALE]);
        assert_eq!(sent(&[]), Vec::<String>::new());
    }

    #[test]
    fn an_input_that_would_not_open_is_not_among_the_keyboards_sent() {
        let one_refusing = FakeKeyboard::named(&[KEYSTATION, "Broken", SAW_SCALE]).refusing(&["Broken"]);

        assert_eq!(opened(one_refusing).names(), [KEYSTATION, SAW_SCALE]);
    }

    fn named(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn a_keyboard_plugged_in_after_launch_is_opened_named_and_played() {
        let mut playing = Playing::with_keyboards(1, &[]);
        playing.show_track(0);

        playing.keyboard.plug_in(KEYSTATION);

        assert_eq!(playing.look_again(), Some(named(&[KEYSTATION])));
        assert!(playing.loudest_while_a_key_is_held_on(KEYSTATION) > HEARD);
    }

    #[test]
    fn a_keyboard_pulled_out_while_a_key_is_held_lets_the_note_go_and_is_no_longer_named() {
        let mut playing = Playing::with_muted(1);
        playing.show_track(0);
        playing.press(KEYS);
        playing.keyboard.pull_out(KEYS);
        assert!(playing.loudest_over(PAST_A_RELEASE) > HEARD, "held until the keyboards are looked at again");

        assert_eq!(playing.look_again(), Some(Vec::new()));

        playing.let_the_release_ring_out();
        assert_eq!(playing.loudest_over(A_TENTH_OF_A_SECOND), 0.0);
    }

    #[test]
    fn looking_again_with_nothing_plugged_in_or_out_sends_no_list() {
        let playing = Playing::with_muted(1);

        assert_eq!(playing.look_again(), None);
    }

    #[test]
    fn a_keyboard_pulled_out_and_plugged_back_in_plays_again() {
        let mut playing = Playing::with_muted(1);
        playing.show_track(0);
        playing.keyboard.pull_out(KEYS);
        playing.look_again();

        playing.keyboard.plug_in(KEYS);

        assert_eq!(playing.look_again(), Some(named(&[KEYS])));
        assert!(playing.loudest_while_a_key_is_held() > HEARD);
    }

    #[test]
    fn an_audio_track_takes_no_keys_so_one_held_while_it_shows_is_silent() {
        let mut playing = Playing::with_an_audio_track_second();
        let audio = playing.tracks[1];

        assert_eq!(keys_go_to(&playing.session, Some(audio.0)), None);
        assert_eq!(playing.show_track(1).loudest_while_a_key_is_held(), 0.0);
        assert!(playing.show_track(0).loudest_while_a_key_is_held() > HEARD, "the instrument beside it still plays");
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
