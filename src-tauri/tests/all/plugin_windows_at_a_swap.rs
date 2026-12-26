use std::time::{Duration, Instant};

use saw_core::{Command, PluginRef, Session, StripKey, TrackId};
use saw_engine::{EngineHandle, create_engine};
use saw_lib::plugin_helpers::{HelperStart, PLUGINS_START_WITHIN, PluginHelpers, edits_into};
use saw_plugin_host::Deadline;

use crate::common::{SAMPLE_RATE, project_playing, the_fake_helper};

const FAKE_KNOB: &str = "fake:knob";
const FAKE_PROGRAMS: &str = "fake:programs";
const RHODES: &[u8] = b"sound=\"Rhodes\"";
const FULL: [u8; 4] = 1.0f32.to_le_bytes();
const HALF: [u8; 4] = 0.5f32.to_le_bytes();
const TITLE: &str = "Track";
const LONG_ENOUGH_FOR_A_BUSY_MACHINE: Duration = Duration::from_secs(5);
const LONG_ENOUGH_FOR_A_STEP_TO_CLOSE: Duration = Duration::from_secs(1);

fn knob(state: &[u8]) -> PluginRef {
    PluginRef { id: FAKE_KNOB.to_string(), state: state.to_vec() }
}

fn programs() -> PluginRef {
    PluginRef { id: FAKE_PROGRAMS.to_string(), state: RHODES.to_vec() }
}

#[derive(Clone, Copy)]
enum Held {
    AsInstrument,
    AsEffect,
}

fn a_saved_song(held: Held, plugin: &PluginRef) -> (Session, TrackId) {
    let (project, track) = project_playing(Vec::new());
    let mut session = Session::new(project);
    let holding = match held {
        Held::AsInstrument => Command::SetTrackInstrument { track, instrument: Some(plugin.clone()) },
        Held::AsEffect => Command::AddEffect { strip: StripKey::Track(track), effect: plugin.clone() },
    };
    session.edit(vec![holding]).expect("the knob is put on the track");
    let point = session.save_point();
    session.mark_saved(point);
    (session, track)
}

fn turned(held: Held, track: TrackId, state: &[u8]) -> Command {
    match held {
        Held::AsInstrument => Command::SetTrackInstrument { track, instrument: Some(knob(state)) },
        Held::AsEffect => Command::SetEffect { strip: StripKey::Track(track), place: 0, effect: knob(state) },
    }
}

struct Open {
    held: Held,
    plugin: PluginRef,
    session: Session,
    track: TrackId,
    helpers: PluginHelpers,
    engine: EngineHandle,
}

impl Open {
    fn playing(held: Held) -> Open {
        Open::playing_through(held, knob(&FULL))
    }

    fn playing_through(held: Held, plugin: PluginRef) -> Open {
        let (session, track) = a_saved_song(held, &plugin);
        let (mut engine, _processor) = create_engine(SAMPLE_RATE);
        let start = HelperStart { program: the_fake_helper().to_path_buf(), sample_rate: SAMPLE_RATE, deadline: Deadline::Fixed(LONG_ENOUGH_FOR_A_BUSY_MACHINE), starts_within: PLUGINS_START_WITHIN };
        let mut helpers = PluginHelpers::new(start);
        helpers.follow(session.project(), &mut engine);
        Open { held, plugin, session, track, helpers, engine }
    }

    fn window_turned(&mut self) {
        match self.held {
            Held::AsInstrument => self.helpers.open_window(self.track, TITLE),
            Held::AsEffect => self.helpers.open_effect_window(StripKey::Track(self.track), 0, TITLE),
        }
        .expect("the window opens and its knob turns");
    }

    fn the_turn_reached_saw(&mut self) {
        let _answered_after_the_edit_it_wrote_first = match self.held {
            Held::AsInstrument => self.helpers.controls_of(self.track),
            Held::AsEffect => self.helpers.effect_controls_of(StripKey::Track(self.track), 0),
        }
        .expect("the helper answers");
    }

    fn lent_out(&mut self) -> Box<dyn std::any::Any> {
        match self.held {
            Held::AsInstrument => Box::new(self.helpers.instrument_lent(self.track).expect("the instrument is lent out")),
            Held::AsEffect => Box::new(self.helpers.effect_lent_to_set(StripKey::Track(self.track), 0, &[]).expect("the effect is lent out")),
        }
    }

    fn turned_to(&self, state: &[u8]) -> Command {
        turned(self.held, self.track, state)
    }

    fn left_for(&mut self, opened: Session) -> Session {
        let left_with = self.helpers.edits_before_another_song();
        let _the_song_left_may_have_nothing_to_take = edits_into(&mut self.session, left_with);
        let starts = self.helpers.planned_for_another_project(opened.project(), &mut self.engine);
        let _planned_again_by_the_follow_after = self.helpers.handed_over(opened.project(), starts.started(), &mut self.engine);
        self.helpers.follow(opened.project(), &mut self.engine);
        std::mem::replace(&mut self.session, opened)
    }

