mod audio_in;
mod codes;
mod declared;
mod finding;
mod host_time;
mod instance;
mod listening;
mod parameters;
mod presets;
mod property;
mod scheduling;
mod unit;
mod window;

pub use codes::{ComponentCodes, code_text, codes_of, deinterleave, four_char_code, frames_of, interleave, midi_of, offset_within, program_change_of};
pub use declared::{Declared, components_declared, declared_in, tags_for};
pub use finding::{apples_own, found_as, id_of, installed, installed_declared_in, kind_of, maker_and_name};
pub use host_time::{Clock, callbacks_for};
pub use unit::AudioUnitPlugin;
pub use window::{key_down_in, pump};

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
