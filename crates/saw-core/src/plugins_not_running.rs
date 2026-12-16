use crate::notation::{quoted, quoted_name};
use crate::strip::MASTER_NAME;
use crate::{Project, StripKey, TrackId};

const CONTEXT_HEADING: &str = "Plugins not running, as the user sees on their strips, where each can be restarted:\n";
const DID_NOT_START_IN_TIME: &str =
    "its plugin did not start in time, so the track is silent; a window of the plugin's own, such as an update prompt, may be waiting for the user's answer";
const MISSING: &str = "its plugin is missing or could not start, so the track is silent";
const STARTING: &str = "its plugin is still starting, so the track is silent until it has";

struct Said {
    strip: StripKey,
    called: String,
    words: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PluginsNotRunning {
    pub missing: Vec<TrackId>,
    pub slow_to_start: Vec<TrackId>,
    pub starting: Vec<TrackId>,
    pub missing_effects: Vec<(StripKey, usize)>,
}

impl PluginsNotRunning {
    pub fn in_words(&self, project: &Project) -> String {
        let lines: String = self.said_of_every_strip(project).map(|said| format!("{}: {}\n", said.called, said.words)).collect();
        if lines.is_empty() { String::new() } else { format!("{CONTEXT_HEADING}{lines}") }
    }

    pub fn restarted_in_words(&self, project: &Project, strip: StripKey) -> String {
        let called = strip_called(project, strip).unwrap_or_default();
        let still: Vec<String> = self.said_of_every_strip(project).filter(|said| said.strip == strip).map(|said| said.words).collect();
        if still.is_empty() {
            format!("Restarted the plugins on {called}: they are running now.")
        } else {
            format!("Restarted the plugins on {called}, but not all of them are running: {}.", still.join("; and "))
        }
    }

    fn said_of_every_strip<'a>(&'a self, project: &'a Project) -> impl Iterator<Item = Said> + 'a {
        let instruments = project.tracks().iter().filter_map(|track| {
            Some(Said { strip: StripKey::Track(track.id), called: quoted_name(&track.name), words: self.instrument_said(track.id)?.to_string() })
        });
        let effects = self.missing_effects.iter().filter_map(|&(strip, place)| Some(Said { strip, called: strip_called(project, strip)?, words: effect_said(strip, place) }));
        instruments.chain(effects)
    }

    fn instrument_said(&self, track: TrackId) -> Option<&'static str> {
        if self.slow_to_start.contains(&track) {
            Some(DID_NOT_START_IN_TIME)
        } else if self.missing.contains(&track) {
            Some(MISSING)
        } else if self.starting.contains(&track) {
            Some(STARTING)
        } else {
            None
        }
    }
}

fn effect_said(strip: StripKey, place: usize) -> String {
    let heard = match strip {
        StripKey::Track(_) => "the track plays",
        StripKey::Bus(_) => "the bus plays",
        StripKey::Master => "everything plays",
    };
    format!("its effect {} is missing or could not start, so {heard} without it", place + 1)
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
    let track = project.tracks().iter().find(|track| track.name == name).map(|track| StripKey::Track(track.id));
    let bus = || project.buses().iter().find(|bus| bus.name == name).map(|bus| StripKey::Bus(bus.id));
    track.or_else(bus).ok_or_else(|| no_such_strip(project, name))
}

fn no_such_strip(project: &Project, name: &str) -> String {
    let tracks: Vec<String> = project.tracks().iter().map(|track| track.name.clone()).collect();
    let buses: Vec<String> = project.buses().iter().map(|bus| bus.name.clone()).collect();
    let buses = if buses.is_empty() { String::new() } else { format!("; the buses are: {}", quoted(&buses)) };
    format!("There is no track or bus named {}. The tracks are: {}{buses}.", quoted_name(name), quoted(&tracks))
}

fn has_plugins(project: &Project, strip: StripKey) -> bool {
    let instrument = strip.track().and_then(|track| project.tracks().iter().find(|there| there.id == track)).is_some_and(|track| track.instrument.is_some());
    instrument || project.strip(strip).is_some_and(|on| !on.effects.is_empty())
}

fn nothing_to_restart(called: &str, strip: StripKey) -> String {
    match strip {
        StripKey::Track(_) => format!("{called} plays no plugin and has no effects, so there is nothing to restart."),
        StripKey::Bus(_) | StripKey::Master => format!("{called} has no effects, so there is nothing to restart."),
    }
}

pub fn plugins_to_restart(project: &Project, name: &str, is_down: impl FnOnce(StripKey) -> bool) -> Result<StripKey, String> {
    let strip = strip_asked(project, name)?;
    let called = strip_called(project, strip).unwrap_or_default();
    if !has_plugins(project, strip) {
        return Err(nothing_to_restart(&called, strip));
    }
    if !is_down(strip) {
        return Err(format!("The plugins on {called} are all running, so nothing was restarted."));
    }
    Ok(strip)
}
