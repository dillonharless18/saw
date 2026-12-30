use std::io;

use saw_core::{Command, PluginRef, Project, StripKey, TrackId};
use saw_plugin_host::link::Helper;

use crate::effect_helpers::{EffectBegun, chain_started, effects_of};
use crate::kept_helper::{Answered, Lent, StateToGive};
use crate::plugin_helper::InAHelper;
use crate::plugin_helpers::{HelperStart, Starting, plugin_of};

#[derive(Debug, Clone, PartialEq)]
pub enum Wanted {
    Instrument(TrackId, PluginRef),
    Effects(StripKey, Vec<PluginRef>),
}

impl Wanted {
    pub fn strip(&self) -> StripKey {
        match self {
            Wanted::Instrument(track, _) => StripKey::Track(*track),
            Wanted::Effects(strip, _) => *strip,
        }
    }

    pub fn is_still_wanted_by(&self, project: &Project) -> bool {
        match self {
            Wanted::Instrument(track, plugin) => plugin_of(project, *track) == Some(plugin),
            Wanted::Effects(strip, effects) => effects_of(project, *strip) == effects.as_slice(),
        }
    }

    fn plugins(&self) -> usize {
        match self {
            Wanted::Instrument(..) => 1,
            Wanted::Effects(_, effects) => effects.len(),
        }
    }

    fn begun(self, start: &HelperStart, starting: Starting) -> Begun {
        match self {
            Wanted::Instrument(track, plugin) => {
                let started = start.started_within(&plugin, starting);
                Begun::Instrument(track, plugin, started)
            }
            Wanted::Effects(strip, effects) => Begun::Effects(strip, chain_started(&start.built_ins_first(), &effects, starting)),
        }
    }
}

pub fn not_pending(wanted: Vec<Wanted>, pending: &[Wanted]) -> Vec<Wanted> {
    wanted.into_iter().fold(Vec::new(), |mut fresh, wanted| {
        if !pending.contains(&wanted) && !fresh.contains(&wanted) {
            fresh.push(wanted);
        }
        fresh
    })
}

#[expect(clippy::large_enum_variant, reason = "held only in the short list of helpers started together, one per instrument or effect chain, so boxing would add an allocation per helper to save a few hundred bytes each")]
pub enum Begun {
    Instrument(TrackId, PluginRef, io::Result<(Helper, InAHelper)>),
    Effects(StripKey, Vec<EffectBegun>),
}

impl Begun {
    pub fn wanted(&self) -> Wanted {
        match self {
            Begun::Instrument(track, plugin, _) => Wanted::Instrument(*track, plugin.clone()),
            Begun::Effects(strip, begun) => Wanted::Effects(*strip, begun.iter().map(|(plugin, _)| plugin.clone()).collect()),
        }
    }
}

fn restated(starting: Starting) -> impl FnMut(StateToGive) -> (Lent, Answered) {
    move |StateToGive { mut lent, state }| {
        let reply = lent.given_the_state(&state, starting.a_plugin_by());
        (lent, Answered::Restated(reply))
    }
}

#[must_use = "what was planned is started with no lock held, then handed over"]
pub struct Starts {
    start: HelperStart,
    starting: Starting,
    wanted: Vec<Wanted>,
    restates: Vec<StateToGive>,
}

impl Starts {
    pub fn new(start: HelperStart, starting: Starting, wanted: Vec<Wanted>) -> Starts {
        Starts { start, starting, wanted, restates: Vec::new() }
    }

    pub fn restating(self, restates: Vec<StateToGive>) -> Starts {
        Starts { restates, ..self }
    }

    pub fn is_empty(&self) -> bool {
        self.wanted.is_empty() && self.restates.is_empty()
    }

    pub fn started(self) -> Started {
        self.started_telling(|_| {})
    }

    pub fn started_telling(self, mut on_step: impl FnMut(PluginsStarted)) -> Started {
        let Starts { start, starting, wanted, restates } = self;
        let restated = restates.into_iter().map(restated(starting)).collect();
        let of = wanted.iter().map(Wanted::plugins).sum();
        let mut started = 0;
        on_step(PluginsStarted { started, of });
        let begun = wanted
            .into_iter()
            .map(|wanted| {
                started += wanted.plugins();
                let begun = wanted.begun(&start, starting);
                on_step(PluginsStarted { started, of });
                begun
            })
            .collect();
        Started { begun, restated }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PluginsStarted {
    pub started: usize,
    pub of: usize,
}

#[must_use = "what started is handed over under the locks"]
pub struct Started {
    pub(crate) begun: Vec<Begun>,
    pub(crate) restated: Vec<(Lent, Answered)>,
}

#[must_use = "a hand-over that gave a state back plays the session again, so a state wanted meanwhile is given next"]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterHandOver {
    Done,
    PlanAgain,
}

#[must_use = "the turns the replaced helpers still held go into the session the hand-over was for"]
#[derive(Debug)]
pub struct HandedOver {
    pub after: AfterHandOver,
    pub edits: Vec<Command>,
}

#[cfg(test)]
mod tests {
    use saw_core::{Command, PluginRef, Project, Session, Sound, StripKey, TimeSignature, TrackId};

    use super::{Wanted, not_pending};

    fn tone(state: u8) -> PluginRef {
        PluginRef { id: "fake:tone".to_string(), state: vec![state] }
    }

    fn a_track_playing(plugin: PluginRef) -> (Project, TrackId) {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let track = project.add_track_playing("Piano", Sound::Synth);
        let mut session = Session::new(project);
        session.edit(vec![Command::SetTrackInstrument { track, instrument: Some(plugin) }]).expect("the plugin is set");
        (session.project().clone(), track)
    }

    #[test]
    fn a_start_already_pending_or_listed_twice_is_started_once() {
        let pending = [Wanted::Instrument(TrackId(1), tone(1))];
        let wanted = vec![Wanted::Instrument(TrackId(1), tone(1)), Wanted::Instrument(TrackId(2), tone(1)), Wanted::Instrument(TrackId(2), tone(1))];
        assert_eq!(not_pending(wanted, &pending), vec![Wanted::Instrument(TrackId(2), tone(1))]);
    }

    #[test]
    fn a_pending_start_of_another_state_does_not_stand_for_the_one_wanted_now() {
        let pending = [Wanted::Instrument(TrackId(1), tone(1))];
        assert_eq!(not_pending(vec![Wanted::Instrument(TrackId(1), tone(2))], &pending), vec![Wanted::Instrument(TrackId(1), tone(2))]);
    }

    #[test]
    fn a_start_is_still_wanted_only_while_its_track_wants_that_plugin_with_that_state() {
        let (project, track) = a_track_playing(tone(1));
        assert!(Wanted::Instrument(track, tone(1)).is_still_wanted_by(&project));
        assert!(!Wanted::Instrument(track, tone(2)).is_still_wanted_by(&project));
        assert!(!Wanted::Instrument(TrackId(track.0 + 1), tone(1)).is_still_wanted_by(&project));
        assert!(Wanted::Effects(StripKey::Track(track), Vec::new()).is_still_wanted_by(&project));
        assert!(!Wanted::Effects(StripKey::Track(track), vec![tone(1)]).is_still_wanted_by(&project));
    }
}
