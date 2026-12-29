use std::io;
use std::mem;

use saw_core::PluginRef;
use saw_plugin_host::{Edited, Parameter, Reply};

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage<R> {
    Running { reported: R },
    Lent { reported: R, ticket: u64, restating: Option<PluginRef> },
    NotStarted(NotStarted),
}

pub enum Answered {
    Nothing,
    Controls(io::Result<Vec<Parameter>>),
    Set(io::Result<Edited>),
    StateGivenBack(io::Result<Reply>),
    Restated(io::Result<Reply>),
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

#[derive(Debug)]
pub enum Taken {
    Nothing,
    Set(io::Result<ControlsSet>),
    Restated(Restating),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    ByTheWatcher,
    BeforeAnotherSong,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hearing {
    Nothing,
    TheHelper,
    TheLoan,
    TheLoanOnceItsStateIsGiven,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restate {
    NothingToGive,
    Lend,
    OnItsWay,
    Refused,
    NotRunning,
}

pub fn no_edits() -> Edits {
    Edits { plugins: Vec::new(), reported_changed: false }
}

pub fn not_running() -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, "the plugin is not running")
}

fn still_busy() -> io::Error {
    io::Error::new(io::ErrorKind::WouldBlock, "the plugin is still busy with an earlier request")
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

fn may_hold_a_change_unheard(window_opened: bool, running: bool) -> bool {
    window_opened && running
}

fn wants_its_state_given(heading_for: &PluginRef, wanted: &PluginRef, state_in_doubt: bool) -> bool {
    state_in_doubt || heading_for.state != wanted.state
}

pub fn hearing_once_back(answered: &Answered) -> Hearing {
    match answered {
        Answered::Set(Ok(_)) => Hearing::TheHelper,
        _ => Hearing::Nothing,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Contents {
    Held,
    NotHeld,
    NotHeldAndTold,
}

#[derive(Debug)]
pub struct HelperLife<R> {
    pub plugin: PluginRef,
    stage: Stage<R>,
    told: bool,
    contents: Contents,
    controls: Option<Vec<Parameter>>,
    controls_stale: bool,
    window_opened: bool,
    state_in_doubt: bool,
}

impl<R: Reported> HelperLife<R> {
    pub fn new(plugin: PluginRef, stage: Stage<R>) -> HelperLife<R> {
        HelperLife { plugin, stage, told: false, contents: Contents::Held, controls: None, controls_stale: true, window_opened: false, state_in_doubt: false }
    }

    pub fn lent(&mut self, ticket: u64, restating: Option<PluginRef>) -> io::Result<()> {
        match mem::replace(&mut self.stage, Stage::NotStarted(NotStarted::TookTooLong)) {
            Stage::Running { reported } => {
                self.stage = Stage::Lent { reported, ticket, restating };
                Ok(())
            }
            not_running => {
                self.stage = not_running;
                Err(self.why_not_lent())
            }
        }
    }

    pub fn why_not_lent(&self) -> io::Error {
        match self.stage {
            Stage::Lent { .. } => still_busy(),
            Stage::Running { .. } | Stage::NotStarted(_) => not_running(),
        }
    }

    pub fn lent_as(&self, ticket: u64) -> bool {
        matches!(&self.stage, Stage::Lent { ticket: lent_as, .. } if *lent_as == ticket)
    }

    pub fn heading_for(&self) -> &PluginRef {
        match &self.stage {
            Stage::Lent { restating: Some(wanted), .. } => wanted,
            _ => &self.plugin,
        }
    }

    pub fn opened_its_window(&mut self) {
        self.window_opened = true;
    }

    pub fn asks_its_window_closed(&self) -> bool {
        self.window_opened && matches!(self.stage, Stage::Running { .. })
    }

    pub fn window_close_asked(&mut self) {
        self.window_opened = false;
    }

    pub fn left_for_another_song(&mut self) {
        self.state_in_doubt = may_hold_a_change_unheard(self.window_opened, matches!(self.stage, Stage::Running { .. }));
    }

    pub fn state_in_doubt(&self) -> bool {
        self.state_in_doubt
    }

    pub fn asked_to_restate(&mut self, wanted: &PluginRef) -> Restate {
        if !wants_its_state_given(self.heading_for(), wanted, self.state_in_doubt) {
            return Restate::NothingToGive;
        }
        match &self.stage {
            Stage::Running { .. } => {
                self.state_in_doubt = false;
                Restate::Lend
            }
            Stage::Lent { restating: Some(_), .. } => Restate::OnItsWay,
            Stage::Lent { restating: None, .. } => Restate::Refused,
            Stage::NotStarted(_) => Restate::NotRunning,
        }
    }

    pub fn keeps_for_when_it_can_start(&mut self, wanted: &PluginRef) {
        if self.is_not_started() {
            self.plugin = wanted.clone();
        }
    }

    pub fn back(&mut self, ticket: u64, answered: Answered, heard: Vec<Edited>) -> Taken {
        let restating = match mem::replace(&mut self.stage, Stage::NotStarted(NotStarted::TookTooLong)) {
            Stage::Lent { reported, ticket: lent_as, restating } if lent_as == ticket => {
                self.stage = Stage::Running { reported };
                restating
            }
            not_lent_as_this => {
                self.stage = not_lent_as_this;
                return Taken::Nothing;
            }
        };
        self.taken(answered, restating, heard)
    }

    fn reports_as_before(&self, reply: io::Result<Reply>) -> Restating {
        let Stage::Running { reported } = &self.stage else { return Restating::NotRunning };
        let now = reply.ok().and_then(|reply| R::of_reply(&reply));
        if now.as_ref() == Some(reported) { Restating::Taken } else { Restating::Refused }
    }

    fn taken(&mut self, answered: Answered, restating: Option<PluginRef>, heard: Vec<Edited>) -> Taken {
        match answered {
            Answered::Nothing => Taken::Nothing,
            Answered::Controls(read) => {
                self.controls = read.ok();
                self.controls_stale = false;
                Taken::Nothing
            }
            Answered::Set(edited) => Taken::Set(edited.and_then(|set| self.controls_were_set(set, heard))),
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

    fn controls_were_set(&mut self, set: Edited, heard: Vec<Edited>) -> io::Result<ControlsSet> {
        let Stage::Running { reported } = &self.stage else { return Err(not_running()) };
        let mut edits = drained(heard, &mut self.plugin, reported);
        edits.reported_changed |= R::of_edit(&set) != *reported;
        self.plugin.state = set.state;
        self.controls_stale = true;
        Ok(ControlsSet { edits, set: self.plugin.clone() })
    }

    pub fn is_running(&self) -> bool {
        matches!(self.stage, Stage::Running { .. })
    }

    pub fn is_lent(&self) -> bool {
        matches!(self.stage, Stage::Lent { .. })
    }

    pub fn is_not_started(&self) -> bool {
        matches!(self.stage, Stage::NotStarted(_))
    }

    pub fn took_too_long(&self) -> bool {
        matches!(self.stage, Stage::NotStarted(NotStarted::TookTooLong))
    }

    pub fn is_down(&self, stopped: bool) -> bool {
        match &self.stage {
            Stage::Running { .. } => stopped,
            Stage::Lent { .. } => false,
            Stage::NotStarted(_) => true,
        }
    }

    pub fn reads_signs(&self, stopped: bool) -> bool {
        !self.is_down(stopped)
    }

    pub fn tells_of_a_stop(&self, stopped: bool) -> bool {
        !self.told && self.is_down(stopped)
    }

    pub fn asks_of_its_contents(&self, stopped: bool) -> bool {
        !self.tells_of_a_stop(stopped) && self.contents != Contents::NotHeldAndTold
    }

    pub fn hears(&self, look: Look) -> Hearing {
        match (look, &self.stage) {
            (_, Stage::Running { .. }) => Hearing::TheHelper,
            (Look::BeforeAnotherSong, Stage::Lent { restating: None, .. }) => Hearing::TheLoan,
            (Look::BeforeAnotherSong, Stage::Lent { restating: Some(_), .. }) => Hearing::TheLoanOnceItsStateIsGiven,
            (Look::ByTheWatcher, Stage::Lent { .. }) | (_, Stage::NotStarted(_)) => Hearing::Nothing,
        }
    }

    pub fn edits_heard(&mut self, look: Look, heard: Vec<Edited>) -> Edits {
        match (look, &mut self.stage) {
            (_, Stage::Running { reported }) => {
                if self.state_in_doubt {
                    return no_edits();
                }
                let edits = drained(heard, &mut self.plugin, reported);
                self.controls_stale |= !edits.plugins.is_empty();
                edits
            }
            (Look::BeforeAnotherSong, Stage::Lent { reported, restating: None, .. }) => drained(heard, &mut self.plugin, reported),
            (Look::BeforeAnotherSong, Stage::Lent { reported, restating: Some(heading_for), .. }) => drained(heard, heading_for, reported),
            (Look::ByTheWatcher, Stage::Lent { .. }) | (_, Stage::NotStarted(_)) => no_edits(),
        }
    }

    pub fn wants_reading(&mut self, stopped: bool, relisted: bool) -> bool {
        if self.is_down(stopped) || !self.is_running() {
            return false;
        }
        self.controls_stale |= relisted;
        self.controls_stale
    }

    pub fn controls_known(&mut self, stopped: bool) -> Option<Vec<Parameter>> {
        if self.is_down(stopped) {
            self.controls = None;
        }
        self.controls.clone()
    }

    pub fn wants_a_restart(&mut self, stopped: bool, contents_not_held: bool) -> bool {
        self.is_down(stopped) || !self.contents_held(contents_not_held)
    }

    fn contents_held(&mut self, now_not_held: bool) -> bool {
        if now_not_held && self.is_running() && self.contents == Contents::Held {
            self.contents = Contents::NotHeld;
        }
        self.contents == Contents::Held
    }

    pub fn untold(&mut self, stopped: bool, contents_not_held: bool) -> Option<(&PluginRef, News<'_>)> {
        if self.tells_of_a_stop(stopped) {
            self.told = true;
            let news = match &self.stage {
                Stage::Running { .. } | Stage::Lent { .. } => News::Stopped,
                Stage::NotStarted(why) => News::NotStarted(why),
            };
            return Some((&self.plugin, news));
        }
        if !self.asks_of_its_contents(stopped) || self.contents_held(contents_not_held) {
            return None;
        }
        self.contents = Contents::NotHeldAndTold;
        Some((&self.plugin, News::ContentsNotHeld))
    }
}

#[cfg(test)]
mod a_turn_lands_on_its_own_song;

#[cfg(test)]
mod tests {
    use std::io;

    use saw_core::PluginRef;
    use saw_plugin_host::{Edited, Parameter, Reply};

    use super::{Answered, ControlsSet, Edits, HelperLife, Hearing, Latency, Look, News, NotStarted, Restate, Restating, Stage, Taken, hearing_once_back, wants_its_state_given};

    const LATENCY: Latency = 64;

    fn quieter(state: u8) -> PluginRef {
        PluginRef { id: "fake:quieter".to_string(), state: vec![state] }
    }

    fn edited(state: u8, latency_frames: u32) -> Edited {
        Edited { state: vec![state], latency_frames, tail_frames: 0 }
    }

    fn report(latency_frames: u32) -> io::Result<Reply> {
        Ok(Reply::Report { latency_frames, tail_frames: 0 })
    }

    fn running() -> HelperLife<Latency> {
        HelperLife::new(quieter(1), Stage::Running { reported: LATENCY })
    }

    fn lent(ticket: u64) -> HelperLife<Latency> {
        let mut life = running();
        assert!(life.lent(ticket, None).is_ok());
        life
    }

    fn a_knob() -> Parameter {
        Parameter { id: 1, name: "Gain".to_string(), value: 0.5, least: 0.0, most: 1.0, unit: String::new(), writable: true, logarithmic: false, can_ramp: false, value_names: Vec::new() }
    }

    fn states(edits: &Edits) -> Vec<Vec<u8>> {
        edits.plugins.iter().map(|plugin| plugin.state.clone()).collect()
    }

    #[test]
    fn a_running_helper_is_lent_once_and_a_second_loan_finds_it_busy() {
        let mut life = lent(7);
        assert!(life.is_lent());
        assert!(life.lent_as(7));
        assert!(!life.lent_as(8));
        assert_eq!(life.lent(8, None).map_err(|error| error.kind()), Err(io::ErrorKind::WouldBlock));
        assert!(life.lent_as(7));
    }

    #[test]
    fn a_helper_that_did_not_start_is_never_lent() {
        let mut life = HelperLife::<Latency>::new(quieter(1), Stage::NotStarted(NotStarted::TookTooLong));
        assert_eq!(life.lent(1, None).map_err(|error| error.kind()), Err(io::ErrorKind::NotFound));
        assert!(life.is_not_started());
    }

    #[test]
    fn a_lent_helper_reads_as_up_and_the_watcher_hears_nothing_from_it() {
        let mut life = lent(1);
        assert!(!life.is_down(true));
        assert_eq!(life.hears(Look::ByTheWatcher), Hearing::Nothing);
        assert_eq!(life.edits_heard(Look::ByTheWatcher, vec![edited(2, LATENCY)]), Edits { plugins: Vec::new(), reported_changed: false });
        assert!(!life.wants_reading(false, true));
        assert_eq!(life.plugin, quieter(1));
    }

    #[test]
    fn before_another_song_a_loan_is_heard_through_its_channel_and_one_heading_for_a_state_once_that_state_is_given() {
        let mut life = lent(1);
        assert_eq!(life.hears(Look::BeforeAnotherSong), Hearing::TheLoan);
        let edits = life.edits_heard(Look::BeforeAnotherSong, vec![edited(2, LATENCY), edited(3, LATENCY + 1)]);
        assert_eq!(states(&edits), vec![vec![2], vec![3]]);
        assert!(edits.reported_changed);
        assert_eq!(life.plugin, quieter(3));

        let mut restating = running();
        assert!(restating.lent(2, Some(quieter(9))).is_ok());
        assert_eq!(restating.hears(Look::BeforeAnotherSong), Hearing::TheLoanOnceItsStateIsGiven);
        assert_eq!(restating.hears(Look::ByTheWatcher), Hearing::Nothing);
        let edits = restating.edits_heard(Look::BeforeAnotherSong, vec![edited(10, LATENCY)]);
        assert_eq!(states(&edits), vec![vec![10]]);
        assert_eq!(restating.plugin, quieter(1));
        assert_eq!(restating.heading_for(), &quieter(10));
    }

    #[test]
    fn a_turn_heard_from_a_restate_before_another_song_is_kept_when_the_state_is_taken() {
        let mut life = running();
        assert!(life.lent(1, Some(quieter(2))).is_ok());
        let _taken_into_the_song_being_left = life.edits_heard(Look::BeforeAnotherSong, vec![edited(5, LATENCY)]);
        assert!(matches!(life.back(1, Answered::Restated(report(LATENCY)), Vec::new()), Taken::Restated(Restating::Taken)));
        assert_eq!(life.plugin, quieter(5));
    }

    #[test]
    fn the_watcher_takes_each_edit_of_a_running_helper_and_its_controls_go_stale() {
        let mut life = running();
        assert_eq!(life.hears(Look::ByTheWatcher), Hearing::TheHelper);
        assert!(life.lent(1, None).is_ok());
        assert!(matches!(life.back(1, Answered::Controls(Ok(vec![a_knob()])), Vec::new()), Taken::Nothing));
        assert!(!life.wants_reading(false, false));

        let edits = life.edits_heard(Look::ByTheWatcher, vec![edited(4, LATENCY)]);
        assert_eq!(edits, Edits { plugins: vec![quieter(4)], reported_changed: false });
        assert_eq!(life.plugin, quieter(4));
        assert!(life.wants_reading(false, false));
    }

    #[test]
    fn a_loan_given_back_with_a_ticket_it_was_not_lent_as_changes_nothing() {
        let mut life = lent(3);
        assert!(matches!(life.back(4, Answered::Restated(report(LATENCY)), Vec::new()), Taken::Nothing));
        assert!(life.lent_as(3));
        assert_eq!(life.plugin, quieter(1));

        let mut not_lent = running();
        assert!(matches!(not_lent.back(3, Answered::Set(Ok(edited(5, LATENCY))), vec![edited(6, LATENCY)]), Taken::Nothing));
        assert!(not_lent.is_running());
        assert_eq!(not_lent.plugin, quieter(1));
    }

    #[test]
    fn controls_read_on_loan_are_known_until_the_helper_stops_and_relisting_asks_for_them_again() {
        let mut life = lent(1);
        let _taken = life.back(1, Answered::Controls(Ok(vec![a_knob()])), Vec::new());
        assert_eq!(life.controls_known(false), Some(vec![a_knob()]));
        assert!(!life.wants_reading(false, false));
        assert!(life.wants_reading(false, true));
        assert!(!life.wants_reading(true, true));
        assert_eq!(life.controls_known(true), None);
    }

    #[test]
    fn a_set_takes_the_edits_heard_before_it_then_the_set_itself() {
        assert_eq!(hearing_once_back(&Answered::Set(Ok(edited(5, LATENCY)))), Hearing::TheHelper);
        let mut life = lent(1);
        let Taken::Set(Ok(set)) = life.back(1, Answered::Set(Ok(edited(5, LATENCY + 1))), vec![edited(4, LATENCY)]) else { panic!("the set was not taken") };
        assert_eq!(set, ControlsSet { edits: Edits { plugins: vec![quieter(4)], reported_changed: true }, set: quieter(5) });
        assert_eq!(life.plugin, quieter(5));
        assert!(life.is_running());
    }

    #[test]
    fn a_set_refused_hears_nothing_and_leaves_the_plugin_as_it_was() {
        let refused = Answered::Set(Err(io::Error::other("the plugin refused")));
        assert_eq!(hearing_once_back(&refused), Hearing::Nothing);
        assert_eq!(hearing_once_back(&Answered::Nothing), Hearing::Nothing);
        let mut life = lent(1);
        assert!(matches!(life.back(1, refused, Vec::new()), Taken::Set(Err(_))));
        assert_eq!(life.plugin, quieter(1));
    }

    #[test]
    fn a_restate_that_reports_as_before_is_taken_and_the_plugin_becomes_the_state_it_headed_for() {
        let mut life = running();
        assert_eq!(life.asked_to_restate(&quieter(2)), Restate::Lend);
        assert!(life.lent(1, Some(quieter(2))).is_ok());
        assert_eq!(life.heading_for(), &quieter(2));
        assert_eq!(life.asked_to_restate(&quieter(2)), Restate::NothingToGive);
        assert_eq!(life.asked_to_restate(&quieter(3)), Restate::OnItsWay);
        assert!(matches!(life.back(1, Answered::Restated(report(LATENCY)), Vec::new()), Taken::Restated(Restating::Taken)));
        assert_eq!(life.plugin, quieter(2));
        assert!(life.wants_reading(false, false));
    }

    #[test]
    fn a_restate_whose_report_changed_or_failed_is_refused_and_the_plugin_stays() {
        for reply in [report(LATENCY + 1), Err(io::Error::other("no answer"))] {
            let mut life = running();
            assert!(life.lent(1, Some(quieter(2))).is_ok());
            assert!(matches!(life.back(1, Answered::Restated(reply), Vec::new()), Taken::Restated(Restating::Refused)));
            assert_eq!(life.plugin, quieter(1));
        }
    }

    #[test]
    fn a_state_given_back_after_a_curve_keeps_the_plugin_and_says_whether_it_reports_as_before() {
        let mut life = lent(1);
        assert!(matches!(life.back(1, Answered::StateGivenBack(report(LATENCY)), Vec::new()), Taken::Restated(Restating::Taken)));
        assert_eq!(life.plugin, quieter(1));
        assert!(life.lent(2, None).is_ok());
        assert!(matches!(life.back(2, Answered::StateGivenBack(report(LATENCY + 1)), Vec::new()), Taken::Restated(Restating::Refused)));
    }

    #[test]
    fn only_a_helper_that_did_not_start_keeps_a_state_for_when_it_can_start() {
        let mut not_started = HelperLife::<Latency>::new(quieter(1), Stage::NotStarted(NotStarted::TookTooLong));
        not_started.keeps_for_when_it_can_start(&quieter(2));
        assert_eq!(not_started.plugin, quieter(2));

        let mut life = running();
        life.keeps_for_when_it_can_start(&quieter(2));
        assert_eq!(life.plugin, quieter(1));
    }

    #[test]
    fn a_helper_out_on_loan_for_something_else_refuses_a_restate_and_one_not_started_is_not_running() {
        assert_eq!(lent(1).asked_to_restate(&quieter(2)), Restate::Refused);
        assert_eq!(HelperLife::<Latency>::new(quieter(1), Stage::NotStarted(NotStarted::TookTooLong)).asked_to_restate(&quieter(2)), Restate::NotRunning);
        assert_eq!(running().asked_to_restate(&quieter(1)), Restate::NothingToGive);
    }

    #[test]
    fn a_kept_plugin_is_given_the_songs_state_when_it_differs_or_when_its_window_may_hold_a_change_unheard() {
        assert!(!wants_its_state_given(&quieter(1), &quieter(1), false));
        assert!(wants_its_state_given(&quieter(1), &quieter(2), false));
        assert!(wants_its_state_given(&quieter(1), &quieter(1), true));
    }

    #[test]
    fn a_window_opened_is_asked_closed_only_while_its_helper_is_here() {
        let mut life = lent(1);
        life.opened_its_window();
        assert!(!life.asks_its_window_closed());
        let _back = life.back(1, Answered::Nothing, Vec::new());
        assert!(life.asks_its_window_closed());
        life.window_close_asked();
        assert!(!life.asks_its_window_closed());
        assert!(!running().asks_its_window_closed());
    }

    #[test]
    fn leaving_a_song_with_the_window_open_puts_the_state_in_doubt_until_it_is_lent_asked_to_restate() {
        let mut life = running();
        life.opened_its_window();
        life.left_for_another_song();
        assert!(life.state_in_doubt());
        assert_eq!(life.edits_heard(Look::ByTheWatcher, vec![edited(5, LATENCY)]), Edits { plugins: Vec::new(), reported_changed: false });
        assert_eq!(life.edits_heard(Look::BeforeAnotherSong, vec![edited(5, LATENCY)]), Edits { plugins: Vec::new(), reported_changed: false });
        assert_eq!(life.plugin, quieter(1));
        assert_eq!(life.asked_to_restate(&quieter(1)), Restate::Lend);
        assert!(!life.state_in_doubt());
    }

    #[test]
    fn leaving_a_song_is_no_doubt_when_the_window_was_never_opened_or_the_helper_is_out_on_loan() {
        let mut never_opened = running();
        never_opened.left_for_another_song();
        assert!(!never_opened.state_in_doubt());

        let mut on_loan = lent(1);
        on_loan.opened_its_window();
        on_loan.left_for_another_song();
        assert!(!on_loan.state_in_doubt());
    }

    #[test]
    fn a_running_helper_that_stopped_is_down_told_of_once_and_wants_a_restart() {
        let mut life = running();
        assert!(!life.is_down(false));
        assert!(life.is_down(true));
        assert!(life.wants_a_restart(true, false));
        assert_eq!(life.untold(true, false), Some((&quieter(1), News::Stopped)));
        assert_eq!(life.untold(true, false), None);
    }

    #[test]
    fn contents_not_held_are_told_of_once_and_keep_asking_for_a_restart() {
        let mut life = running();
        assert!(!life.wants_a_restart(false, false));
        assert!(life.wants_a_restart(false, true));
        assert!(life.wants_a_restart(false, false));
        assert_eq!(life.untold(false, false), Some((&quieter(1), News::ContentsNotHeld)));
        assert_eq!(life.untold(false, true), None);
        assert!(life.wants_a_restart(false, false));
    }

    #[test]
    fn the_process_is_asked_of_its_signs_only_while_it_is_up_and_of_its_contents_only_when_no_stop_is_to_be_told() {
        let mut life = running();
        assert!(life.reads_signs(false));
        assert!(!life.reads_signs(true));
        assert!(lent(1).reads_signs(true));
        assert!(life.tells_of_a_stop(true));
        assert!(!life.asks_of_its_contents(true));
        assert!(life.asks_of_its_contents(false));
        let _stop_told = life.untold(true, false);
        assert!(life.asks_of_its_contents(true));
    }

    #[test]
    fn contents_not_held_by_a_helper_that_then_stopped_are_told_after_the_stop() {
        let mut life = running();
        assert_eq!(life.untold(true, false), Some((&quieter(1), News::Stopped)));
        assert_eq!(life.untold(true, true), Some((&quieter(1), News::ContentsNotHeld)));
        assert!(!life.asks_of_its_contents(true));
        assert_eq!(life.untold(true, true), None);
    }

    #[test]
    fn a_contents_sign_counts_only_while_the_helper_is_here() {
        let mut life = lent(1);
        assert!(!life.wants_a_restart(false, true));
        assert_eq!(life.untold(false, true), None);
    }
}
