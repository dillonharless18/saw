use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TrackHeads {
    #[serde(default = "shown")]
    pub pan: bool,
    #[serde(default = "shown")]
    pub send: bool,
    #[serde(default = "shown")]
    pub notes_behind: bool,
}

const fn shown() -> bool {
    true
}

impl TrackHeads {
    pub const ALL_SHOWN: TrackHeads = TrackHeads { pan: true, send: true, notes_behind: true };
}

impl Default for TrackHeads {
    fn default() -> Self {
        TrackHeads::ALL_SHOWN
    }
}
