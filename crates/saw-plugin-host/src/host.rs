use std::sync::atomic::AtomicU32;
use std::sync::atomic::Ordering::{Acquire, Release};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::holding::{Holding, HoldingAct};
use crate::host_time::Transport;
use crate::keys::Pressed;
use crate::plugin::{Alongside, BlockTooLong, Frame, NoteAt, Parameter, Plugin, Refused, Setup, TurnAt};
use crate::settings::{Setting, checked, settable_only};
use crate::steps::{Edit, QUIET_CLOSES_A_STEP, Steps};

const FORMAT_SEPARATOR: char = ':';

pub type Load = fn(name: &str, setup: Setup) -> Result<Box<dyn Plugin>, Refused>;
pub type Pump = fn() -> Vec<Pressed>;

#[derive(Clone, Copy)]
pub struct Format {
    pub prefix: &'static str,
    pub load: Load,
    pub pump: Pump,
}

pub fn no_pump() -> Vec<Pressed> {
    Vec::new()
}

#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    Load { id: String },
    GetState,
    SetState { state: Vec<u8> },
    Reset,
    Report,
    OpenWindow { title: String },
    CloseWindow,
    Settle,
    Controls,
    SetControls { settings: Vec<Setting> },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    Loaded,
    State {
        state: Vec<u8>,
    },
    StateSet,
    Reset,
    Report {
        latency_frames: u32,
        tail_frames: u32,
    },
    WindowOpened,
    WindowClosed,
    Settled,
    Controls {
        controls: Vec<Parameter>,
    },
    ControlsSet {
        edited: Edited,
    },
    Refused {
        reason: String,
    },
}

impl From<Refused> for Reply {
    fn from(Refused(reason): Refused) -> Reply {
        Reply::Refused { reason }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edited {
    pub state: Vec<u8>,
    pub latency_frames: u32,
    pub tail_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unasked {
    Edited(Edited),
    Pressed(Pressed),
    Grabbed { control: u32 },
    Relisted,
    ContentsNotHeld,
}

type Held = Arc<Mutex<Option<Box<dyn Plugin>>>>;

#[derive(Clone)]
pub struct Renderer {
    plugin: Held,
    most_frames_a_block: usize,
    runs_turned: Arc<AtomicU32>,
}

pub struct Host {
    formats: Vec<Format>,
    setup: Setup,
    renderer: Renderer,
    alongside: Option<Box<dyn Alongside>>,
    steps: Steps,
    known: Vec<u8>,
    known_after_runs_turned: u32,
    runs_turned_seen: u32,
    runs_turned_last_changed: Option<Instant>,
    window_opened: bool,
    holding: Holding,
    edited: Vec<Edited>,
    relisted: bool,
    grabbed: Vec<u32>,
    contents_not_held: bool,
}

fn held(plugin: &Held) -> MutexGuard<'_, Option<Box<dyn Plugin>>> {
    plugin.lock().unwrap_or_else(PoisonError::into_inner)
}

fn no_plugin_loaded() -> Refused {
    Refused("no plugin is loaded".to_string())
}

fn format_and_name<'id>(formats: &[Format], id: &'id str) -> Result<(Format, &'id str), Refused> {
    let (prefix, name) = id
        .split_once(FORMAT_SEPARATOR)
        .ok_or_else(|| Refused(format!("{id:?} names no plugin format before a colon")))?;
    let format = formats
        .iter()
        .find(|format| format.prefix == prefix)
        .ok_or_else(|| Refused(format!("this host has no plugin format {prefix:?}")))?;
    Ok((*format, name))
}

fn some_already_turned(Refused(reason): Refused, turned: usize) -> Refused {
    match turned {
        0 => Refused(reason),
        _ => Refused(format!("{reason}, after {turned} of the controls before it were set")),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HeardFrom {
    AnEdit,
    NoOne,
}

fn makes_a_step(window_opened: bool, turned: bool, heard: HeardFrom) -> bool {
    window_opened && !(turned && heard == HeardFrom::NoOne)
}

fn catches_up_with_its_turns(turned_since_known: bool, turns_quiet_for: Duration, a_step_is_open: bool) -> bool {
    turned_since_known && turns_quiet_for >= QUIET_CLOSES_A_STEP && !a_step_is_open
}

struct Run<'a> {
    now: Option<Transport>,
    turns: &'a [TurnAt],
    notes: &'a [NoteAt],
}

impl Run<'_> {
    fn played_by(&self, plugin: &mut dyn Plugin, audio: &mut [Frame]) {
        if let Some(now) = self.now {
            plugin.told(now);
        }
        if !self.turns.is_empty() {
            plugin.schedule(self.turns);
        }
        plugin.render(self.notes, audio);
    }
}

struct UnderTheRenderLock(Renderer);

impl Alongside for UnderTheRenderLock {
    fn state(&self) -> Result<Vec<u8>, Refused> {
        self.0.with_plugin(|plugin| plugin.state())?
    }

    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused> {
        self.0.with_plugin(|plugin| plugin.set_state(state))?
    }

