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
            lent @ Stage::Lent { .. } => {
                self.stage = lent;
                Err(still_busy())
            }
            not_started @ Stage::NotStarted(_) => {
                self.stage = not_started;
                Err(not_running())
            }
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

    pub fn hears(&self, look: Look) -> Hearing {
        match (look, &self.stage) {
            (_, Stage::Running { .. }) => Hearing::TheHelper,
            (Look::BeforeAnotherSong, Stage::Lent { restating: None, .. }) => Hearing::TheLoan,
            (_, Stage::Lent { .. } | Stage::NotStarted(_)) => Hearing::Nothing,
        }
    }

    pub fn edits_heard(&mut self, look: Look, heard: Vec<Edited>) -> Edits {
        match (look, &self.stage) {
            (_, Stage::Running { reported }) => {
                if self.state_in_doubt {
                    return no_edits();
                }
                let edits = drained(heard, &mut self.plugin, reported);
                self.controls_stale |= !edits.plugins.is_empty();
                edits
            }
            (Look::BeforeAnotherSong, Stage::Lent { reported, restating: None, .. }) => drained(heard, &mut self.plugin, reported),
            (_, Stage::Lent { .. } | Stage::NotStarted(_)) => no_edits(),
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
        if !self.told && self.is_down(stopped) {
            self.told = true;
            let news = match &self.stage {
                Stage::Running { .. } | Stage::Lent { .. } => News::Stopped,
                Stage::NotStarted(why) => News::NotStarted(why),
            };
            return Some((&self.plugin, news));
        }
        if self.contents == Contents::NotHeldAndTold || self.contents_held(contents_not_held) {
            return None;
        }
        self.contents = Contents::NotHeldAndTold;
        Some((&self.plugin, News::ContentsNotHeld))
    }
}