    fn edits_heard_within(&mut self, within: Duration) -> Vec<Command> {
        let until = Instant::now() + within;
        let mut heard = Vec::new();
        while heard.is_empty() && Instant::now() < until {
            heard = self.helpers.window_edits();
        }
        heard
    }

    fn the_other_song(&self) -> Session {
        let (session, its_track) = a_saved_song(self.held, &self.plugin);
        assert_eq!(its_track, self.track, "both songs hold the plugin on a track of the same id");
        session
    }
}

fn a_turn_before_the_swap_counts_for_the_song_left_and_never_reaches_the_song_opened(held: Held) {
    let mut open = Open::playing(held);
    open.window_turned();
    open.the_turn_reached_saw();
    let opened = open.the_other_song();

    let left = open.left_for(opened);

    assert!(left.has_unsaved_changes(), "the turn is asked about in the song left");
    assert_eq!(open.edits_heard_within(LONG_ENOUGH_FOR_A_STEP_TO_CLOSE), Vec::new());
    assert!(!open.session.has_unsaved_changes(), "the song opened is not marked unsaved");
}

fn a_turn_in_the_song_opened_right_after_the_swap_counts(held: Held) {
    let mut open = Open::playing(held);
    open.window_turned();
    let opened = open.the_other_song();
    let _left_with_the_turn_if_it_came_in_time = open.left_for(opened);

    open.window_turned();

    assert_eq!(open.edits_heard_within(LONG_ENOUGH_FOR_A_BUSY_MACHINE), vec![open.turned_to(&HALF)]);
}

#[test]
fn an_instruments_turn_before_the_swap_counts_for_the_song_left_and_never_reaches_the_song_opened() {
    a_turn_before_the_swap_counts_for_the_song_left_and_never_reaches_the_song_opened(Held::AsInstrument);
}

#[test]
fn an_effects_turn_before_the_swap_counts_for_the_song_left_and_never_reaches_the_song_opened() {
    a_turn_before_the_swap_counts_for_the_song_left_and_never_reaches_the_song_opened(Held::AsEffect);
}

#[test]
fn an_instruments_turn_in_the_song_opened_right_after_the_swap_counts() {
    a_turn_in_the_song_opened_right_after_the_swap_counts(Held::AsInstrument);
}

#[test]
fn an_effects_turn_in_the_song_opened_right_after_the_swap_counts() {
    a_turn_in_the_song_opened_right_after_the_swap_counts(Held::AsEffect);
}

fn a_turn_heard_by_a_helper_out_on_loan_at_the_swap_counts_for_the_song_left(held: Held) {
    let mut open = Open::playing(held);
    open.window_turned();
    open.the_turn_reached_saw();
    let lent = open.lent_out();

    let taken = open.helpers.edits_before_another_song();

    assert_eq!(taken, vec![open.turned_to(&HALF)]);
    let opened = open.the_other_song();
    let _left = open.left_for(opened);
    drop(lent);
    assert_eq!(open.edits_heard_within(LONG_ENOUGH_FOR_A_STEP_TO_CLOSE), Vec::new());
    assert!(!open.session.has_unsaved_changes());
}

#[test]
fn a_turn_heard_by_an_instrument_out_on_loan_at_the_swap_counts_for_the_song_left() {
    a_turn_heard_by_a_helper_out_on_loan_at_the_swap_counts_for_the_song_left(Held::AsInstrument);
}

#[test]
fn a_turn_heard_by_an_effect_out_on_loan_at_the_swap_counts_for_the_song_left() {
    a_turn_heard_by_a_helper_out_on_loan_at_the_swap_counts_for_the_song_left(Held::AsEffect);
}

fn a_change_the_window_never_told_of_before_the_swap_is_not_settled_into_the_song_opened(held: Held) {
    let mut open = Open::playing_through(held, programs());
    open.window_turned();
    let opened = open.the_other_song();

    let _left = open.left_for(opened);

    assert_eq!(open.helpers.settle(), Vec::new(), "the song opened takes nothing the song left's window changed");
}

#[test]
fn an_instruments_change_never_told_of_before_the_swap_is_not_settled_into_the_song_opened() {
    a_change_the_window_never_told_of_before_the_swap_is_not_settled_into_the_song_opened(Held::AsInstrument);
}

#[test]
fn an_effects_change_never_told_of_before_the_swap_is_not_settled_into_the_song_opened() {
    a_change_the_window_never_told_of_before_the_swap_is_not_settled_into_the_song_opened(Held::AsEffect);
}
