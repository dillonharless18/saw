use std::ops::Range;

use saw_core::{Note, Project, RecordInput, Track, TrackId, heard_note, hummed_pass};
use saw_engine::{CapturedBlock, after_the_count_in, Heard as HeardLately, Listening, MicState, SungPass, VoiceInput, WhenHeard, heard_lately, passes_sung};
use serde::Serialize;

use crate::track_of;

const NEVER_WRAPS: Range<u64> = 0..u64::MAX;

pub(crate) struct Voice {
    input: Box<dyn VoiceInput + Send>,
    take: Option<Hum>,
}

pub(crate) struct Hum {
    listening: Listening,
    blocks: Vec<CapturedBlock>,
    anchors: Vec<WhenHeard>,
    held_at: Option<u64>,
    refused: bool,
    passes_ended: usize,
    passes_joined: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Transport {
    CountingIn(Option<WhenHeard>),
    Recording(Option<WhenHeard>),
    Other,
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
    passes.iter().map(|pass| hummed_pass(&pass.heard(), sample_rate, project, track, project.key_snap())).collect()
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
        self.take = Some(Hum::listening_to(listening));
        Ok(())
    }

    pub(crate) fn drop_the_take(&mut self) {
        self.take = None;
    }

    pub(crate) fn hear(&mut self, transport: Transport) -> Heard {
        let Some(hum) = self.take.as_mut() else { return Heard::Listening };
        hum.blocks.extend(hum.listening.read());
        hum.anchored(transport);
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

    pub(crate) fn passes_to_join(&mut self, project: &Project, sample_rate: u32) -> Vec<SungPass> {
        self.take.as_mut().map(|hum| hum.passes_to_join(project, sample_rate)).unwrap_or_default()
    }
}

impl Hum {
    fn listening_to(listening: Listening) -> Self {
        Self { listening, blocks: Vec::new(), anchors: Vec::new(), held_at: None, refused: false, passes_ended: 0, passes_joined: 0 }
    }

    pub(crate) fn ended(mut self, project: &Project, track: TrackId, sample_rate: u32) -> HumEnded {
        self.blocks.extend(self.listening.read());
        if self.refused {
            self.listening.close();
            return HumEnded::Refused;
        }
        let placed = self.placed(project, sample_rate);
        self.listening.close();
        let every_pass = placed.len();
        let (to_join, _) = not_yet_joined(placed, self.passes_joined, every_pass);
        HumEnded::Sung(hummed(&to_join, project, track, sample_rate))
    }

    fn anchored(&mut self, transport: Transport) {
        match transport {
            Transport::CountingIn(held) => self.held_at = self.held_at.or(held.map(|held| held.frame)),
            Transport::Recording(Some(anchor)) if self.anchors.last() != Some(&anchor) => self.anchors.push(anchor),
            Transport::Recording(_) | Transport::Other => {}
        }
    }

    fn waits_on_a_pass(&self) -> bool {
        !self.refused && self.passes_joined < self.passes_ended
    }

    fn passes_to_join(&mut self, project: &Project, sample_rate: u32) -> Vec<SungPass> {
        if !self.waits_on_a_pass() {
            return Vec::new();
        }
        let placed = self.placed(project, sample_rate);
        let up_to = over_by_now(placed.len(), self.passes_ended);
        let (to_join, joined) = not_yet_joined(placed, self.passes_joined, up_to);
        self.passes_joined = joined;
        to_join
    }

    fn placed(&self, project: &Project, sample_rate: u32) -> Vec<SungPass> {
        let heard = match self.held_at {
            Some(held_at) => after_the_count_in(&self.blocks, &self.anchors, held_at),
            None => &self.blocks,
        };
        passes_sung(heard, self.listening.info().sample_rate, &self.anchors, cycle_frames(project, sample_rate))
    }
}

fn over_by_now(passes_placed: usize, passes_ended: usize) -> usize {
    passes_placed.saturating_sub(1).min(passes_ended)
}

fn not_yet_joined(mut placed: Vec<SungPass>, joined: usize, up_to: usize) -> (Vec<SungPass>, usize) {
    placed.truncate(up_to);
    let to_join = placed.split_off(joined.min(placed.len()));
    (to_join, joined.max(up_to))
}

pub(crate) fn mic_heard(lately: HeardLately, project: &Project) -> MicHeard {
    MicHeard { level: lately.level, pitch: lately.pitch.map(|pitch| heard_note(pitch, project, project.key_snap())) }
}

fn cycle_frames(project: &Project, sample_rate: u32) -> Range<u64> {
    if !project.cycling().is_on() {
        return NEVER_WRAPS;
    }
    let clock = project.clock(sample_rate);
    let (start, end) = project.loop_range();
    clock.frame_at(start)..clock.frame_at(end)
}
