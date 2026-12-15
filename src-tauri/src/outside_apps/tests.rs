use std::path::PathBuf;

use saw_channel::APP_ID;
use saw_mcp::OpenSession;

use crate::testing::{app_state_on_an_engine, demo_session};

use super::*;

#[test]
fn the_channel_lives_in_the_folder_tauri_gives_this_app() {
    let config: serde_json::Value = serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();

    assert_eq!(config["identifier"], serde_json::json!(APP_ID));
}

#[test]
fn a_project_is_named_by_its_folder_or_not_at_all_before_its_first_save() {
    let saved = WhereSaved::from(Some(PathBuf::from("/Music/Song B.saw")));

    assert_eq!(opened_as(2, &WhereSaved::NotYet), Opened::unsaved(2));
    assert_eq!(opened_as(3, &saved), Opened::named(3, &storage::project_name(Path::new("/Music/Song B.saw"))));
}

#[test]
fn outside_apps_are_told_the_user_is_recording_from_the_same_flag_as_saws_assistant() {
    let (state, _processor) = app_state_on_an_engine(demo_session(), 48_000);
    let open = OpenProject::of(&state);
    let first = state.session.look(|session| session.project().tracks()[0].id).unwrap();

    let before = open.recording();
    state.keys.record_onto(first);
    let during = open.recording();
    state.keys.take_ended();

    assert_eq!((before, during, open.recording()), (false, true, false));
}

mod a_mix_from_an_outside_app {
    use std::future::{Future, ready};

    use saw_core::tool_input::{MixAsked, ViewChangeAsked};
    use saw_core::{OutsideWork, SYNTH_TRACK_NAME};
    use saw_engine::AudioProcessor;
    use saw_mcp::{Editor, LinesDone, MIX_TRACK, NO_EDITOR, NO_EDITOR_TO_SHOW, Seen};
    use serde_json::{Value, json};
    use tauri::async_runtime::block_on;

    use crate::testing::{page_json, whatever_its_edition};
    use crate::tools::mix_asked;
    use crate::{ProjectView, play_session};

    use super::*;

    const RATE: u32 = 48_000;
    const APP: &str = "Cursor";

    struct ShownToTheWindow {
        app: String,
        project: Value,
        session_was_free: bool,
    }

    #[derive(Clone)]
    struct Window {
        shown: Arc<Mutex<Vec<ShownToTheWindow>>>,
        session: Arc<Mutex<Session>>,
    }

    impl Window {
        fn of(state: &AppState) -> Window {
            Window { shown: Arc::default(), session: Arc::clone(&state.session) }
        }

