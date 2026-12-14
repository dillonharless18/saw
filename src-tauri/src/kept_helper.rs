use std::io;
use std::time::{Duration, Instant};

use saw_core::PluginRef;
use saw_plugin_host::link::{Asked, Helper};
use saw_plugin_host::{Edited, Pressed, Reply, Request};

use crate::plugin_helper::asked_by;

pub const A_HELPER_SETTLES_WITHIN: Duration = Duration::from_millis(500);
pub const ALL_HELPERS_SETTLE_WITHIN: Duration = Duration::from_secs(3);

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
    NotStarted(String),
}

#[derive(Debug, PartialEq, Eq)]
pub enum News<'a> {
    Stopped,
    NotStarted(&'a str),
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

pub struct KeptHelper<R> {
    pub plugin: PluginRef,
    helping: Helping<R>,
    told: bool,
}

impl<R: Reported> KeptHelper<R> {
    pub fn new(plugin: PluginRef, helping: Helping<R>) -> KeptHelper<R> {
        KeptHelper { plugin, helping, told: false }
    }

    pub fn running(&mut self) -> Option<&mut Helper> {
        match &mut self.helping {
            Helping::Running { helper, .. } => Some(helper),
            Helping::NotStarted(_) => None,
        }
    }

    pub fn is_not_started(&self) -> bool {
        matches!(self.helping, Helping::NotStarted(_))
    }

    pub fn is_down(&mut self) -> bool {
        self.running().is_none_or(Helper::has_stopped)
    }

    pub fn keys(&mut self) -> Vec<Pressed> {
        self.running().map(Helper::keys).unwrap_or_default()
    }

    pub fn edits(&mut self) -> Edits {
        let mut edits = Edits { plugins: Vec::new(), reported_changed: false };
        let Helping::Running { helper, reported } = &mut self.helping else { return edits };
        for edited in helper.edits() {
            edits.reported_changed |= R::of_edit(&edited) != *reported;
            self.plugin.state = edited.state;
            edits.plugins.push(self.plugin.clone());
        }
        edits
    }

    pub fn restated(&mut self, wanted: &PluginRef, by: Instant) -> Restating {
        let Helping::Running { helper, reported } = &mut self.helping else { return Restating::NotRunning };
        let _edits_made_before_the_state_given_back_are_overtaken = helper.edits();
        if !restated::<R>(helper, &wanted.state, by).is_ok_and(|now| now == *reported) {
            return Restating::Refused;
        }
        self.plugin = wanted.clone();
        Restating::Taken
    }

    pub fn untold(&mut self) -> Option<(&PluginRef, News<'_>)> {
        if self.told || !self.is_down() {
            return None;
        }
        self.told = true;
        let news = match &self.helping {
            Helping::Running { .. } => News::Stopped,
            Helping::NotStarted(why) => News::NotStarted(why),
        };
        Some((&self.plugin, news))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use saw_core::PluginRef;

    use super::{Edits, Helping, KeptHelper, Latency, News, Restating};

    fn quieter(state: u8) -> PluginRef {
        PluginRef { id: "fake:quieter".to_string(), state: vec![state] }
    }

    fn missing() -> KeptHelper<Latency> {
        KeptHelper::new(quieter(1), Helping::NotStarted("no such plugin".to_string()))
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
        assert_eq!(kept.untold().map(|(plugin, news)| (plugin.id.clone(), news)), Some(("fake:quieter".to_string(), News::NotStarted("no such plugin"))));
        assert!(kept.untold().is_none());
    }

    #[test]
    fn a_helper_that_did_not_start_makes_no_edits_and_takes_no_state() {
        let mut kept = missing();
        assert_eq!(kept.edits(), Edits { plugins: Vec::new(), reported_changed: false });
        assert_eq!(kept.restated(&quieter(2), Instant::now()), Restating::NotRunning);
        assert_eq!(kept.plugin.state, vec![1]);
    }
}
