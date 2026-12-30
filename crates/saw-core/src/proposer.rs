use crate::notation::quoted_name;
use crate::set_aside::WhySetAside;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Proposer {
    Assistant,
    App(String),
}

impl Proposer {
    pub(crate) fn app_named(name: Option<String>) -> Proposer {
        name.map_or(Proposer::Assistant, Proposer::App)
    }

    pub(crate) fn is_app(&self) -> bool {
        matches!(self, Proposer::App(_))
    }

    pub fn app_name(&self) -> Option<&str> {
        match self {
            Proposer::Assistant => None,
            Proposer::App(name) => Some(name),
        }
    }

    pub(crate) fn app_in_words(&self) -> Option<String> {
        self.app_name().map(|name| format!("the app {}", quoted_name(name)))
    }

    pub fn in_words(&self) -> String {
        self.app_in_words().unwrap_or_else(|| "SAW's assistant".to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Became {
    StillOpen,
    Accepted { taken: Vec<String>, left_out: Vec<String> },
    SetAside { why: WhySetAside, replaced_by: Option<Proposer> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastProposal {
    pub id: u32,
    pub became: Became,
}
