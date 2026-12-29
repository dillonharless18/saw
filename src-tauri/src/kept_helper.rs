use std::io;
use std::mem;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use saw_core::PluginRef;
use saw_plugin_host::link::{Asked, EditsHeard, Helper};
use saw_plugin_host::{Edited, Parameter, Pressed, Reply, Request, Setting};

use crate::helper_life::{Hearing, HelperLife, Restate, Stage, hearing_once_back};
use crate::plugin_helper::{asked_by, asked_within};

pub use crate::helper_life::{Answered, ControlsSet, Edits, Latency, LatencyAndTail, Look, News, NotStarted, Reported, Restating, Taken, no_edits, not_running};

pub const A_HELPER_SETTLES_WITHIN: Duration = Duration::from_millis(500);
pub const ALL_HELPERS_SETTLE_WITHIN: Duration = Duration::from_secs(3);
pub const CONTROLS_ANSWERED_WITHIN: Duration = Duration::from_secs(5);

fn state_given(helper: &mut Helper, state: &[u8], by: Instant) -> io::Result<Reply> {
    asked_by(helper, &Request::SetState { state: state.to_vec() }, by, |reply| matches!(reply, Reply::StateSet).then_some(()))?;
    asked_by(helper, &Request::Report, by, |reply| Some(reply.clone()))
}

pub fn settling_by(asked_at: Instant) -> Instant {
    asked_at + A_HELPER_SETTLES_WITHIN.min(ALL_HELPERS_SETTLE_WITHIN)
}

fn asked_to_settle_unless_busy_or_gone(helper: &mut Helper) -> Option<(&mut Helper, Asked)> {
    let asked = helper.ask(&Request::Settle).ok()?;
    Some((helper, asked))
}

fn settled_helpers_together<'a>(helpers: impl IntoIterator<Item = &'a mut Helper>, by: Instant) {
    let asked: Vec<(&mut Helper, Asked)> = helpers.into_iter().filter_map(asked_to_settle_unless_busy_or_gone).collect();
    for (helper, asked) in asked {
        let _a_helper_slow_to_answer_is_owed_its_reply = helper.answered_by(asked, by);
    }
}

pub enum Helping<R> {
    Running { helper: Helper, reported: R },
    NotStarted(NotStarted),
}

static LENT: AtomicU64 = AtomicU64::new(0);

pub struct Lent {
    helper: Helper,
    ticket: u64,
    its_state_given: Arc<AtomicBool>,
}

pub struct StateToGive {
    pub lent: Lent,
    pub state: Vec<u8>,
}

pub enum ToRestate {
    NothingToGive,
    Lent(StateToGive),
    OnItsWay,
    Refused,
    NotRunning,
}

pub fn sorted<K>(asked: impl IntoIterator<Item = (K, ToRestate)>) -> (Vec<StateToGive>, Vec<K>) {
    asked.into_iter().fold((Vec::new(), Vec::new()), |(mut to_give, mut refused), (key, restate)| {
        match restate {
            ToRestate::Lent(give) => to_give.push(give),
            ToRestate::Refused | ToRestate::NotRunning => refused.push(key),
            ToRestate::NothingToGive | ToRestate::OnItsWay => {}
        }
        (to_give, refused)
    })
}

impl Lent {
    pub fn controls(&mut self) -> io::Result<Vec<Parameter>> {
        asked_within(&mut self.helper, &Request::Controls, CONTROLS_ANSWERED_WITHIN, controls_of)
    }

    pub fn controls_set(&mut self, settings: &[Setting]) -> io::Result<Edited> {
        asked_within(&mut self.helper, &Request::SetControls { settings: settings.to_vec() }, CONTROLS_ANSWERED_WITHIN, controls_set_of)
    }

    pub fn given_the_state(&mut self, state: &[u8], by: Instant) -> io::Result<Reply> {
        let _edits_made_before_the_state_given_back_are_overtaken = self.helper.edits();
        let given = state_given(&mut self.helper, state, by);
        let _edits_written_ahead_of_its_reply_are_overtaken_too = self.helper.edits();
        if given.is_ok() {
            self.its_state_given.store(true, Ordering::Release);
        }
        given
    }

    pub fn answered_within<T>(&mut self, request: &Request, within: Duration, wanted: impl FnOnce(&Reply) -> Option<T>) -> io::Result<T> {
        asked_within(&mut self.helper, request, within, wanted)
    }