    fn open_window(&mut self, title: &str) -> Result<(), Refused> {
        self.0.with_plugin(|plugin| plugin.open_window(title))?
    }

    fn close_window(&mut self) {
        let _a_plugin_gone_has_no_window_to_close = self.0.with_plugin(|plugin| plugin.close_window());
    }

    fn edits(&mut self) -> Vec<Edit> {
        self.0.with_plugin(|plugin| plugin.edits()).unwrap_or_default()
    }

    fn controls(&self) -> Vec<Parameter> {
        self.0.with_plugin(|plugin| plugin.parameters()).unwrap_or_default()
    }

    fn turn_control(&mut self, id: u32, value: f32) -> Result<(), Refused> {
        self.0.with_plugin(|plugin| plugin.turn_parameter(id, value))?
    }
}

impl Renderer {
    pub fn render(&self, notes: &[NoteAt], audio: &mut [Frame]) -> Result<(), BlockTooLong> {
        self.rendered(Run { now: None, turns: &[], notes }, audio)
    }

    pub fn render_at(&self, now: Transport, notes: &[NoteAt], audio: &mut [Frame]) -> Result<(), BlockTooLong> {
        self.rendered(Run { now: Some(now), turns: &[], notes }, audio)
    }

    pub fn render_turning(&self, now: Option<Transport>, turns: &[TurnAt], notes: &[NoteAt], audio: &mut [Frame]) -> Result<(), BlockTooLong> {
        self.rendered(Run { now, turns, notes }, audio)
    }

    fn runs_turned(&self) -> u32 {
        self.runs_turned.load(Acquire)
    }

    fn rendered(&self, run: Run<'_>, audio: &mut [Frame]) -> Result<(), BlockTooLong> {
        let most = self.most_frames_a_block;
        if audio.len() > most {
            audio.fill(Frame::SILENCE);
            return Err(BlockTooLong { frames: audio.len(), most });
        }
        if !run.turns.is_empty() {
            self.runs_turned.fetch_add(1, Release);
        }
        match held(&self.plugin).as_mut() {
            Some(plugin) => run.played_by(plugin.as_mut(), audio),
            None => audio.fill(Frame::SILENCE),
        }
        Ok(())
    }

    pub fn reset(&self) {
        if let Some(plugin) = held(&self.plugin).as_mut() {
            plugin.reset();
        }
    }

    fn with_plugin<T>(&self, work: impl FnOnce(&mut dyn Plugin) -> T) -> Result<T, Refused> {
        let mut plugin = held(&self.plugin);
        let plugin = plugin.as_mut().ok_or_else(no_plugin_loaded)?;
        Ok(work(plugin.as_mut()))
    }

    fn replaced_by(&self, plugin: Box<dyn Plugin>) -> Option<Box<dyn Plugin>> {
        held(&self.plugin).replace(plugin)
    }
}

impl Host {
    pub fn new(formats: impl IntoIterator<Item = Format>, setup: Setup) -> Host {
        Host {
            formats: formats.into_iter().collect(),
            setup,
            renderer: Renderer { plugin: Arc::new(Mutex::new(None)), most_frames_a_block: setup.most_frames_a_block, runs_turned: Arc::new(AtomicU32::new(0)) },
            alongside: None,
            steps: Steps::default(),
            known: Vec::new(),
            known_after_runs_turned: 0,
            runs_turned_seen: 0,
            runs_turned_last_changed: None,
            window_opened: false,
            holding: Holding::Done,
            edited: Vec::new(),
            relisted: false,
            grabbed: Vec::new(),
            contents_not_held: false,
        }
    }

