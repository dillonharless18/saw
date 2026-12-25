use crate::notation::{quoted, quoted_name};
use crate::strip::MASTER_NAME;
use crate::{EffectSlotId, Project, StripKey, TrackId};

const CONTEXT_HEADING: &str = "Plugins not running, as the user sees on their strips, where each can be restarted:\n";
const DID_NOT_START_IN_TIME: &str =
    "its plugin did not start in time, so the track is silent; a window of the plugin's own, such as an update prompt, may be waiting for the user's answer";
const MISSING: &str = "its plugin is missing or could not start, so the track is silent";
const EFFECTS_WINDOW_MAY_WAIT: &str = "a window of the effect's own, such as an update prompt, may be waiting for the user's answer";
const STARTING: &str = "its plugin is still starting, so the track is silent until it has";
const STOPPED: &str = "its plugin stopped, so the track is silent";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StripRunning {
    Running,
    Starting,
    Down,
}

struct Said {
    strip: StripKey,
    called: String,
    words: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NotRunning {
    Starting,
    Late,
    Missing,
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginAt {
    Instrument(TrackId),
    Effect(StripKey, usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Listed {
    at: PluginAt,
    slot: Option<EffectSlotId>,
    state: NotRunning,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PluginsNotRunning {
    listed: Vec<Listed>,
}

impl FromIterator<(PluginAt, NotRunning)> for PluginsNotRunning {
    fn from_iter<T: IntoIterator<Item = (PluginAt, NotRunning)>>(listed: T) -> Self {
        PluginsNotRunning::told_with_slots(listed.into_iter().map(|(at, state)| (at, None, state)))
    }
}

fn where_the_slot_stands(project: &Project, slot: EffectSlotId) -> Option<PluginAt> {
    project.strip_keys().find_map(|strip| {
        let place = project.strip(strip)?.place_of_slot(slot)?;
        Some(PluginAt::Effect(strip, place))
    })
}

impl PluginsNotRunning {
    pub fn told_with_slots(listed: impl IntoIterator<Item = (PluginAt, Option<EffectSlotId>, NotRunning)>) -> Self {
        PluginsNotRunning { listed: listed.into_iter().map(|(at, slot, state)| Listed { at, slot, state }).collect() }
    }

    pub fn placed_in(&self, project: &Project) -> PluginsNotRunning {
        let placed = |listed: &Listed| match listed.slot {
            Some(slot) => Some(Listed { at: where_the_slot_stands(project, slot)?, ..*listed }),
            None => Some(*listed),
        };
        PluginsNotRunning { listed: self.listed.iter().filter_map(placed).collect() }
    }

    pub fn state_of(&self, at: PluginAt) -> Option<NotRunning> {
        self.listed_at(at).min()
    }

    pub fn states(&self) -> impl Iterator<Item = (PluginAt, NotRunning)> + '_ {
        let first_listed = |(index, listed): &(usize, &Listed)| self.listed[..*index].iter().all(|earlier| earlier.at != listed.at);
        self.listed.iter().enumerate().filter(first_listed).filter_map(|(_, listed)| Some((listed.at, self.state_of(listed.at)?)))
    }

    pub fn states_with_slots(&self) -> impl Iterator<Item = (PluginAt, Option<EffectSlotId>, NotRunning)> + '_ {
        self.states().map(|(at, state)| (at, self.slot_told(at, state), state))
    }

    fn slot_told(&self, at: PluginAt, state: NotRunning) -> Option<EffectSlotId> {
        self.listed.iter().find(|listed| listed.at == at && listed.state == state)?.slot
    }

    fn listed_at(&self, at: PluginAt) -> impl Iterator<Item = NotRunning> + '_ {
        self.listed.iter().filter(move |listed| listed.at == at).map(|listed| listed.state)
    }

    pub fn in_words(&self, project: &Project) -> String {
        let lines: String = self.said_of_every_strip(project).map(|said| format!("{}: {}\n", said.called, said.words)).collect();
        if lines.is_empty() { String::new() } else { format!("{CONTEXT_HEADING}{lines}") }
    }

    pub fn restarted_in_words(&self, project: &Project, strip: StripKey, still_down: bool) -> String {
        let called = strip_called(project, strip).unwrap_or_default();
        let still: Vec<String> = self.said_of_every_strip(project).filter(|said| said.strip == strip).map(|said| said.words).collect();
        match (still_down, still.is_empty()) {
            (false, _) => format!("Restarted the plugins on {called}: they are running now."),
            (true, true) => format!("Restarted the plugins on {called}, but not all of them are running: one stopped again. Tell the user rather than restarting it again."),
            (true, false) => format!("Restarted the plugins on {called}, but not all of them are running: {}.", still.join("; and ")),
        }
    }

    fn said_of_every_strip<'a>(&'a self, project: &'a Project) -> impl Iterator<Item = Said> + 'a {
        let instruments = project.tracks().iter().filter_map(|track| {
            Some(Said { strip: StripKey::Track(track.id), called: quoted_name(&track.name), words: instrument_said(self.state_of(PluginAt::Instrument(track.id))?).to_string() })
        });
        let effects = self.listed.iter().filter_map(move |&Listed { at, state, .. }| match at {
            PluginAt::Effect(strip, place) if self.effect_told(at, state) => Some(Said { strip, called: strip_called(project, strip)?, words: effect_said(strip, place, state) }),
            PluginAt::Effect(..) | PluginAt::Instrument(_) => None,
        });
        instruments.chain(effects)
    }

    fn effect_told(&self, at: PluginAt, listed_as: NotRunning) -> bool {
        listed_as == NotRunning::Stopped || self.state_of(at) == Some(listed_as)
    }
}

fn instrument_said(state: NotRunning) -> &'static str {
    match state {
        NotRunning::Late => DID_NOT_START_IN_TIME,
        NotRunning::Missing => MISSING,
        NotRunning::Starting => STARTING,
        NotRunning::Stopped => STOPPED,
    }
}

fn effect_said(strip: StripKey, place: usize, state: NotRunning) -> String {
    let (silent, plays) = match strip {
        StripKey::Track(_) => ("the track is silent", "the track plays"),
        StripKey::Bus(_) => ("the bus is silent", "the bus plays"),
        StripKey::Master => ("nothing is heard", "everything plays"),
    };
    let effect = place + 1;
    match state {
        NotRunning::Missing => format!("its effect {effect} is missing or could not start, so {plays} without it"),
        NotRunning::Late => format!("its effect {effect} did not start in time, so {plays} without it; {EFFECTS_WINDOW_MAY_WAIT}"),
        NotRunning::Starting => format!("its effect {effect} is still starting, so {plays} without it until it has"),
        NotRunning::Stopped => format!("its effect {effect} stopped, so {silent}"),
    }
}

fn strip_called(project: &Project, strip: StripKey) -> Option<String> {
    let name = project.strip_name(strip)?;
    Some(match strip {
        StripKey::Track(_) => quoted_name(name),
        StripKey::Bus(_) => format!("the bus {}", quoted_name(name)),
        StripKey::Master => MASTER_NAME.to_string(),
    })
}

fn strip_asked(project: &Project, name: &str) -> Result<StripKey, String> {
    let name = name.trim();
    if name.is_empty() {
        return Ok(StripKey::Master);
    }
    match (project.track_called(name), project.bus_called(name)) {
        (Ok(track), _) => Ok(StripKey::Track(track.id)),
        (Err(_), Some(bus)) => Ok(StripKey::Bus(bus.id)),
        (Err(tracks), None) => Err(no_such_strip(project, name, &tracks)),
    }
}

fn no_such_strip(project: &Project, name: &str, tracks: &[String]) -> String {
    let buses: Vec<String> = project.buses().iter().map(|bus| bus.name.clone()).collect();
    let buses = if buses.is_empty() { String::new() } else { format!("; the buses are: {}", quoted(&buses)) };
    format!("There is no track or bus named {}. The tracks are: {}{buses}.", quoted_name(name), quoted(tracks))
}

fn has_plugins(project: &Project, strip: StripKey) -> bool {
    let instrument = strip.track().and_then(|track| project.track_with(track)).is_some_and(|track| track.instrument.is_some());
    instrument || project.strip(strip).is_some_and(|on| !on.effects.is_empty())
}

fn nothing_to_restart(called: &str, strip: StripKey) -> String {
    match strip {
        StripKey::Track(_) => format!("{called} plays no plugin and has no effects, so there is nothing to restart."),
        StripKey::Bus(_) | StripKey::Master => format!("{called} has no effects, so there is nothing to restart."),
    }
}

pub fn plugins_to_restart(project: &Project, name: &str, running: impl FnOnce(StripKey) -> StripRunning) -> Result<StripKey, String> {
    let strip = strip_asked(project, name)?;
    let called = strip_called(project, strip).unwrap_or_default();
    if !has_plugins(project, strip) {
        return Err(nothing_to_restart(&called, strip));
    }
    match running(strip) {
        StripRunning::Down => Ok(strip),
        StripRunning::Running => Err(format!("The plugins on {called} are all running, so nothing was restarted.")),
        StripRunning::Starting => Err(format!("The plugins on {called} are still starting, so nothing was restarted: wait for them.")),
    }
}
