use std::cell::RefCell;
use std::io;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use saw_core::{Command, ControlsChanged};
use saw_plugin_host::Request;

use crate::kept_helper::{Answered, CONTROLS_ANSWERED_WITHIN, Lent, settled_together, settling_by};
use crate::lock;
use crate::plugin_helpers::{PLUGINS_START_WITHIN, PluginHelpers};
use crate::what_helpers_share::{A_WINDOW_OPENS_WITHIN, HelperAt, PluginRead, SetOrLent};

const LOOKS_AGAIN_AFTER: Duration = Duration::from_millis(5);
const A_STATE_GIVEN_COMES_BACK_WITHIN: Duration = PLUGINS_START_WITHIN.a_plugin;

pub trait HoldsHelpers {
    fn helpers<R>(&self, with: impl FnOnce(&mut PluginHelpers) -> R) -> Result<R, String>;
}

impl HoldsHelpers for Mutex<PluginHelpers> {
    fn helpers<R>(&self, with: impl FnOnce(&mut PluginHelpers) -> R) -> Result<R, String> {
        Ok(with(&mut *lock(self, "plugins")?))
    }
}

pub struct Held<'a>(RefCell<&'a mut PluginHelpers>);

impl<'a> Held<'a> {
    pub fn of(helpers: &'a mut PluginHelpers) -> Held<'a> {
        Held(RefCell::new(helpers))
    }
}

impl HoldsHelpers for Held<'_> {
    fn helpers<R>(&self, with: impl FnOnce(&mut PluginHelpers) -> R) -> Result<R, String> {
        Ok(with(&mut self.0.borrow_mut()))
    }
}

pub fn windows_settled(plugins: &impl HoldsHelpers) -> Result<Vec<Command>, String> {
    let asked_at = Instant::now();
    let mut lent = plugins.helpers(PluginHelpers::lent_to_settle)?;
    settled_together(&mut lent, settling_by(asked_at));
    plugins.helpers(|helpers| {
        helpers.all_given_back(lent.into_iter().map(|lent| (lent, Answered::Nothing)));
        helpers.window_edits()
    })
}

pub fn windows_settled_once_all_are_back(plugins: &impl HoldsHelpers) -> Result<Vec<Command>, String> {
    let asked_at = Instant::now();
    while plugins.helpers(|helpers| helpers.any_lent())? && asked_at.elapsed() < A_STATE_GIVEN_COMES_BACK_WITHIN {
        thread::sleep(LOOKS_AGAIN_AFTER);
    }
    windows_settled(plugins)
}

pub fn controls_read(plugins: &impl HoldsHelpers) -> Result<Vec<PluginRead>, String> {
    let lent = plugins.helpers(PluginHelpers::lent_to_read)?;
    let read: Vec<(Lent, Answered)> = lent
        .into_iter()
        .map(|mut lent| {
            let controls = lent.controls();
            (lent, Answered::Controls(controls))
        })
        .collect();
    plugins.helpers(|helpers| {
        helpers.all_given_back(read);
        helpers.controls_known()
    })
}

pub fn states_given_back_where_curves_let_go(plugins: &impl HoldsHelpers) -> Result<(), String> {
    let lent = plugins.helpers(PluginHelpers::lent_to_give_states_back)?;
    let by = Instant::now() + CONTROLS_ANSWERED_WITHIN;
    let given: Vec<(Lent, Answered)> = lent
        .into_iter()
        .map(|(mut lent, state)| {
            let reply = lent.given_the_state(&state, by);
            (lent, Answered::StateGivenBack(reply))
        })
        .collect();
    plugins.helpers(|helpers| helpers.all_given_back(given))
}

fn once_back<T>(plugins: &impl HoldsHelpers, mut lend: impl FnMut(&mut PluginHelpers) -> io::Result<T>) -> Result<T, String> {
    let asked_at = Instant::now();
    loop {
        match plugins.helpers(&mut lend)? {
            Err(busy) if busy.kind() == io::ErrorKind::WouldBlock && asked_at.elapsed() < CONTROLS_ANSWERED_WITHIN => thread::sleep(LOOKS_AGAIN_AFTER),
            lent => return lent.map_err(|error| error.to_string()),
        }
    }
}

pub fn controls_set(plugins: &impl HoldsHelpers, lent_or_set: impl FnMut(&mut PluginHelpers) -> io::Result<SetOrLent>, settings: &[(u32, f32)]) -> Result<ControlsChanged, String> {
    let mut lent = match once_back(plugins, lent_or_set)? {
        SetOrLent::Set(changed) => return Ok(*changed),
        SetOrLent::Lent(lent) => lent,
    };
    let edited = lent.controls_set(settings);
    plugins.helpers(|helpers| helpers.controls_were_set(lent, edited))?
}

pub fn window_opened(plugins: &impl HoldsHelpers, at: HelperAt, title: &str) -> Result<io::Result<()>, String> {
    let mut lent = match plugins.helpers(|helpers| helpers.lent_to_open_a_window(at))? {
        Ok(lent) => lent,
        Err(error) => return Ok(Err(error)),
    };
    let opening = Request::OpenWindow { title: title.to_string() };
    let opened = lent.answered_within(&opening, A_WINDOW_OPENS_WITHIN, |reply| matches!(reply, saw_plugin_host::Reply::WindowOpened).then_some(()));
    plugins.helpers(|helpers| helpers.all_given_back([(lent, Answered::Nothing)]))?;
    Ok(opened)
}
