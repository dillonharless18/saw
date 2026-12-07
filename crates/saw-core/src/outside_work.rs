use crate::outside_agent::AppChange;
use crate::Session;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkMark {
    app_changes: usize,
    open: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteppedChange {
    pub step: u64,
    pub changes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutsideWork {
    pub app: String,
    pub proposal: Option<u32>,
    pub brought_back_from: Option<u32>,
    pub settings: Vec<SteppedChange>,
    pub mixed: Vec<String>,
}

fn stepped(change: &AppChange) -> Option<SteppedChange> {
    change.step.map(|step| SteppedChange { step, changes: change.changes.clone() })
}

fn unstepped(change: &AppChange) -> &[String] {
    if change.step.is_some() { &[] } else { &change.changes }
}

impl Session {
    pub fn work_mark(&self) -> WorkMark {
        WorkMark { app_changes: self.app_changes().len(), open: self.proposal().map(|open| open.id) }
    }

    pub fn outside_work_since(&self, mark: &WorkMark, app: &str) -> OutsideWork {
        let since = self.app_changes().get(mark.app_changes..).unwrap_or_default();
        OutsideWork {
            app: app.to_string(),
            proposal: self.proposal().map(|open| open.id).filter(|id| Some(*id) != mark.open),
            brought_back_from: None,
            settings: since.iter().filter_map(stepped).collect(),
            mixed: since.iter().flat_map(unstepped).cloned().collect(),
        }
    }
}
