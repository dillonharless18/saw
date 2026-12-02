use std::ops::Range;

use saw_core::{Note, Project, RecordInput, Track, TrackId, hummed_pass};
use saw_engine::{CapturedBlock, Listening, MicState, VoiceInput, WhenHeard, sung_in_frames};

pub(crate) struct Voice {
    input: Box<dyn VoiceInput + Send>,
    take: Option<Hum>,
}

pub(crate) struct Hum {
    listening: Listening,
    blocks: Vec<CapturedBlock>,
    anchors: Vec<WhenHeard>,
    refused: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Heard {
    Listening,
    RefusedJustNow,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum HumEnded {
    Sung(Vec<Note>),
    Refused,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NotStarted {
    NoMicrophone,
    Failed(String),
}

pub(crate) fn hums_onto(project: &Project, track: TrackId) -> bool {
    project.record_input() == RecordInput::Voice && track_of(project, track).and_then(Track::sound).is_some_and(|sound| !sound.is_kit())
}

fn track_of(project: &Project, track: TrackId) -> Option<&Track> {
    project.tracks().iter().find(|there| there.id == track)
}

impl Voice {
    pub(crate) fn from(input: Box<dyn VoiceInput + Send>) -> Self {
        Self { input, take: None }
    }

    pub(crate) fn mic_name(&self) -> Option<String> {
        self.input.name()
    }

    pub(crate) fn is_humming(&self) -> bool {
        self.take.is_some()
    }

    pub(crate) fn start(&mut self) -> Result<(), NotStarted> {
        if self.input.name().is_none() {
            return Err(NotStarted::NoMicrophone);
        }
        let listening = self.input.open().map_err(NotStarted::Failed)?;
        self.take = Some(Hum { listening, blocks: Vec::new(), anchors: Vec::new(), refused: false });
        Ok(())
    }

    pub(crate) fn drop_the_take(&mut self) {
        self.take = None;
    }

    pub(crate) fn hear(&mut self, anchor: Option<WhenHeard>) -> Heard {
        let Some(hum) = self.take.as_mut() else { return Heard::Listening };
        hum.blocks.extend(hum.listening.read());
        hum.anchors.extend(anchor.filter(|anchor| hum.anchors.last() != Some(anchor)));
        if hum.refused || hum.listening.mic() != MicState::Refused {
            return Heard::Listening;
        }
        hum.refused = true;
        Heard::RefusedJustNow
    }

    pub(crate) fn end(&mut self, project: &Project, track: TrackId, sample_rate: u32) -> Option<HumEnded> {
        let mut hum = self.take.take()?;
        hum.blocks.extend(hum.listening.read());
        if hum.refused {
            return Some(HumEnded::Refused);
        }
        let mic_rate = hum.listening.info().sample_rate;
        hum.listening.close();
        let sung = sung_in_frames(&hum.blocks, mic_rate, &hum.anchors, cycle_frames(project, sample_rate));
        let notes = track_of(project, track).map(|track| hummed_pass(&sung, sample_rate, project, track, false)).unwrap_or_default();
        Some(HumEnded::Sung(notes))
    }
}

fn cycle_frames(project: &Project, sample_rate: u32) -> Range<u64> {
    let clock = project.clock(sample_rate);
    let (start, end) = project.loop_range();
    clock.frame_at(start)..clock.frame_at(end)
}
