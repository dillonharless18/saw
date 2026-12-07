use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::permission::{Connection, Entry, Listed, Permissions, let_in};

pub trait Gate: Send + Sync + 'static {
    fn knock(&self, connection: Connection, app: &str) -> Result<(), String>;
    fn left(&self, connection: Connection);
}

pub struct NoGate;

impl Gate for NoGate {
    fn knock(&self, _: Connection, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn left(&self, _: Connection) {}
}

pub type Answer = Box<dyn FnOnce(bool) + Send>;

pub trait User: Send + Sync + 'static {
    fn ask(&self, app: &str, answer: Answer);
    fn keep(&self, allowed: &BTreeSet<String>);
    fn show(&self, listed: &[Listed]);
}

pub struct Doorkeeper<U> {
    permissions: Arc<Mutex<Permissions>>,
    user: Arc<U>,
}

impl<U> Clone for Doorkeeper<U> {
    fn clone(&self) -> Self {
        Doorkeeper { permissions: Arc::clone(&self.permissions), user: Arc::clone(&self.user) }
    }
}

struct Changed {
    allowed: Option<BTreeSet<String>>,
    listed: Option<Vec<Listed>>,
}

impl<U: User> Doorkeeper<U> {
    pub fn allowing(allowed: impl IntoIterator<Item = String>, user: U) -> Doorkeeper<U> {
        Doorkeeper { permissions: Arc::new(Mutex::new(Permissions::allowing(allowed))), user: Arc::new(user) }
    }

    pub fn listed(&self) -> Vec<Listed> {
        self.permissions().listed()
    }

    pub fn allowed(&self) -> BTreeSet<String> {
        self.permissions().allowed().clone()
    }

    pub fn take_back(&self, app: &str) {
        let ((), changed) = self.changing(|permissions| permissions.take_back(app));
        self.tell(&changed);
    }

    fn answered(&self, app: &str, yes: bool) {
        let ((), changed) = self.changing(|permissions| permissions.answered(app, yes));
        self.tell(&changed);
    }

    fn permissions(&self) -> MutexGuard<'_, Permissions> {
        self.permissions.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn changing<R>(&self, change: impl FnOnce(&mut Permissions) -> R) -> (R, Changed) {
        let mut permissions = self.permissions();
        let (allowed_before, listed_before) = (permissions.allowed().clone(), permissions.listed());
        let done = change(&mut permissions);
        let (allowed, listed) = (permissions.allowed().clone(), permissions.listed());
        let changed = Changed { allowed: (allowed != allowed_before).then_some(allowed), listed: (listed != listed_before).then_some(listed) };
        (done, changed)
    }

    fn tell(&self, changed: &Changed) {
        if let Some(allowed) = &changed.allowed {
            self.user.keep(allowed);
        }
        if let Some(listed) = &changed.listed {
            self.user.show(listed);
        }
    }
}

impl<U: User> Gate for Doorkeeper<U> {
    fn knock(&self, connection: Connection, app: &str) -> Result<(), String> {
        let (entry, changed) = self.changing(|permissions| permissions.knock(connection, app));
        self.tell(&changed);
        if entry == Entry::AskNow {
            let keeper = self.clone();
            let asked = app.to_string();
            self.user.ask(app, Box::new(move |yes| keeper.answered(&asked, yes)));
        }
        let_in(entry, app)
    }

    fn left(&self, connection: Connection) {
        let ((), changed) = self.changing(|permissions| permissions.left(connection));
        self.tell(&changed);
    }
}
