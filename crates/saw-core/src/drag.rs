use crate::{BusId, Command, PluginRef, SoundSettings, StripKey, TrackId};
use crate::Project;
use crate::history::changes_nothing_at_all;

#[derive(Debug, Clone, PartialEq)]
pub enum LiveSetting {
    Tempo { bpm: f64 },
    MasterVolume { percent: u8 },
    TrackPan { track: TrackId, pan: i8 },
    Send { strip: StripKey, bus: BusId, amount: u8 },
    BusPan { bus: BusId, pan: i8 },
    SoundSettings { track: TrackId, settings: Option<SoundSettings> },
    Effect { strip: StripKey, place: usize, effect: PluginRef },
}

impl LiveSetting {
    pub(crate) fn command(&self) -> Command {
        match *self {
            LiveSetting::Tempo { bpm } => Command::SetTempo { bpm },
            LiveSetting::MasterVolume { percent } => Command::SetMasterVolume { percent },
            LiveSetting::TrackPan { track, pan } => Command::SetTrackPan { track, pan },
            LiveSetting::Send { strip, bus, amount } => Command::SetSend { strip, bus, amount },
            LiveSetting::BusPan { bus, pan } => Command::SetBusPan { bus, pan },
            LiveSetting::SoundSettings { track, settings } => Command::SetSoundSettings { track, settings },
            LiveSetting::Effect { strip, place, ref effect } => Command::SetEffect { strip, place, effect: effect.clone() },
        }
    }

    fn moves_the_same_control_as(&self, other: &LiveSetting) -> bool {
        self.control() == other.control()
    }

    fn control(&self) -> Control {
        match *self {
            LiveSetting::Tempo { .. } => Control::Tempo,
            LiveSetting::MasterVolume { .. } => Control::MasterVolume,
            LiveSetting::TrackPan { track, .. } => Control::TrackPan(track),
            LiveSetting::Send { strip, bus, .. } => Control::Send(strip, bus),
            LiveSetting::BusPan { bus, .. } => Control::BusPan(bus),
            LiveSetting::SoundSettings { track, .. } => Control::SoundSettings(track),
            LiveSetting::Effect { strip, place, .. } => Control::Effect(strip, place),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Control {
    Tempo,
    MasterVolume,
    TrackPan(TrackId),
    Send(StripKey, BusId),
    BusPan(BusId),
    SoundSettings(TrackId),
    Effect(StripKey, usize),
}

#[derive(Debug)]
pub(crate) struct Drag {
    back_to_start: Vec<Command>,
    now_at: LiveSetting,
}

impl Drag {
    pub(crate) fn started_at(setting: LiveSetting, back_to_start: Vec<Command>) -> Drag {
        Drag {
            back_to_start,
            now_at: setting,
        }
    }

    pub(crate) fn moved_to(self, setting: LiveSetting) -> Drag {
        Drag { now_at: setting, ..self }
    }

    pub(crate) fn moves_the_same_control_as(&self, setting: &LiveSetting) -> bool {
        self.now_at.moves_the_same_control_as(setting)
    }

    pub(crate) fn now_at(&self) -> &LiveSetting {
        &self.now_at
    }

    pub(crate) fn has_moved_from_its_start(&self, project: &Project) -> bool {
        !changes_nothing_at_all(project, &self.back_to_start)
    }

    pub(crate) fn back_to_start(self) -> Vec<Command> {
        self.back_to_start
    }
}
