use std::collections::{BTreeMap, BTreeSet};

use saw_core::quoted_name;

pub type Connection = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    In,
    AskNow,
    Waiting,
    Refused,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub name: String,
    pub connected: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Permissions {
    allowed: BTreeSet<String>,
    asking: BTreeSet<String>,
    connected: BTreeMap<Connection, String>,
    refused: BTreeSet<Connection>,
}

impl Permissions {
    pub fn allowing(allowed: impl IntoIterator<Item = String>) -> Permissions {
        Permissions { allowed: allowed.into_iter().collect(), ..Permissions::default() }
    }

    pub fn allowed(&self) -> &BTreeSet<String> {
        &self.allowed
    }

    pub fn knock(&mut self, connection: Connection, app: &str) -> Entry {
        self.connected.insert(connection, app.to_string());
        if self.refused.contains(&connection) {
            Entry::Refused
        } else if self.allowed.contains(app) {
            Entry::In
        } else if self.asking.insert(app.to_string()) {
            Entry::AskNow
        } else {
            Entry::Waiting
        }
    }

    pub fn answered(&mut self, app: &str, yes: bool) {
        self.asking.remove(app);
        if yes {
            self.allowed.insert(app.to_string());
        } else {
            let saying_no_to = self.connected.iter().filter(|(_, name)| *name == app).map(|(connection, _)| *connection);
            self.refused.extend(saying_no_to.collect::<Vec<_>>());
        }
    }

    pub fn take_back(&mut self, app: &str) {
        self.allowed.remove(app);
    }

    pub fn left(&mut self, connection: Connection) {
        self.refused.remove(&connection);
        if let Some(app) = self.connected.remove(&connection)
            && !self.connected.values().any(|name| *name == app)
        {
            self.asking.remove(&app);
        }
    }

    pub fn listed(&self) -> Vec<Listed> {
        let connected: BTreeSet<&String> = self.connected.values().collect();
        self.allowed.iter().map(|name| Listed { name: name.clone(), connected: connected.contains(name) }).collect()
    }
}

pub fn asking_in_words(app: &str) -> String {
    format!(
        "SAW is asking the user whether to let the app {} work in this project, and the user has not answered yet. \
Nothing was read, changed or proposed. Tell the user to answer SAW's question in its window, then try again.",
        quoted_name(app)
    )
}

pub fn not_let_in_words(app: &str) -> String {
    format!(
        "The user did not let the app {} work in this project in SAW. Nothing was read, changed or proposed. Do not try \
again on this connection: SAW asks again the next time this app connects to it, if the user wants to let it in.",
        quoted_name(app)
    )
}

pub fn let_in(entry: Entry, app: &str) -> Result<(), String> {
    match entry {
        Entry::In => Ok(()),
        Entry::AskNow | Entry::Waiting => Err(asking_in_words(app)),
        Entry::Refused => Err(not_let_in_words(app)),
    }
}

#[cfg(test)]
mod tests;
