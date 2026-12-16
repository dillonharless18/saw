use crate::{StripKey, TrackId};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PluginsNotRunning {
    pub missing: Vec<TrackId>,
    pub slow_to_start: Vec<TrackId>,
    pub starting: Vec<TrackId>,
    pub missing_effects: Vec<(StripKey, usize)>,
}
