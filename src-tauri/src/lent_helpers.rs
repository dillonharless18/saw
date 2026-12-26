use std::cell::RefCell;
use std::io;
use std::sync::Mutex;
use std::time::Instant;

use saw_core::{Command, ControlsChanged};
use saw_plugin_host::Request;

use crate::kept_helper::{Answered, CONTROLS_ANSWERED_WITHIN, Lent, settled_together, settling_by};
use crate::lock;
use crate::plugin_helpers::PluginHelpers;
use crate::what_helpers_share::{A_WINDOW_OPENS_WITHIN, HelperAt, PluginRead, SetOrLent};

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

pub fn controls_set(plugins: &impl HoldsHelpers, lent_or_set: impl FnOnce(&mut PluginHelpers) -> Result<SetOrLent, String>, settings: &[(u32, f32)]) -> Result<ControlsChanged, String> {
    let mut lent = match plugins.helpers(lent_or_set)?? {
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