    pub fn renderer(&self) -> Renderer {
        self.renderer.clone()
    }

    pub fn tick(&mut self, now: Instant) {
        let closed = self.heard_edits(now);
        let quiet = self.steps.quiet_by(now);
        if closed || quiet {
            self.step_closed(HeardFrom::AnEdit);
        }
        self.turns_checked(now);
        if self.holding.due(now) {
            self.holding_checked(now);
        }
    }

    fn holding_checked(&mut self, now: Instant) {
        let Ok(held) = self.state() else { return };
        let (holding, act) = std::mem::replace(&mut self.holding, Holding::Done).checked(&held, now);
        self.holding = holding;
        match act {
            Some(HoldingAct::GiveAgain(given)) => self.given_again(&given),
            Some(HoldingAct::TellNotHeld) => self.contents_not_held = true,
            None => {}
        }
    }

    fn given_again(&mut self, given: &[u8]) {
        if self.alongside().and_then(|alongside| alongside.set_state(given)).is_ok() {
            self.knowing_its_state_quietly();
        }
    }

    fn heard_edits(&mut self, now: Instant) -> bool {
        let mut closed = false;
        for edit in self.edits().unwrap_or_default() {
            self.relisted |= edit == Edit::Relisted;
            if let Edit::Grabbed(control) = edit {
                self.grabbed.push(control);
            }
            closed |= self.steps.heard(edit, now);
        }
        closed
    }

    pub fn take_edited(&mut self) -> Vec<Edited> {
        std::mem::take(&mut self.edited)
    }

    pub fn take_relisted(&mut self) -> bool {
        std::mem::take(&mut self.relisted)
    }

    pub fn take_contents_not_held(&mut self) -> bool {
        std::mem::take(&mut self.contents_not_held)
    }

    pub fn take_unasked(&mut self) -> Vec<Unasked> {
        let edited = self.take_edited().into_iter().map(Unasked::Edited);
        let grabbed = std::mem::take(&mut self.grabbed).into_iter().map(|control| Unasked::Grabbed { control });
        let relisted = self.take_relisted().then_some(Unasked::Relisted);
        let not_held = self.take_contents_not_held().then_some(Unasked::ContentsNotHeld);
        edited.chain(grabbed).chain(relisted).chain(not_held).collect()
    }

    fn alongside(&mut self) -> Result<&mut Box<dyn Alongside>, Refused> {
        self.alongside.as_mut().ok_or_else(no_plugin_loaded)
    }

    fn edits(&mut self) -> Result<Vec<Edit>, Refused> {
        Ok(self.alongside()?.edits())
    }

    fn state(&mut self) -> Result<Vec<u8>, Refused> {
        Ok(self.alongside()?.state().unwrap_or_default())
    }

    fn latency_and_tail(&self) -> Result<(u32, u32), Refused> {
        self.renderer.with_plugin(|plugin| (plugin.latency_frames(), plugin.tail_frames()))
    }

    fn turns_checked(&mut self, now: Instant) {
        let runs = self.renderer.runs_turned();
        if runs != self.runs_turned_seen || self.runs_turned_last_changed.is_none() {
            self.runs_turned_seen = runs;
            self.runs_turned_last_changed = Some(now);
            return;
        }
        let quiet_for = self.runs_turned_last_changed.map_or(Duration::ZERO, |last| now.saturating_duration_since(last));
        if catches_up_with_its_turns(runs != self.known_after_runs_turned, quiet_for, self.steps.is_open()) {
            self.knowing_its_state_quietly();
        }
    }

    fn knowing_its_state_quietly(&mut self) {
        self.known_after_runs_turned = self.renderer.runs_turned();
        self.known = self.state().unwrap_or_default();
    }

    fn step_closed(&mut self, heard: HeardFrom) {
        let before = self.renderer.runs_turned();
        let Ok(state) = self.state() else { return };
        let turned = self.renderer.runs_turned() != self.known_after_runs_turned;
        self.known_after_runs_turned = before;
        if state == self.known {
            return;
        }
        if !makes_a_step(self.window_opened, turned, heard) {
            self.known = state;
            return;
        }
        let Ok((latency_frames, tail_frames)) = self.latency_and_tail() else { return };
        self.known.clone_from(&state);
        self.edited.push(Edited { state, latency_frames, tail_frames });
    }

