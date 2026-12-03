use crate::Command;
use crate::Project;
use crate::history::changes_nothing_at_all;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LiveSetting {
    Tempo { bpm: f64 },
    MasterVolume { percent: u8 },
}

impl LiveSetting {
    pub(crate) fn command(self) -> Command {
        match self {
            LiveSetting::Tempo { bpm } => Command::SetTempo { bpm },
            LiveSetting::MasterVolume { percent } => Command::SetMasterVolume { percent },
        }
    }

    fn moves_the_same_control_as(self, other: LiveSetting) -> bool {
        match (self, other) {
            (LiveSetting::Tempo { .. }, LiveSetting::Tempo { .. }) => true,
            (LiveSetting::MasterVolume { .. }, LiveSetting::MasterVolume { .. }) => true,
            (LiveSetting::Tempo { .. }, LiveSetting::MasterVolume { .. }) | (LiveSetting::MasterVolume { .. }, LiveSetting::Tempo { .. }) => false,
        }
    }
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

    pub(crate) fn moves_the_same_control_as(&self, setting: LiveSetting) -> bool {
        self.now_at.moves_the_same_control_as(setting)
    }

    pub(crate) fn has_moved_from_its_start(&self, project: &Project) -> bool {
        !changes_nothing_at_all(project, &self.back_to_start)
    }

    pub(crate) fn back_to_start(self) -> Vec<Command> {
        self.back_to_start
    }
}
