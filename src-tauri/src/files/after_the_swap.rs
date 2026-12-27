use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::thread;

use saw_core::storage::{ChatEntry, OpenedFile, SavedChat, Speaker};
use saw_core::{Command, PluginRef, Project, Session, Sound, TimeSignature};
use saw_engine::{AudioPool, AudioProcessor};

use super::replace_with_brought_back;
use crate::AppState;
use crate::helper_starts::PluginsStarted;
use crate::plugin_helpers::PluginHelpers;
use crate::safety_copy;
use crate::testing::{app_state_on_an_engine, dls_found, page_json, whatever_stands, with_no_plugin_helper};

const RATE: u32 = 48_000;
const THE_SONG_SWAPPED_IN_BPM: f64 = 93.0;

fn poisoned<T: Send>(mutex: &Mutex<T>) {
    let panicked = thread::scope(|scope| {
        scope
            .spawn(|| {
                let _held = mutex.lock();
                panic!("a panic while the lock is held");
            })
            .join()
    });
    assert!(panicked.is_err(), "the lock is poisoned");
}

fn first_step_does(mut first: impl FnMut()) -> impl FnMut(PluginsStarted) {
    let mut done = false;
    move |_| {
        if !done {
            done = true;
            first();
        }
    }
}

fn a_song_playing_a_plugin() -> Project {
    let mut project = Project::new(THE_SONG_SWAPPED_IN_BPM, TimeSignature::new(4, 4));
    let track = project.add_track_playing("Piano", Sound::Synth);
    let mut session = Session::new(project);
    session.edit(vec![Command::SetTrackInstrument { track, instrument: Some(PluginRef { id: dls_found().id, state: Vec::new() }) }]).expect("the plugin is set");
    session.project().clone()
}

fn a_shell_with_no_plugin_helper() -> (AppState, AudioProcessor) {
    let (state, processor) = app_state_on_an_engine(Session::new(Project::demo()), RATE);
    *state.plugins.lock().expect("the plugins lock") = PluginHelpers::new(with_no_plugin_helper(RATE));
    (state, processor)
}

fn the_shell_holds_the_song_swapped_in(state: &AppState) {
    assert_eq!(state.opened.load(Ordering::SeqCst), 1, "the swap took place");
    assert_eq!(crate::held_through_a_panic(&state.session).project().tempo_bpm(), THE_SONG_SWAPPED_IN_BPM);
}

#[test]
fn a_hand_over_that_fails_after_the_swap_still_answers_with_the_song_swapped_in() {
    let (state, _processor) = a_shell_with_no_plugin_helper();

    let swapped = crate::replace_session_telling::<String>(&state, Session::new(a_song_playing_a_plugin()), None, AudioPool::new(RATE), whatever_stands, first_step_does(|| poisoned(&state.audio)));

    the_shell_holds_the_song_swapped_in(&state);
    let swapped = swapped.expect("once the swap took place, the answer is the song swapped in");
    assert_eq!(page_json(swapped.view)["tempoBpm"], THE_SONG_SWAPPED_IN_BPM);
    assert_eq!(swapped.notice.as_deref(), Some("The song's plugins could not be started: audio lock poisoned."));
}

#[test]
fn a_song_brought_back_whose_conversation_could_not_be_held_after_the_swap_is_still_answered_with_it() {
    let (state, _processor) = a_shell_with_no_plugin_helper();
    let chat = SavedChat { entries: vec![ChatEntry::said(Speaker::Claude, "Here.")], ..SavedChat::default() };
    let opened = OpenedFile { project: a_song_playing_a_plugin(), reverb_left_behind: Default::default() };

    let brought_back = safety_copy::leaving(&state, || {
        replace_with_brought_back(&state, opened, chat.clone(), None, whatever_stands, first_step_does(|| poisoned(safety_copy::the_brought_back_conversation(&state))))
    });

    the_shell_holds_the_song_swapped_in(&state);
    let brought_back = brought_back.expect("once the swap took place, the answer is the song swapped in");
    assert_eq!(page_json(brought_back.view)["tempoBpm"], THE_SONG_SWAPPED_IN_BPM);
    assert_eq!(brought_back.notice, None, "nothing the song needs failed");
    assert_eq!(*crate::held_through_a_panic(safety_copy::the_brought_back_conversation(&state)), Some(chat), "its conversation is held for the safety copy");
}

#[test]
fn an_opened_song_whose_plugins_could_not_be_started_after_the_swap_is_answered_with_it_and_says_so() {
    let (state, _processor) = a_shell_with_no_plugin_helper();
    let folder = saw_test_folders::scratch("shell-opened-after-the-swap").join("Song.saw");
    let opened = OpenedFile { project: a_song_playing_a_plugin(), reverb_left_behind: Default::default() };

    let opened = super::replace_with_opened_telling::<String>(&state, opened, &folder, whatever_stands, first_step_does(|| poisoned(&state.engine)));

    the_shell_holds_the_song_swapped_in(&state);
    let opened = opened.expect("once the swap took place, the answer is the song swapped in");
    assert_eq!(page_json(opened.view)["tempoBpm"], THE_SONG_SWAPPED_IN_BPM);
    assert_eq!(opened.notice.as_deref(), Some("The song's plugins could not be started: engine lock poisoned."));
}

#[test]
fn a_song_opened_after_one_whose_conversation_could_not_be_held_is_brought_back_as_well() {
    let (state, _processor) = a_shell_with_no_plugin_helper();
    let chat = SavedChat { entries: vec![ChatEntry::said(Speaker::Claude, "Here.")], ..SavedChat::default() };
    let first = OpenedFile { project: a_song_playing_a_plugin(), reverb_left_behind: Default::default() };
    let _first = safety_copy::leaving(&state, || {
        replace_with_brought_back(&state, first, SavedChat::default(), None, whatever_stands, first_step_does(|| poisoned(safety_copy::the_brought_back_conversation(&state))))
    });

    let then = OpenedFile { project: Project::demo(), reverb_left_behind: Default::default() };
    let brought_back = safety_copy::leaving(&state, || replace_with_brought_back(&state, then, chat.clone(), None, whatever_stands, |_| {}));

    brought_back.expect("the next song is brought back");
    assert_eq!(state.opened.load(Ordering::SeqCst), 2);
    assert_eq!(safety_copy::brought_back_conversation(&state), Ok(Some(chat)), "its conversation is held for the safety copy");
}
