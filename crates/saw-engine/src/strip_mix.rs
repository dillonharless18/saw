use crate::frame_curve::FrameCurve;
use crate::gains::Gains;
use crate::pan::{Pan, PanLaw};
use crate::strips::NOTHING_SENT;
use crate::{SILENT, sent_of_the_value};

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StripMix {
    pub level: f32,
    pub volume: FrameCurve,
    pub law: PanLaw,
    pub panning: Gains,
    pub pan: FrameCurve,
    pub send: f32,
    pub reverb_send: FrameCurve,
}

pub(crate) struct StripCurves {
    pub volume: FrameCurve,
    pub pan: FrameCurve,
    pub reverb_send: FrameCurve,
}

impl StripMix {
    pub fn panned(level: f32, law: PanLaw, pan: Pan) -> StripMix {
        StripMix {
            level,
            volume: FrameCurve::NONE,
            law,
            panning: law.gains(pan),
            pan: FrameCurve::NONE,
            send: NOTHING_SENT,
            reverb_send: FrameCurve::NONE,
        }
    }

    pub fn following(self, curves: StripCurves) -> StripMix {
        StripMix { volume: curves.volume, pan: curves.pan, reverb_send: curves.reverb_send, ..self }
    }

    pub fn sending(self, send: f32) -> StripMix {
        StripMix { send, ..self }
    }

    pub fn dry(self) -> StripMix {
        StripMix { send: NOTHING_SENT, reverb_send: FrameCurve::NONE, ..self }
    }

    pub fn only_sending(self) -> StripMix {
        StripMix { panning: Gains::SILENT, pan: FrameCurve::NONE, ..self }
    }

    pub fn level_at(&self, frame: u64) -> f32 {
        self.volume.value_at(frame).map_or(self.level, saw_core::level_of_the_fader)
    }

    fn panning_at(&self, frame: u64) -> Gains {
        self.pan.value_at(frame).map_or(self.panning, |value| self.law.gains(Pan::of_the_value(value)))
    }

    fn send_at(&self, frame: u64) -> f32 {
        self.reverb_send.value_at(frame).map_or(self.send, sent_of_the_value)
    }

    pub fn is_silent_throughout(&self) -> bool {
        self.volume.is_none() && self.level == SILENT
    }

    pub fn gains_at(&self, frame: u64) -> Gains {
        self.panning_at(frame) * self.level_at(frame)
    }

    pub fn sent_at(&self, frame: u64) -> f32 {
        self.level_at(frame) * self.send_at(frame)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TrackMix {
    pub track: u32,
    pub strip: StripMix,
}

impl TrackMix {
    #[cfg(test)]
    pub fn centred(track: u32, level: f32, law: PanLaw) -> TrackMix {
        TrackMix { track, strip: StripMix::panned(level, law, Pan::CENTRE) }
    }

    pub fn with_strip(self, change: impl FnOnce(StripMix) -> StripMix) -> TrackMix {
        TrackMix { strip: change(self.strip), ..self }
    }
}
