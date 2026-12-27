use std::io;
use std::mem;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use saw_core::PluginRef;
use saw_plugin_host::link::{Asked, EditsHeard, Helper};
use saw_plugin_host::{Edited, Parameter, Pressed, Reply, Request, Setting};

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
    Lent { reported: R, ticket: u64, restating: Option<PluginRef>, edits: EditsHeard },
    NotStarted(NotStarted),
}

static LENT: AtomicU64 = AtomicU64::new(0);

pub struct Lent {
    helper: Helper,
    ticket: u64,
}

pub enum Answered {
    Nothing,
    Controls(io::Result<Vec<Parameter>>),
    Set(io::Result<Edited>),
    StateGivenBack(io::Result<Reply>),
    Restated(io::Result<Reply>),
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

pub enum Taken {
    Nothing,
    Set(io::Result<ControlsSet>),
    Restated(Restating),
}

fn still_busy() -> io::Error {
    io::Error::new(io::ErrorKind::WouldBlock, "the plugin is still busy with an earlier request")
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
    ContentsNotHeld,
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

pub fn no_edits() -> Edits {
    Edits { plugins: Vec::new(), reported_changed: false }
}

pub fn not_running() -> io::Error {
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

fn drained<R: Reported>(heard: Vec<Edited>, plugin: &mut PluginRef, reported: &R) -> Edits {
    let mut edits = no_edits();
    for edited in heard {
        taken(plugin, reported, edited, &mut edits);
    }
    edits
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    ByTheWatcher,
    BeforeAnotherSong,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Contents {
    Held,
    NotHeld,
    NotHeldAndTold,
}

pub struct KeptHelper<R> {
    pub plugin: PluginRef,
    helping: Helping<R>,
    told: bool,
    contents: Contents,
    controls: Option<Vec<Parameter>>,
    controls_stale: bool,
    window_opened: bool,
    state_in_doubt: bool,
}

fn may_hold_a_change_unheard(window_opened: bool, running: bool) -> bool {
    window_opened && running
}

fn wants_its_state_given(heading_for: &PluginRef, wanted: &PluginRef, state_in_doubt: bool) -> bool {
    state_in_doubt || heading_for.state != wanted.state
}

impl<R: Reported> KeptHelper<R> {
    pub fn new(plugin: PluginRef, helping: Helping<R>) -> KeptHelper<R> {
        KeptHelper { plugin, helping, told: false, contents: Contents::Held, controls: None, controls_stale: true, window_opened: false, state_in_doubt: false }
    }

    pub fn running(&mut self) -> Option<&mut Helper> {
        match &mut self.helping {
            Helping::Running { helper, .. } => Some(helper),
            Helping::Lent { .. } | Helping::NotStarted(_) => None,
        }
    }

    pub fn lend(&mut self) -> io::Result<Lent> {
        self.lent_heading_for(None)
    }

    fn lent_heading_for(&mut self, restating: Option<PluginRef>) -> io::Result<Lent> {
        match mem::replace(&mut self.helping, Helping::NotStarted(NotStarted::TookTooLong)) {
            Helping::Running { helper, reported } => {
                let ticket = LENT.fetch_add(1, Ordering::Relaxed);
                self.helping = Helping::Lent { reported, ticket, restating, edits: helper.edits_heard() };
                Ok(Lent { helper, ticket })
            }
            lent @ Helping::Lent { .. } => {
                self.helping = lent;
                Err(still_busy())
            }
            not_started @ Helping::NotStarted(_) => {
                self.helping = not_started;
                Err(not_running())
            }
        }
    }

    pub fn lent_as(&self, lent: &Lent) -> bool {
        matches!(&self.helping, Helping::Lent { ticket, .. } if *ticket == lent.ticket)
    }

    pub fn heading_for(&self) -> &PluginRef {
        match &self.helping {
            Helping::Lent { restating: Some(wanted), .. } => wanted,
            _ => &self.plugin,
        }
    }

    pub fn lent_to_open_its_window(&mut self) -> io::Result<Lent> {
        let lent = self.lend()?;
        self.window_opened = true;
        Ok(lent)
    }

    pub fn window_closed(&mut self) {
        let Helping::Running { helper, .. } = &mut self.helping else { return };
        if !self.window_opened {
            return;
        }
        if let Ok(asked) = helper.ask(&Request::CloseWindow) {
            self.window_opened = false;
            let _its_answer_is_owed_and_waited_for_by_no_one = helper.answered_by(asked, Instant::now());
        }
    }

    pub fn left_for_another_song(&mut self) {
        self.state_in_doubt = may_hold_a_change_unheard(self.window_opened, matches!(self.helping, Helping::Running { .. }));
    }

    pub fn state_in_doubt(&self) -> bool {
        self.state_in_doubt
    }

    pub fn lent_to_restate(&mut self, wanted: &PluginRef) -> ToRestate {
        if !wants_its_state_given(self.heading_for(), wanted, self.state_in_doubt) {
            return ToRestate::NothingToGive;
        }
        match &self.helping {
            Helping::Running { .. } => {
                self.state_in_doubt = false;
                self.lent_heading_for(Some(wanted.clone())).map_or(ToRestate::Refused, |lent| ToRestate::Lent(StateToGive { lent, state: wanted.state.clone() }))
            }
            Helping::Lent { restating: Some(_), .. } => ToRestate::OnItsWay,
            Helping::Lent { restating: None, .. } => ToRestate::Refused,
            Helping::NotStarted(_) => ToRestate::NotRunning,
        }
    }

    pub fn back(&mut self, lent: Lent, answered: Answered) -> Taken {
        let restating = match mem::replace(&mut self.helping, Helping::NotStarted(NotStarted::TookTooLong)) {
            Helping::Lent { reported, ticket, restating, .. } if ticket == lent.ticket => {
                self.helping = Helping::Running { helper: lent.helper, reported };
                restating
            }
            not_lent_as_this => {
                self.helping = not_lent_as_this;
                return Taken::Nothing;
            }
        };
        self.taken(answered, restating)
    }

    fn reports_as_before(&self, reply: io::Result<Reply>) -> Restating {
        let Helping::Running { reported, .. } = &self.helping else { return Restating::NotRunning };
        let now = reply.ok().and_then(|reply| R::of_reply(&reply));
        if now.as_ref() == Some(reported) { Restating::Taken } else { Restating::Refused }
    }

    fn taken(&mut self, answered: Answered, restating: Option<PluginRef>) -> Taken {
        match answered {
            Answered::Nothing => Taken::Nothing,
            Answered::Controls(read) => {
                self.controls = read.ok();
                self.controls_stale = false;
                Taken::Nothing
            }
            Answered::Set(edited) => Taken::Set(edited.and_then(|set| self.controls_were_set(set))),
            Answered::StateGivenBack(reply) => {
                self.controls_stale = true;
                Taken::Restated(self.reports_as_before(reply))
            }
            Answered::Restated(reply) => {
                self.controls_stale = true;
                let restating_now = self.reports_as_before(reply);
                if let (Restating::Taken, Some(wanted)) = (restating_now, restating) {
                    self.plugin = wanted;
                }
                Taken::Restated(restating_now)
            }
        }
    }

    fn controls_were_set(&mut self, set: Edited) -> io::Result<ControlsSet> {
        let Helping::Running { helper, reported } = &mut self.helping else { return Err(not_running()) };
        let mut edits = drained(helper.edits(), &mut self.plugin, reported);
        edits.reported_changed |= R::of_edit(&set) != *reported;
        self.plugin.state = set.state;
        self.controls_stale = true;
        Ok(ControlsSet { edits, set: self.plugin.clone() })
    }

    pub fn is_lent(&self) -> bool {
        matches!(self.helping, Helping::Lent { .. })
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
            Helping::Lent { .. } => false,
            Helping::NotStarted(_) => true,
        }
    }

    pub fn keys(&mut self) -> Vec<Pressed> {
        self.running().map(Helper::keys).unwrap_or_default()
    }

    pub fn knobs_grabbed(&mut self) -> Vec<u32> {
        self.running().map(Helper::knobs_grabbed).unwrap_or_default()
    }

    fn edits(&mut self) -> Edits {
        let Helping::Running { helper, reported } = &mut self.helping else { return no_edits() };
        let heard = helper.edits();
        if self.state_in_doubt {
            return no_edits();
        }
        let edits = drained(heard, &mut self.plugin, reported);
        self.controls_stale |= !edits.plugins.is_empty();
        edits
    }

    pub fn edits_seen(&mut self, look: Look) -> Edits {
        match look {
            Look::ByTheWatcher => self.edits(),
            Look::BeforeAnotherSong => self.edits_before_another_song(),
        }
    }

    fn edits_before_another_song(&mut self) -> Edits {
        match &mut self.helping {
            Helping::Lent { reported, restating: None, edits, .. } => drained(edits.taken(), &mut self.plugin, reported),
            Helping::Running { .. } => self.edits(),
            Helping::Lent { restating: Some(_), .. } | Helping::NotStarted(_) => no_edits(),
        }
    }

    pub fn wants_reading(&mut self) -> bool {
        if self.is_down() {
            return false;
        }
        let Some(helper) = self.running() else { return false };
        let relisted = helper.controls_changed();
        self.controls_stale |= relisted;
        self.controls_stale
    }

    pub fn controls_known(&mut self) -> Option<Vec<Parameter>> {
        if self.is_down() {
            self.controls = None;
        }
        self.controls.clone()
    }

    pub fn controls(&mut self) -> io::Result<Vec<Parameter>> {
        let helper = self.running().ok_or_else(not_running)?;
        asked_within(helper, &Request::Controls, CONTROLS_ANSWERED_WITHIN, controls_of)
    }

    pub fn wants_a_restart(&mut self) -> bool {
        self.is_down() || !self.contents_held()
    }

    fn contents_held(&mut self) -> bool {
        let now_not_held = self.running().is_some_and(Helper::contents_not_held);
        if now_not_held && self.contents == Contents::Held {
            self.contents = Contents::NotHeld;
        }
        self.contents == Contents::Held
    }

    pub fn untold(&mut self) -> Option<(&PluginRef, News<'_>)> {
        if !self.told && self.is_down() {
            self.told = true;
            let news = match &self.helping {
                Helping::Running { .. } | Helping::Lent { .. } => News::Stopped,
                Helping::NotStarted(why) => News::NotStarted(why),
            };
            return Some((&self.plugin, news));
        }
        if self.contents == Contents::NotHeldAndTold || self.contents_held() {
            return None;
        }
        self.contents = Contents::NotHeldAndTold;
        Some((&self.plugin, News::ContentsNotHeld))
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use saw_core::PluginRef;

    use super::{Edits, Helping, KeptHelper, Latency, Look, News, NotStarted, ToRestate, wants_its_state_given};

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
        assert!(matches!(kept.lent_to_restate(&quieter(2)), ToRestate::NotRunning));
        assert_eq!(kept.plugin.state, vec![1]);
    }

    #[test]
    fn a_kept_plugin_is_given_the_songs_state_when_it_differs_or_when_its_window_may_hold_a_change_unheard() {
        assert!(!wants_its_state_given(&quieter(1), &quieter(1), false));
        assert!(wants_its_state_given(&quieter(1), &quieter(2), false));
        assert!(wants_its_state_given(&quieter(1), &quieter(1), true));
    }

    #[test]
    fn a_helper_that_did_not_start_is_never_in_doubt_and_has_nothing_to_hand_over_before_another_song() {
        let mut kept = missing();
        kept.left_for_another_song();
        assert!(!kept.state_in_doubt());
        assert_eq!(kept.edits_seen(Look::BeforeAnotherSong), Edits { plugins: Vec::new(), reported_changed: false });
    }
}
