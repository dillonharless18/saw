use std::io;
use std::time::{Duration, Instant};

use saw_core::PluginRef;
use saw_plugin_host::link::{Asked, Helper};
use saw_plugin_host::{Edited, Parameter, Pressed, Reply, Request, Setting};

use crate::built_in_effects::{BuiltInDial, built_in_controls, built_in_with};
use crate::plugin_helper::{asked_by, asked_within};

pub const A_HELPER_SETTLES_WITHIN: Duration = Duration::from_millis(500);
pub const ALL_HELPERS_SETTLE_WITHIN: Duration = Duration::from_secs(3);
pub const CONTROLS_ANSWERED_WITHIN: Duration = Duration::from_secs(5);

pub trait Reported: PartialEq + Sized {
    fn of_reply(reply: &Reply) -> Option<Self>;
    fn of_edit(edited: &Edited) -> Self;
}

pub type LatencyAndTail = (u32, u32);

impl Reported for LatencyAndTail {
    fn of_reply(reply: &Reply) -> Option<Self> {
        match reply {
            Reply::Report { latency_frames, tail_frames } => Some((*latency_frames, *tail_frames)),
            _ => None,
        }
    }

    fn of_edit(edited: &Edited) -> Self {
        (edited.latency_frames, edited.tail_frames)
    }
}

pub type Latency = u32;

impl Reported for Latency {
    fn of_reply(reply: &Reply) -> Option<Self> {
        match reply {
            Reply::Report { latency_frames, .. } => Some(*latency_frames),
            _ => None,
        }
    }

    fn of_edit(edited: &Edited) -> Self {
        edited.latency_frames
    }
}

fn restated<R: Reported>(helper: &mut Helper, state: &[u8], by: Instant) -> io::Result<R> {
    asked_by(helper, &Request::SetState { state: state.to_vec() }, by, |reply| matches!(reply, Reply::StateSet).then_some(()))?;
    asked_by(helper, &Request::Report, by, R::of_reply)
}

pub fn settling_by(asked_at: Instant) -> Instant {
    asked_at + A_HELPER_SETTLES_WITHIN.min(ALL_HELPERS_SETTLE_WITHIN)
}

fn asked_to_settle_unless_busy_or_gone(helper: &mut Helper) -> Option<(&mut Helper, Asked)> {
    let asked = helper.ask(&Request::Settle).ok()?;
    Some((helper, asked))
}

pub fn settled_together<'a>(helpers: impl IntoIterator<Item = &'a mut Helper>, by: Instant) {
    let asked: Vec<(&mut Helper, Asked)> = helpers.into_iter().filter_map(asked_to_settle_unless_busy_or_gone).collect();
    for (helper, asked) in asked {
        let _a_helper_slow_to_answer_is_owed_its_reply = helper.answered_by(asked, by);
    }
}

