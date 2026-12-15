use crate::mix::{is_on_the_fader, set_reporting_change};
use crate::{CommandError, Pan, PluginRef, REST_VOLUME, ReverbSend};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StripSetting {
    Muted(bool),
    Soloed(bool),
    Volume(f32),
}

impl Strip {
    pub(crate) fn set(&mut self, setting: StripSetting) -> Result<bool, CommandError> {
        Ok(match setting {
            StripSetting::Muted(muted) => set_reporting_change(&mut self.muted, muted),
            StripSetting::Soloed(soloed) => set_reporting_change(&mut self.soloed, soloed),
            StripSetting::Volume(volume) => {
                if !is_on_the_fader(volume) {
                    return Err(CommandError::BadVolume);
                }
                set_reporting_change(&mut self.volume, volume)
            }
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Strip {
    pub muted: bool,
    pub soloed: bool,
    pub volume: f32,
    pub pan: Pan,
    pub reverb_send: ReverbSend,
    pub effects: Vec<PluginRef>,
    pub effects_on: Vec<bool>,
}

impl Strip {
    pub const AT_REST: Strip = Strip {
        muted: false,
        soloed: false,
        volume: REST_VOLUME,
        pan: Pan::CENTRE,
        reverb_send: ReverbSend::NONE,
        effects: Vec::new(),
        effects_on: Vec::new(),
    };

    pub fn effects_switched(&self) -> impl Iterator<Item = (&PluginRef, bool)> {
        self.effects.iter().zip(self.effects_on.iter().copied())
    }

    pub(crate) fn put_effect(&mut self, place: usize, effect: PluginRef, on: bool) {
        self.effects.insert(place, effect);
        self.effects_on.insert(place, on);
    }

    pub(crate) fn took_effect(&mut self, place: usize) -> (PluginRef, bool) {
        (self.effects.remove(place), self.effects_on.remove(place))
    }
}
