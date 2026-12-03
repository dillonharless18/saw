use crate::notation::quoted_name;
use crate::set_aside::WhySetAside;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub enum Proposer {
    #[default]
    Assistant,
    App(String),
}

impl Proposer {
    pub(crate) fn app_named(name: Option<String>) -> Proposer {
        name.map_or(Proposer::Assistant, Proposer::App)
    }

    pub(crate) fn app_name(&self) -> Option<&str> {
        match self {
            Proposer::Assistant => None,
            Proposer::App(name) => Some(name),
        }
    }

    pub(crate) fn app_in_words(&self) -> Option<String> {
        self.app_name().map(|name| format!("the app {}", quoted_name(name)))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Became {
    StillOpen,
    Accepted,
    SetAside { why: WhySetAside, replaced_by: Option<Proposer> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastProposal {
    pub id: u32,
    pub became: Became,
}

pub(crate) fn with_last(mut lasts: Vec<(Proposer, LastProposal)>, by: &Proposer, last: LastProposal) -> Vec<(Proposer, LastProposal)> {
    match lasts.iter_mut().find(|(whose, _)| whose == by) {
        Some((_, kept)) => *kept = last,
        None => lasts.push((by.clone(), last)),
    }
    lasts
}

pub(crate) fn last_of<'a>(lasts: &'a [(Proposer, LastProposal)], by: &Proposer) -> Option<&'a LastProposal> {
    lasts.iter().find(|(whose, _)| whose == by).map(|(_, last)| last)
}
