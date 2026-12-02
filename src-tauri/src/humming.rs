use std::ops::Range;

use saw_core::{Note, Project, RecordInput, Track, TrackId, heard_note, hummed_pass};
use saw_engine::{CapturedBlock, Heard as HeardLately, Listening, MicState, SungPass, VoiceInput, WhenHeard, heard_lately, passes_sung};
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
    passes_ended: usize,
    passes_joined: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Heard {
    Listening,
    RefusedJustNow,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum HumEnded {
    Sung(Vec<Vec<Note>>),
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

pub(crate) fn hummed(passes: &[SungPass], project: &Project, track: TrackId, sample_rate: u32) -> Vec<Vec<Note>> {
    let Some(track) = track_of(project, track) else { return Vec::new() };
    passes.iter().map(|pass| hummed_pass(&pass.heard(), sample_rate, project, track, KEY_SNAP)).collect()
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
        self.take = Some(Hum { listening, blocks: Vec::new(), anchors: Vec::new(), refused: false, passes_ended: 0, passes_joined: 0 });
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

    pub(crate) fn pass_ended(&mut self) {
        if let Some(hum) = self.take.as_mut() {
            hum.passes_ended += 1;
        }
    }

    pub(crate) fn waits_on_a_pass(&self) -> bool {
        self.take.as_ref().is_some_and(Hum::waits_on_a_pass)
    }

    pub(crate) fn passes_over(&mut self, project: &Project, sample_rate: u32) -> Vec<SungPass> {
        self.take.as_mut().map(|hum| hum.passes_over(project, sample_rate)).unwrap_or_default()
    }
}

impl Hum {
    pub(crate) fn ended(mut self, project: &Project, track: TrackId, sample_rate: u32) -> HumEnded {
        self.blocks.extend(self.listening.read());
        let passes = self.placed(project, sample_rate);
        let every_pass = passes.len();
        let not_joined = joined_next(passes, self.passes_joined, every_pass);
        self.listening.close();
        if self.refused {
            return HumEnded::Refused;
        }
        HumEnded::Sung(hummed(&not_joined, project, track, sample_rate))
    }

    fn waits_on_a_pass(&self) -> bool {
        !self.refused && self.passes_joined < self.passes_ended
    }

    fn passes_over(&mut self, project: &Project, sample_rate: u32) -> Vec<SungPass> {
        if !self.waits_on_a_pass() {
            return Vec::new();
        }
        let passes = self.placed(project, sample_rate);
        let over = passes.len().saturating_sub(1).min(self.passes_ended);
        let joined_now = joined_next(passes, self.passes_joined, over);
        self.passes_joined = self.passes_joined.max(over);
        joined_now
    }

    fn placed(&self, project: &Project, sample_rate: u32) -> Vec<SungPass> {
        passes_sung(&self.blocks, self.listening.info().sample_rate, &self.anchors, cycle_frames(project, sample_rate))
    }
}

fn joined_next(mut passes: Vec<SungPass>, already_joined: usize, over: usize) -> Vec<SungPass> {
    passes.truncate(over);
    passes.split_off(already_joined.min(passes.len()))
}

pub(crate) fn mic_heard(lately: HeardLately, project: &Project) -> MicHeard {
    MicHeard { level: lately.level, pitch: lately.pitch.map(|pitch| heard_note(pitch, project, KEY_SNAP)) }
}

fn cycle_frames(project: &Project, sample_rate: u32) -> Range<u64> {
    let clock = project.clock(sample_rate);
    let (start, end) = project.loop_range();
    clock.frame_at(start)..clock.frame_at(end)
}