    pub fn helper(&mut self) -> &mut Helper {
        &mut self.helper
    }
}

pub fn settled_together(lent: &mut [Lent], by: Instant) {
    settled_helpers_together(lent.iter_mut().map(Lent::helper), by);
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

struct Away {
    edits: EditsHeard,
    its_state_given: Arc<AtomicBool>,
}

impl Away {
    fn edits_once_its_state_is_given(&self) -> Vec<Edited> {
        if self.its_state_given.load(Ordering::Acquire) { self.edits.taken() } else { Vec::new() }
    }
}

enum Held {
    Here(Helper),
    Away(Away),
    Nothing,
}

impl Held {
    fn helper(&mut self) -> Option<&mut Helper> {
        match self {
            Held::Here(helper) => Some(helper),
            Held::Away(_) | Held::Nothing => None,
        }
    }

    fn has_stopped(&mut self) -> bool {
        self.helper().is_some_and(Helper::has_stopped)
    }

    fn contents_not_held(&mut self) -> bool {
        self.helper().is_some_and(Helper::contents_not_held)
    }

    fn controls_changed(&mut self) -> bool {
        self.helper().is_some_and(Helper::controls_changed)
    }

    fn edits(&mut self, hearing: Hearing) -> Vec<Edited> {
        match (hearing, self) {
            (Hearing::TheHelper, Held::Here(helper)) => helper.edits(),
            (Hearing::TheLoan, Held::Away(away)) => away.edits.taken(),
            (Hearing::TheLoanOnceItsStateIsGiven, Held::Away(away)) => away.edits_once_its_state_is_given(),
            _ => Vec::new(),
        }
    }
}

pub struct KeptHelper<R> {
    life: Box<HelperLife<R>>,
    held: Held,
}

impl<R: Reported> KeptHelper<R> {
    pub fn new(plugin: PluginRef, helping: Helping<R>) -> KeptHelper<R> {
        let (stage, held) = match helping {
            Helping::Running { helper, reported } => (Stage::Running { reported }, Held::Here(helper)),
            Helping::NotStarted(why) => (Stage::NotStarted(why), Held::Nothing),
        };
        KeptHelper { life: Box::new(HelperLife::new(plugin, stage)), held }
    }

    pub fn plugin(&self) -> &PluginRef {
        &self.life.plugin
    }

    pub fn keeps_for_when_it_can_start(&mut self, wanted: &PluginRef) {
        self.life.keeps_for_when_it_can_start(wanted);
    }

    pub fn running(&mut self) -> Option<&mut Helper> {
        self.held.helper()
    }

    pub fn lend(&mut self) -> io::Result<Lent> {
        self.lent_heading_for(None)
    }

    fn lent_heading_for(&mut self, restating: Option<PluginRef>) -> io::Result<Lent> {
        match mem::replace(&mut self.held, Held::Nothing) {
            Held::Here(helper) => {
                let ticket = LENT.fetch_add(1, Ordering::Relaxed);
                match self.life.lent(ticket, restating) {
                    Ok(()) => {
                        let its_state_given = Arc::new(AtomicBool::new(false));
                        self.held = Held::Away(Away { edits: helper.edits_heard(), its_state_given: Arc::clone(&its_state_given) });
                        Ok(Lent { helper, ticket, its_state_given })
                    }
                    Err(refused) => {
                        self.held = Held::Here(helper);
                        Err(refused)
                    }
                }
            }
            elsewhere => {
                self.held = elsewhere;
                Err(self.life.why_not_lent())
            }
        }
    }

    pub fn lent_as(&self, lent: &Lent) -> bool {
        self.life.lent_as(lent.ticket)
    }

    pub fn heading_for(&self) -> &PluginRef {
        self.life.heading_for()
    }

    pub fn lent_to_open_its_window(&mut self) -> io::Result<Lent> {
        let lent = self.lend()?;
        self.life.opened_its_window();
        Ok(lent)
    }

    pub fn window_closed(&mut self) {
        if !self.life.asks_its_window_closed() {
            return;
        }
        let Some(helper) = self.held.helper() else { return };
        if let Ok(asked) = helper.ask(&Request::CloseWindow) {
            self.life.window_close_asked();
            let _its_answer_is_owed_and_waited_for_by_no_one = helper.answered_by(asked, Instant::now());
        }
    }

    pub fn left_for_another_song(&mut self) {
        self.life.left_for_another_song();
    }

    pub fn state_in_doubt(&self) -> bool {
        self.life.state_in_doubt()
    }

    pub fn lent_to_restate(&mut self, wanted: &PluginRef) -> ToRestate {
        match self.life.asked_to_restate(wanted) {
            Restate::NothingToGive => ToRestate::NothingToGive,
            Restate::Lend => self.lent_heading_for(Some(wanted.clone())).map_or(ToRestate::Refused, |lent| ToRestate::Lent(StateToGive { lent, state: wanted.state.clone() })),
            Restate::OnItsWay => ToRestate::OnItsWay,
            Restate::Refused => ToRestate::Refused,
            Restate::NotRunning => ToRestate::NotRunning,
        }
    }

    pub fn back(&mut self, lent: Lent, answered: Answered) -> Taken {
        if !self.life.lent_as(lent.ticket) {
            return Taken::Nothing;
        }
        self.held = Held::Here(lent.helper);
        let heard = self.held.edits(hearing_once_back(&answered));
        self.life.back(lent.ticket, answered, heard)
    }

    pub fn is_lent(&self) -> bool {
        self.life.is_lent()
    }

    pub fn is_not_started(&self) -> bool {
        self.life.is_not_started()
    }

    pub fn has_stopped(&mut self) -> bool {
        self.held.has_stopped()
    }

    pub fn took_too_long(&self) -> bool {
        self.life.took_too_long()
    }

    pub fn is_down(&mut self) -> bool {
        let stopped = self.held.has_stopped();
        self.life.is_down(stopped)
    }

    pub fn keys(&mut self) -> Vec<Pressed> {
        self.running().map(Helper::keys).unwrap_or_default()
    }

    pub fn knobs_grabbed(&mut self) -> Vec<u32> {
        self.running().map(Helper::knobs_grabbed).unwrap_or_default()
    }

    pub fn edits_seen(&mut self, look: Look) -> Edits {
        let heard = self.held.edits(self.life.hears(look));
        self.life.edits_heard(look, heard)
    }

    pub fn wants_reading(&mut self) -> bool {
        let stopped = self.held.has_stopped();
        let relisted = self.life.reads_signs(stopped) && self.held.controls_changed();
        self.life.wants_reading(stopped, relisted)
    }

    pub fn controls_known(&mut self) -> Option<Vec<Parameter>> {
        let stopped = self.held.has_stopped();
        self.life.controls_known(stopped)
    }

    pub fn controls(&mut self) -> io::Result<Vec<Parameter>> {
        let helper = self.running().ok_or_else(not_running)?;
        asked_within(helper, &Request::Controls, CONTROLS_ANSWERED_WITHIN, controls_of)
    }

    pub fn wants_a_restart(&mut self) -> bool {
        let stopped = self.held.has_stopped();
        let contents_not_held = self.life.reads_signs(stopped) && self.held.contents_not_held();
        self.life.wants_a_restart(stopped, contents_not_held)
    }

    pub fn untold(&mut self) -> Option<(&PluginRef, News<'_>)> {
        let stopped = self.held.has_stopped();
        let contents_not_held = self.life.asks_of_its_contents(stopped) && self.held.contents_not_held();
        self.life.untold(stopped, contents_not_held)
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use saw_core::PluginRef;

    use super::{Edits, Helping, KeptHelper, Latency, Look, News, NotStarted, ToRestate};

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
        assert_eq!(kept.edits_seen(Look::ByTheWatcher), Edits { plugins: Vec::new(), reported_changed: false });
        assert!(matches!(kept.lent_to_restate(&quieter(2)), ToRestate::NotRunning));
        assert_eq!(kept.plugin().state, vec![1]);
    }

    #[test]
    fn a_helper_that_did_not_start_is_never_in_doubt_and_has_nothing_to_hand_over_before_another_song() {
        let mut kept = missing();
        kept.left_for_another_song();
        assert!(!kept.state_in_doubt());
        assert_eq!(kept.edits_seen(Look::BeforeAnotherSong), Edits { plugins: Vec::new(), reported_changed: false });
    }
}
