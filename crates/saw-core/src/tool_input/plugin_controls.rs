use serde::{Deserialize, Serialize};

use super::fields::{Fields, refused_quoting, text, whole_in};
use super::settings::track_or_master;

const MOST_EFFECTS_ASKED: i64 = u16::MAX as i64;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginControlsAsked {
    pub track: String,
    pub place: u32,
    pub words: String,
}

const PLUGIN_CONTROLS_NEEDS: &str = "INVALID_INPUT: plugin_controls needs track (a track's or a bus's name, or \"\" for the master), place (0 for the track's instrument plugin, \
n for its effect n) and words (words to narrow the list, or \"\" for every control).";

fn plugin_controls_asked(fields: Fields) -> Option<PluginControlsAsked> {
    Some(PluginControlsAsked {
        track: track_or_master(fields, "track")?,
        place: u32::try_from(fields.needed("place", |value| whole_in(value, 0, MOST_EFFECTS_ASKED))?).ok()?,
        words: fields.optional("words", text)?.unwrap_or_default().trim().to_string(),
    })
}

pub fn plugin_controls(fields: Fields, said: &str) -> Result<PluginControlsAsked, String> {
    plugin_controls_asked(fields).ok_or_else(|| refused_quoting(PLUGIN_CONTROLS_NEEDS, said))
}