        fn shown(&self) -> std::sync::MutexGuard<'_, Vec<ShownToTheWindow>> {
            self.shown.lock().unwrap()
        }
    }

    impl Editor for Window {
        fn seen(&self) -> impl Future<Output = Result<Seen, String>> + Send {
            ready(Err(NO_EDITOR.to_string()))
        }

        fn show(&self, _: ViewChangeAsked) -> impl Future<Output = Result<LinesDone, String>> + Send {
            ready(Err(NO_EDITOR_TO_SHOW.to_string()))
        }

        type Shown = Value;

        fn shown(&self, session: &Session) -> Value {
            page_json(ProjectView::of(session))
        }

        fn worked(&self, work: OutsideWork, project: Value) {
            let session_was_free = self.session.try_lock().is_ok();
            self.shown.lock().unwrap().push(ShownToTheWindow { app: work.app, project, session_was_free });
        }
    }

    struct Playing {
        state: AppState,
        processor: AudioProcessor,
        window: Window,
    }

    impl Playing {
        fn the_demo() -> Playing {
            let (state, processor) = app_state_on_an_engine(demo_session(), RATE);
            drop(play_session(&state, state.session.lock().unwrap()).unwrap());
            state.engine.lock().unwrap().play();
            let window = Window::of(&state);
            Playing { state, processor, window }
        }

        fn heard(&mut self) -> bool {
            self.state.engine.lock().unwrap().seek(0);
            let mut out = vec![0.0; RATE as usize / 5 * 2];
            self.processor.process(&mut out, 2);
            let once_a_released_note_has_died_away = &out[out.len() / 2..];
            once_a_released_note_has_died_away.iter().any(|sample| sample.abs() > 0.01)
        }

        fn mixed_by_the_assistant(&self, muted: bool) -> Value {
            let asked = MixAsked { track: SYNTH_TRACK_NAME.to_string(), muted: Some(muted), soloed: None, volume_percent: None };
            page_json(mix_asked(&self.state, asked).unwrap())["project"].clone()
        }

        fn mixed_by_an_app(&self, muted: bool) {
            let saw = SawMcp::over(OpenProject::of(&self.state)).seeing(self.window.clone());
            let fields = json!({ "track": SYNTH_TRACK_NAME, "muted": muted });
            block_on(saw.answered(MIX_TRACK, &fields, APP.to_string())).unwrap();
        }

        fn last_shown_by_the_app(&self) -> (String, Value) {
            let shown = self.window.shown();
            let last = shown.last().expect("the window was shown the app's work");
            (last.app.clone(), last.project.clone())
        }
    }

    fn muted(project: &Value) -> bool {
        project["tracks"][0]["muted"].as_bool().unwrap()
    }

    fn edition(project: &Value) -> u64 {
        project["edition"].as_u64().unwrap()
    }

    #[test]
    fn is_heard_and_shown_as_the_same_mute_from_saws_assistant_is() {
        let (mut by_the_assistant, mut by_an_app) = (Playing::the_demo(), Playing::the_demo());
        let heard_before = (by_the_assistant.heard(), by_an_app.heard());

        let shown_by_the_assistant = by_the_assistant.mixed_by_the_assistant(true);
        by_an_app.mixed_by_an_app(true);

        assert_eq!(heard_before, (true, true));
        assert_eq!((by_the_assistant.heard(), by_an_app.heard()), (false, false));
        assert_eq!(whatever_its_edition(by_an_app.last_shown_by_the_app().1), whatever_its_edition(shown_by_the_assistant.clone()));
        assert!(muted(&shown_by_the_assistant));
    }

    #[test]
    fn reaches_the_window_once_the_session_is_let_go() {
        let playing = Playing::the_demo();

        playing.mixed_by_an_app(true);

        let free: Vec<bool> = playing.window.shown().iter().map(|shown| shown.session_was_free).collect();
        assert_eq!(free, [true]);
    }

    #[test]
    fn after_the_assistants_leaves_the_apps_mix_heard_and_shown_under_the_apps_name() {
        let mut playing = Playing::the_demo();

        playing.mixed_by_the_assistant(true);
        playing.mixed_by_an_app(false);

        let (app, shown) = playing.last_shown_by_the_app();
        assert!(playing.heard());
        assert_eq!((app.as_str(), muted(&shown)), (APP, false));
    }

    #[test]
    fn followed_by_the_assistants_leaves_the_assistants_mix_heard_and_the_apps_card_under_its_name() {
        let mut playing = Playing::the_demo();

        playing.mixed_by_an_app(true);
        let shown_by_the_assistant = playing.mixed_by_the_assistant(false);

        let (app, _) = playing.last_shown_by_the_app();
        assert!(playing.heard());
        assert_eq!((app.as_str(), muted(&shown_by_the_assistant)), (APP, false));
    }

    #[test]
    fn after_the_assistants_reaches_the_window_as_a_later_edition_than_the_assistants_reply() {
        let playing = Playing::the_demo();

        let shown_by_the_assistant = playing.mixed_by_the_assistant(true);
        playing.mixed_by_an_app(false);

        let (_, shown_by_the_app) = playing.last_shown_by_the_app();
        assert!(edition(&shown_by_the_app) > edition(&shown_by_the_assistant));
    }

    #[test]
    fn followed_by_the_assistants_leaves_the_assistants_reply_a_later_edition_than_the_apps() {
        let playing = Playing::the_demo();

        playing.mixed_by_an_app(true);
        let shown_by_the_assistant = playing.mixed_by_the_assistant(false);

        let (_, shown_by_the_app) = playing.last_shown_by_the_app();
        assert!(edition(&shown_by_the_assistant) > edition(&shown_by_the_app));
    }
}
