use std::io;

use saw_core::{Command, PluginRef, Session, StripKey, TrackId};
use saw_engine::{EngineHandle, create_engine};
use saw_lib::plugin_helpers::{HelperStart, PLUGINS_START_WITHIN, PluginHelpers, edits_into};
use saw_plugin_host::fake::LAGGING_AT_FIRST_FRAMES;
use saw_plugin_host::{Deadline, Reply, Request};

use crate::common::{LONG_ENOUGH_FOR_A_BUSY_MACHINE, SAMPLE_RATE, project_playing, the_fake_helper};

const LAGGING: &str = "fake:lagging";
const QUIETER: &str = "fake:quieter";
const FULL: [u8; 4] = 1.0f32.to_le_bytes();
const TITLE: &str = "Track: Lagging";
const BEHIND_THE_QUIETER: usize = 1;

fn lagging_by(frames: u32) -> PluginRef {
    PluginRef { id: LAGGING.to_string(), state: frames.to_le_bytes().to_vec() }
}

#[derive(Clone, Copy)]
enum Played {
    AsTheInstrument,
    AsAnEffectBehindAnother,
}

struct Open {
    session: Session,
    track: TrackId,
    played: Played,
    helpers: PluginHelpers,
    engine: EngineHandle,
}

fn lagging_played(played: Played) -> Open {
    let (project, track) = project_playing(Vec::new());
    let mut session = Session::new(project);
    let strip = StripKey::Track(track);
    let placed = match played {
        Played::AsTheInstrument => vec![Command::SetTrackInstrument { track, instrument: Some(lagging_by(LAGGING_AT_FIRST_FRAMES)) }],
        Played::AsAnEffectBehindAnother => vec![
            Command::AddEffect { strip, effect: PluginRef { id: QUIETER.to_string(), state: FULL.to_vec() } },
            Command::AddEffect { strip, effect: lagging_by(LAGGING_AT_FIRST_FRAMES) },
        ],
    };
    session.edit(placed).expect("the lagging fake is placed");
    let start = HelperStart { program: the_fake_helper().to_path_buf(), sample_rate: SAMPLE_RATE, deadline: Deadline::Fixed(LONG_ENOUGH_FOR_A_BUSY_MACHINE), starts_within: PLUGINS_START_WITHIN };
    let (mut engine, _processor) = create_engine(SAMPLE_RATE);
    let mut helpers = PluginHelpers::new(start);
    let none_yet = helpers.follow(session.project(), &mut engine);
    assert_eq!(none_yet, Vec::new(), "nothing ran before to hand anything over");
    Open { session, track, played, helpers, engine }
}

impl Open {
    fn window_turned(&mut self) {
        let opened = match self.played {
            Played::AsTheInstrument => self.helpers.open_window(self.track, TITLE),
            Played::AsAnEffectBehindAnother => self.helpers.open_effect_window(StripKey::Track(self.track), BEHIND_THE_QUIETER, TITLE),
        };
        opened.expect("the window opens, which doubles the lag");
    }

    fn recorded(&self, plugin: PluginRef) -> Command {
        match self.played {
            Played::AsTheInstrument => Command::SetTrackInstrument { track: self.track, instrument: Some(plugin) },
            Played::AsAnEffectBehindAnother => Command::SetEffect { strip: StripKey::Track(self.track), place: BEHIND_THE_QUIETER, effect: plugin },
        }
    }

    fn lagging_in_the_song(&self) -> PluginRef {
        let track = self.session.project().tracks().iter().find(|track| track.id == self.track).expect("the track");
        match self.played {
            Played::AsTheInstrument => track.instrument.clone().expect("the instrument"),
            Played::AsAnEffectBehindAnother => track.strip.effects[BEHIND_THE_QUIETER].clone(),
        }
    }

    fn its_turn_written_and_still_unheard(&mut self) {
        for mut lent in self.helpers.lent_to_settle() {
            lent.answered_within(&Request::Settle, LONG_ENOUGH_FOR_A_BUSY_MACHINE, |reply| matches!(reply, Reply::Settled).then_some(())).expect("the helper settles, its turn written ahead of its reply");
            let _given_back_with_its_turn_unread = self.helpers.controls_were_set(lent, Err(io::Error::other("only asked to settle")));
        }
    }

    fn restarted_once_its_lag_changed(&mut self) -> Vec<Command> {
        self.window_turned();
        let heard = self.helpers.settle();
        assert_eq!(heard, vec![self.recorded(lagging_by(2 * LAGGING_AT_FIRST_FRAMES))], "the watcher hears the first turn, whose lag asks for a restart");
        assert!(edits_into(&mut self.session, heard));
        self.window_turned();
        self.its_turn_written_and_still_unheard();
        self.helpers.follow(self.session.project(), &mut self.engine)
    }
}

fn a_turn_still_unheard_when_its_plugin_restarts_reaches_the_song(played: Played) -> Open {
    let mut open = lagging_played(played);
    let turned_twice = lagging_by(4 * LAGGING_AT_FIRST_FRAMES);

    let handed_over = open.restarted_once_its_lag_changed();

    assert_eq!(handed_over, vec![open.recorded(turned_twice.clone())], "the hand-over takes the turn the old helper still held");
    assert!(edits_into(&mut open.session, handed_over));
    assert_eq!(open.lagging_in_the_song(), turned_twice);
    assert_eq!(open.helpers.follow(open.session.project(), &mut open.engine), Vec::new(), "the new helper is given the turn and writes nothing of its own");
    assert_eq!((open.helpers.missing(), open.helpers.missing_effects()), (Vec::new(), Vec::new()), "the new helper runs");
    open
}

#[test]
fn a_turn_still_unheard_when_an_instrument_restarts_reaches_the_song_and_its_new_helper() {
    let mut open = a_turn_still_unheard_when_its_plugin_restarts_reaches_the_song(Played::AsTheInstrument);
    assert_eq!(open.helpers.state_of(open.track).expect("the new helper answers"), lagging_by(4 * LAGGING_AT_FIRST_FRAMES).state);
}

#[test]
fn a_turn_still_unheard_when_an_effect_chain_restarts_reaches_the_effect_at_its_place() {
    let _the_effects_state_is_not_asked_of_its_helper = a_turn_still_unheard_when_its_plugin_restarts_reaches_the_song(Played::AsAnEffectBehindAnother);
}
