mod codes;
mod listening;
mod unit;
mod window;

pub use codes::{ComponentCodes, codes_of, four_char_code, frames_of, interleave, midi_of, offset_within};
pub use unit::AudioUnitPlugin;
pub use window::{OUT_OF_SIGHT, pump};

use crate::host::Format;
use crate::plugin::{Plugin, Refused, Setup};

pub const FORMAT: Format = Format {
    prefix: "au",
    load,
    pump,
};

fn load(name: &str, setup: Setup) -> Result<Box<dyn Plugin>, Refused> {
    Ok(Box::new(AudioUnitPlugin::load(name, setup)?))
}