pub enum Helping<R> {
    Running { helper: Helper, reported: R },
    NotStarted(NotStarted),
    InProcess(BuiltInDial),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotStarted {
    TookTooLong,
    Failed(String),
}

impl NotStarted {
    pub fn of(error: &io::Error) -> NotStarted {
        match error.kind() {
            io::ErrorKind::TimedOut => NotStarted::TookTooLong,
            _ => NotStarted::Failed(error.to_string()),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum News<'a> {
    Stopped,
    NotStarted(&'a NotStarted),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restating {
    Taken,
    Refused,
    NotRunning,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Edits {
    pub plugins: Vec<PluginRef>,
    pub reported_changed: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ControlsSet {
    pub edits: Edits,
    pub set: PluginRef,
}

fn no_edits() -> Edits {
    Edits { plugins: Vec::new(), reported_changed: false }
}

fn not_running() -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, "the plugin is not running")
}

fn controls_of(reply: &Reply) -> Option<Vec<Parameter>> {
    match reply {
        Reply::Controls { controls } => Some(controls.clone()),
        _ => None,
    }
}

fn controls_set_of(reply: &Reply) -> Option<Edited> {
    match reply {
        Reply::ControlsSet { edited } => Some(edited.clone()),
        _ => None,
    }
}

fn taken<R: Reported>(plugin: &mut PluginRef, reported: &R, edited: Edited, edits: &mut Edits) {
    edits.reported_changed |= R::of_edit(&edited) != *reported;
    plugin.state = edited.state;
    edits.plugins.push(plugin.clone());
}

fn drained<R: Reported>(helper: &mut Helper, plugin: &mut PluginRef, reported: &R) -> Edits {
    let mut edits = Edits { plugins: Vec::new(), reported_changed: false };
    for edited in helper.edits() {
        taken(plugin, reported, edited, &mut edits);
    }
    edits
}

pub struct KeptHelper<R> {
    pub plugin: PluginRef,
    helping: Helping<R>,
    told: bool,
    controls: Option<Vec<Parameter>>,
    controls_stale: bool,
}

impl<R: Reported> KeptHelper<R> {
    pub fn new(plugin: PluginRef, helping: Helping<R>) -> KeptHelper<R> {
        KeptHelper { plugin, helping, told: false, controls: None, controls_stale: true }
    }

    pub fn running(&mut self) -> Option<&mut Helper> {
        match &mut self.helping {
            Helping::Running { helper, .. } => Some(helper),
            Helping::NotStarted(_) | Helping::InProcess(_) => None,
        }
    }

    pub fn is_in_process(&self) -> bool {
        matches!(self.helping, Helping::InProcess(_))
    }

    pub fn is_not_started(&self) -> bool {
        matches!(self.helping, Helping::NotStarted(_))
    }

    pub fn has_stopped(&mut self) -> bool {
        self.running().is_some_and(Helper::has_stopped)
    }

    pub fn took_too_long(&self) -> bool {
        matches!(self.helping, Helping::NotStarted(NotStarted::TookTooLong))
    }

    pub fn is_down(&mut self) -> bool {
        match &mut self.helping {
            Helping::Running { helper, .. } => helper.has_stopped(),
            Helping::NotStarted(_) => true,
            Helping::InProcess(_) => false,
        }
    }

    pub fn keys(&mut self) -> Vec<Pressed> {
        self.running().map(Helper::keys).unwrap_or_default()
    }

    pub fn edits(&mut self) -> Edits {
        let Helping::Running { helper, reported } = &mut self.helping else { return no_edits() };
        let edits = drained(helper, &mut self.plugin, reported);
        self.controls_stale |= !edits.plugins.is_empty();
        edits
    }

    pub fn controls_known(&mut self) -> Option<Vec<Parameter>> {
        if self.is_in_process() {
            return built_in_controls(&self.plugin);
        }
        if self.is_down() {
            self.controls = None;
            return None;
        }
        let helper = self.running()?;
        if helper.controls_changed() || self.controls_stale {
            self.controls_stale = false;
            self.controls = self.controls().ok();
        }
        self.controls.clone()
    }

    pub fn controls(&mut self) -> io::Result<Vec<Parameter>> {
        if self.is_in_process() {
            return built_in_controls(&self.plugin).ok_or_else(not_running);
        }
        let helper = self.running().ok_or_else(not_running)?;
        asked_within(helper, &Request::Controls, CONTROLS_ANSWERED_WITHIN, controls_of)
    }

    pub fn controls_set(&mut self, settings: &[Setting]) -> io::Result<ControlsSet> {
        let (helper, reported) = match &mut self.helping {
            Helping::Running { helper, reported } => (helper, reported),
            Helping::NotStarted(_) => return Err(not_running()),
            Helping::InProcess(dial) => {
                self.plugin = built_in_with(&self.plugin, settings)?;
                dial.turned_to(&self.plugin);
                return Ok(ControlsSet { edits: no_edits(), set: self.plugin.clone() });
            }
        };
        let setting = Request::SetControls { settings: settings.to_vec() };
        let set = asked_within(helper, &setting, CONTROLS_ANSWERED_WITHIN, controls_set_of)?;
        let mut edits = drained(helper, &mut self.plugin, reported);
        edits.reported_changed |= R::of_edit(&set) != *reported;
        self.plugin.state = set.state;
        self.controls_stale = true;
        Ok(ControlsSet { edits, set: self.plugin.clone() })
    }

    pub fn restated(&mut self, wanted: &PluginRef, by: Instant) -> Restating {
        let (helper, reported) = match &mut self.helping {
            Helping::Running { helper, reported } => (helper, reported),
            Helping::NotStarted(_) => return Restating::NotRunning,
            Helping::InProcess(dial) => {
                dial.turned_to(wanted);
                self.plugin = wanted.clone();
                return Restating::Taken;
            }
        };
        let _edits_made_before_the_state_given_back_are_overtaken = helper.edits();
        if !restated::<R>(helper, &wanted.state, by).is_ok_and(|now| now == *reported) {
            return Restating::Refused;
        }
        self.plugin = wanted.clone();
        self.controls_stale = true;
        Restating::Taken
    }

    pub fn untold(&mut self) -> Option<(&PluginRef, News<'_>)> {
        if self.told || !self.is_down() {
            return None;
        }
        self.told = true;
        let news = match &self.helping {
            Helping::Running { .. } | Helping::InProcess(_) => News::Stopped,
            Helping::NotStarted(why) => News::NotStarted(why),
        };
        Some((&self.plugin, news))
    }
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::time::Instant;

    use saw_core::PluginRef;

    use super::{Edits, Helping, KeptHelper, Latency, News, NotStarted, Restating};

    fn quieter(state: u8) -> PluginRef {
        PluginRef { id: "fake:quieter".to_string(), state: vec![state] }
    }

    fn missing() -> KeptHelper<Latency> {
        KeptHelper::new(quieter(1), Helping::NotStarted(NotStarted::Failed("no such plugin".to_string())))
    }

    #[test]
    fn a_helper_that_did_not_start_is_down_and_not_running() {
        let mut kept = missing();
        assert!(kept.is_not_started());
        assert!(kept.is_down());
        assert!(kept.running().is_none());
        assert!(kept.keys().is_empty());
    }

    #[test]
    fn a_helper_that_did_not_start_is_told_of_once_with_why() {
        let mut kept = missing();
        assert_eq!(kept.untold().map(|(plugin, news)| (plugin.id.clone(), news)), Some(("fake:quieter".to_string(), News::NotStarted(&NotStarted::Failed("no such plugin".to_string())))));
        assert!(kept.untold().is_none());
    }

    #[test]
    fn a_start_that_ran_out_of_time_took_too_long_and_any_other_failure_keeps_its_words() {
        assert_eq!(NotStarted::of(&io::Error::new(io::ErrorKind::TimedOut, "it did not answer in time")), NotStarted::TookTooLong);
        assert_eq!(NotStarted::of(&io::Error::new(io::ErrorKind::NotFound, "no such plugin")), NotStarted::Failed("no such plugin".to_string()));
    }

    #[test]
    fn only_a_helper_whose_start_ran_out_of_time_took_too_long() {
        assert!(!missing().took_too_long());
        assert!(KeptHelper::<Latency>::new(quieter(1), Helping::NotStarted(NotStarted::TookTooLong)).took_too_long());
    }

    #[test]
    fn a_helper_that_did_not_start_has_no_controls_known() {
        assert_eq!(missing().controls_known(), None);
    }

    #[test]
    fn a_helper_that_did_not_start_makes_no_edits_and_takes_no_state() {
        let mut kept = missing();
        assert_eq!(kept.edits(), Edits { plugins: Vec::new(), reported_changed: false });
        assert_eq!(kept.restated(&quieter(2), Instant::now()), Restating::NotRunning);
        assert_eq!(kept.plugin.state, vec![1]);
    }
}
