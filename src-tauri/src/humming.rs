use std::ops::Range;

use saw_core::{Note, Project, RecordInput, Track, TrackId, heard_note, hummed_pass};
use saw_engine::{CapturedBlock, Heard as HeardLately, Listening, MicState, VoiceInput, WhenHeard, heard_lately, sung_in_frames};
use serde::Serialize;

const KEY_SNAP: bool = false;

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

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MicHeard {
    pub(crate) level: f32,
    pub(crate) pitch: Option<u8>,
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

    pub(crate) fn heard_lately(&self) -> Option<HeardLately> {
        let hum = self.take.as_ref().filter(|hum| !hum.refused)?;
        Some(heard_lately(&hum.blocks, hum.listening.info().sample_rate))
    }

    pub(crate) fn end(&mut self) -> Option<Hum> {
        self.take.take()
    }
}

impl Hum {
    pub(crate) fn ended(mut self, project: &Project, track: TrackId, sample_rate: u32) -> HumEnded {
        self.blocks.extend(self.listening.read());
        let mic_rate = self.listening.info().sample_rate;
        self.listening.close();
        if self.refused {
            return HumEnded::Refused;
        }
        let passes = sung_in_frames(&self.blocks, mic_rate, &self.anchors, cycle_frames(project, sample_rate));
        let Some(track) = track_of(project, track) else { return HumEnded::Sung(Vec::new()) };
        HumEnded::Sung(passes.iter().flat_map(|sung| hummed_pass(sung, sample_rate, project, track, KEY_SNAP)).collect())
    }
}

pub(crate) fn mic_heard(lately: HeardLately, project: &Project) -> MicHeard {
    MicHeard { level: lately.level, pitch: lately.pitch.map(|pitch| heard_note(pitch, project, KEY_SNAP)) }
}

fn cycle_frames(project: &Project, sample_rate: u32) -> Range<u64> {
    let clock = project.clock(sample_rate);
    let (start, end) = project.loop_range();
    clock.frame_at(start)..clock.frame_at(end)
}