    fn step_closed_now(&mut self) {
        let heard = if self.steps.settled() { HeardFrom::AnEdit } else { HeardFrom::NoOne };
        self.step_closed(heard);
    }

    fn controls_set(&mut self, settings: &[Setting]) -> Result<Edited, Refused> {
        checked(&self.alongside()?.controls(), settings)?;
        self.heard_edits(Instant::now());
        self.step_closed_now();
        for (turned, &(id, value)) in settings.iter().enumerate() {
            self.alongside()?.turn_control(id, value).map_err(|refused| some_already_turned(refused, turned))?;
        }
        self.knowing_its_state();
        let (latency_frames, tail_frames) = self.latency_and_tail()?;
        Ok(Edited { state: self.known.clone(), latency_frames, tail_frames })
    }

    fn knowing_its_state(&mut self) {
        self.knowing_its_state_quietly();
        self.steps = Steps::default();
    }

    fn given(&mut self, state: &[u8]) -> Result<(), Refused> {
        self.alongside()?.set_state(state)?;
        self.knowing_its_state();
        if !self.window_opened {
            self.holding = Holding::given(state, &self.known, Instant::now());
        }
        Ok(())
    }

    fn window_opened(&mut self, title: &str) -> Result<(), Refused> {
        if !self.window_opened {
            self.step_closed_now();
        }
        self.alongside()?.open_window(title)?;
        self.window_opened = true;
        self.holding = Holding::Done;
        Ok(())
    }

    fn window_closed(&mut self) -> Result<(), Refused> {
        self.alongside()?.close_window();
        self.window_opened = false;
        Ok(())
    }

    pub fn answer(&mut self, request: Request) -> Reply {
        self.answered(request).unwrap_or_else(Reply::from)
    }

    pub fn render(&mut self, notes: &[NoteAt], audio: &mut [Frame]) -> Result<(), BlockTooLong> {
        self.renderer.render(notes, audio)
    }

    pub fn render_at(&mut self, now: Transport, notes: &[NoteAt], audio: &mut [Frame]) -> Result<(), BlockTooLong> {
        self.renderer.render_at(now, notes, audio)
    }

    pub fn render_turning(&mut self, turns: &[TurnAt], notes: &[NoteAt], audio: &mut [Frame]) -> Result<(), BlockTooLong> {
        self.renderer.render_turning(None, turns, notes, audio)
    }

    fn loaded(&mut self, id: &str) -> Result<(), Refused> {
        let (format, name) = format_and_name(&self.formats, id)?;
        let mut plugin = (format.load)(name, self.setup)?;
        self.alongside = Some(plugin.alongside().unwrap_or_else(|| Box::new(UnderTheRenderLock(self.renderer()))));
        let _the_plugin_before_goes_outside_the_render_lock = self.renderer.replaced_by(plugin);
        self.knowing_its_state();
        self.window_opened = false;
        self.holding = Holding::Done;
        Ok(())
    }

    fn answered(&mut self, request: Request) -> Result<Reply, Refused> {
        match request {
            Request::Load { id } => {
                self.loaded(&id)?;
                Ok(Reply::Loaded)
            }
            Request::GetState => Ok(Reply::State { state: self.state()? }),
            Request::SetState { state } => {
                self.given(&state)?;
                Ok(Reply::StateSet)
            }
            Request::Reset => {
                self.renderer.with_plugin(|plugin| plugin.reset())?;
                Ok(Reply::Reset)
            }
            Request::Report => {
                let (latency_frames, tail_frames) = self.latency_and_tail()?;
                Ok(Reply::Report { latency_frames, tail_frames })
            }
            Request::OpenWindow { title } => {
                self.window_opened(&title)?;
                Ok(Reply::WindowOpened)
            }
            Request::CloseWindow => {
                self.window_closed()?;
                Ok(Reply::WindowClosed)
            }
            Request::Settle => {
                self.alongside()?;
                self.step_closed_now();
                Ok(Reply::Settled)
            }
            Request::Controls => Ok(Reply::Controls { controls: settable_only(self.alongside()?.controls()) }),
            Request::SetControls { settings } => Ok(Reply::ControlsSet { edited: self.controls_set(&settings)? }),
        }
    }
}
