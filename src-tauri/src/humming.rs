use std::ops::Range;
use std::path::PathBuf;

use saw_core::{BeatboxedPass, HitSound, LandedBeatbox, Note, Project, RecordInput, TaughtSounds, Track, TrackId, beatboxed_pass, heard_note, hummed_pass};
use saw_engine::{
    CapturedBlock, after_the_count_in, Heard as HeardLately, Listening, MicState, MonoSound, SungPass, VoiceInput, WhenHeard, heard_lately, passes_sung, taught_sounds_in,
};
use serde::Serialize;

use tauri::AppHandle;

use crate::teaching::{Phrase, TeachingAnswer};
use crate::teaching_rules::Aim;
use crate::{AppState, files, track_of};

const NEVER_WRAPS: Range<u64> = 0..u64::MAX;

pub(crate) struct Voice {
    input: Box<dyn VoiceInput + Send>,
    take: Option<VoiceTake>,
    phrase: Option<Phrase>,
    saw_folder: Option<PathBuf>,
    beatbox_landed: Option<BeatboxLanded>,
    take_to_fix: Option<TakeToFix>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VoiceTakeKind {
    Hum,
    Beatbox,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Listens {
    Hum,
    Beatbox(TaughtSounds),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct HitsCounted {
    pub(crate) hits: usize,
    pub(crate) unclear: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BeatboxLanded {
    pub(crate) track: TrackId,
    pub(crate) hits: HitsCounted,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct PassesHeard {
    pub(crate) passes: Vec<PassHeard>,
    pub(crate) hits: Option<HitsCounted>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PassHeard {
    Played(Vec<Note>),
    Beatboxed(BeatboxPassHeard),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BeatboxPassHeard {
    pub(crate) pass: BeatboxedPass,
    pub(crate) hits: Vec<TakeHit>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TakeHit {
    pub(crate) sound: HitSound,
    pub(crate) clip: MonoSound,
    pub(crate) seconds: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TakeToFix {
    pub(crate) track: TrackId,
    pub(crate) passes: Vec<LandedBeatbox>,
    pub(crate) hits: Vec<TakeHit>,
}

pub(crate) struct VoiceTake {
    listens: Listens,
    hits: HitsCounted,
    listening: Listening,
    blocks: Vec<CapturedBlock>,
    anchors: Vec<WhenHeard>,
    held_at: Option<u64>,
    refused: bool,
    passes_ended: usize,
    passes_joined: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TakeMoment {
    CountingIn(Option<WhenHeard>),
    Recording(Option<WhenHeard>),
    NoTake,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Heard {
    Listening,
    RefusedJustNow,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum VoiceTakeEnded {
    Passes(PassesHeard),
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
    Teaching,
    Failed(String),
}

pub(crate) fn taught_sounds_kept_for(app: &AppHandle, state: &AppState) {
    let Some(folder) = files::config_folder(app) else { return eprintln!("beatbox takes use the starting guesses: SAW's folder is not known") };
    match state.voice.lock() {
        Ok(mut voice) => voice.taught_sounds_kept_in(folder),
        Err(_) => eprintln!("beatbox takes use the starting guesses: the voice lock is poisoned"),
    }
}

pub(crate) fn voice_take_onto(project: &Project, track: TrackId) -> Option<VoiceTakeKind> {
    if project.record_input() != RecordInput::Voice {
        return None;
    }
    let sound = track_of(project, track).and_then(Track::sound)?;
    Some(if sound.is_kit() { VoiceTakeKind::Beatbox } else { VoiceTakeKind::Hum })
}

pub(crate) fn heard_passes(passes: &[SungPass], listens: &Listens, project: &Project, track: TrackId, sample_rate: u32) -> PassesHeard {
    let Some(track) = track_of(project, track) else { return PassesHeard::default() };
    match listens {
        Listens::Hum => PassesHeard {
            passes: passes.iter().map(|pass| PassHeard::Played(hummed_pass(&pass.heard(), sample_rate, project, track, project.key_snap()))).collect(),
            hits: None,
        },
        Listens::Beatbox(taught) => {
            let beatboxed: Vec<BeatboxPassHeard> = passes.iter().map(|pass| beatbox_pass_heard(pass, sample_rate, project, taught)).collect();
            let hits = beatboxed.iter().fold(HitsCounted::default(), |counted, heard| counted.and(heard.pass.notes.len(), heard.pass.unclear));
            PassesHeard { passes: beatboxed.into_iter().map(PassHeard::Beatboxed).collect(), hits: Some(hits) }
        }
    }
}

fn beatbox_pass_heard(pass: &SungPass, sample_rate: u32, project: &Project, taught: &TaughtSounds) -> BeatboxPassHeard {
    let mut heard = pass.hits_heard_with_clips();
    heard.sort_by_key(|(placed, _)| placed.start_frame);
    let placed: Vec<_> = heard.iter().map(|(placed, _)| *placed).collect();
    let hits = heard
        .into_iter()
        .map(|(placed, clip)| TakeHit { sound: placed.sound, clip, seconds: placed.start_frame as f32 / sample_rate as f32 })
        .collect();
    BeatboxPassHeard { pass: beatboxed_pass(&placed, sample_rate, project, taught), hits }
}

pub(crate) fn listens_for(take: VoiceTakeKind, saw_folder: Option<PathBuf>) -> Listens {
    match take {
        VoiceTakeKind::Hum => Listens::Hum,
        VoiceTakeKind::Beatbox => Listens::Beatbox(taught_sounds(saw_folder)),
    }
}

fn taught_sounds(saw_folder: Option<PathBuf>) -> TaughtSounds {
    let Some(folder) = saw_folder else { return TaughtSounds::default() };
    let kept = taught_sounds_in(&folder);
    if let Some(why) = &kept.refused {
        eprintln!("a beatbox take uses the starting guesses: {why}");
    }
    kept.taught
}

impl PassesHeard {
    pub(crate) fn played(notes: Vec<Note>) -> PassesHeard {
        PassesHeard { passes: vec![PassHeard::Played(notes)], hits: None }
    }
}

impl HitsCounted {
    fn and(self, hits: usize, unclear: usize) -> HitsCounted {
        HitsCounted { hits: self.hits + hits, unclear: self.unclear + unclear }
    }

    fn with(self, more: HitsCounted) -> HitsCounted {
        self.and(more.hits, more.unclear)
    }
}

impl Voice {
    pub(crate) fn from(input: Box<dyn VoiceInput + Send>) -> Self {
        Self { input, take: None, phrase: None, saw_folder: None, beatbox_landed: None, take_to_fix: None }
    }

    pub(crate) fn taught_sounds_kept_in(&mut self, saw_folder: PathBuf) {
        self.saw_folder = Some(saw_folder);
    }

    pub(crate) fn listens(&self) -> Option<&Listens> {
        self.take.as_ref().map(|take| &take.listens)
    }

    pub(crate) fn beatbox_landed(&self) -> Option<BeatboxLanded> {
        self.beatbox_landed
    }

    pub(crate) fn beatbox_pass_landed(&mut self, track: TrackId, landed: LandedBeatbox, hits: Vec<TakeHit>) {
        let take = self.take_to_fix.take().filter(|take| take.track == track);
        let TakeToFix { passes, hits: hits_before, .. } = take.unwrap_or(TakeToFix { track, passes: Vec::new(), hits: Vec::new() });
        let hits = after(&hits_before, hits);
        self.take_to_fix = Some(TakeToFix { track, passes: [passes, vec![landed]].concat(), hits: [hits_before, hits].concat() });
    }

    pub(crate) fn take_to_fix(&self) -> Option<&TakeToFix> {
        self.take_to_fix.as_ref()
    }

    pub(crate) fn take_fixed(&mut self) -> Option<TakeToFix> {
        self.take_to_fix.take()
    }

    pub(crate) fn relanded(&mut self, track: TrackId, unclear: usize) {
        if let Some(landed) = self.beatbox_landed.as_mut().filter(|landed| landed.track == track) {
            landed.hits.unclear = unclear;
        }
    }

    pub(crate) fn landed(&mut self, track: TrackId, hits: Option<HitsCounted>) {
        if let Some(hits) = hits {
            self.beatbox_landed = (hits.hits > 0).then_some(BeatboxLanded { track, hits });
        }
    }

    pub(crate) fn counted(&mut self, hits: Option<HitsCounted>) -> Option<HitsCounted> {
        let hits = hits?;
        Some(self.take.as_mut().map_or(hits, |take| {
            take.hits = take.hits.with(hits);
            take.hits
        }))
    }

    pub(crate) fn mic_name(&self) -> Option<String> {
        self.input.name()
    }

    pub(crate) fn is_taking(&self) -> bool {
        self.take.is_some()
    }

    pub(crate) fn saw_folder(&self) -> Option<PathBuf> {
        self.saw_folder.clone()
    }

    pub(crate) fn start(&mut self, listens: Listens) -> Result<(), NotStarted> {
        if self.input.name().is_none() {
            return Err(NotStarted::NoMicrophone);
        }
        if self.phrase.is_some() {
            return Err(NotStarted::Teaching);
        }
        let listening = self.input.open().map_err(NotStarted::Failed)?;
        self.take = Some(VoiceTake::listening_to(listening, listens));
        self.beatbox_landed = None;
        self.take_to_fix = None;
        Ok(())
    }

    pub(crate) fn start_teaching(&mut self, aim: Aim) -> Result<TeachingAnswer, String> {
        if self.take.is_some() {
            return Ok(TeachingAnswer::Recording);
        }
        if self.input.name().is_none() {
            return Ok(TeachingAnswer::NoMicrophone);
        }
        let listening = self.input.open()?;
        self.phrase = Some(Phrase::listening_to(listening, aim));
        Ok(TeachingAnswer::Listening)
    }

    pub(crate) fn end_teaching(&mut self) -> Option<Phrase> {
        self.phrase.take()
    }

    pub(crate) fn drop_the_take(&mut self) {
        self.take = None;
        self.beatbox_landed = None;
        self.take_to_fix = None;
    }

    pub(crate) fn hear(&mut self, moment: TakeMoment) -> Heard {
        if let Some(phrase) = self.phrase.as_mut() {
            phrase.hear();
        }
        let Some(take) = self.take.as_mut() else { return Heard::Listening };
        take.blocks.extend(take.listening.read());
        take.anchored(moment);
        if take.refused || take.listening.mic() != MicState::Refused {
            return Heard::Listening;
        }
        take.refused = true;
        Heard::RefusedJustNow
    }

    pub(crate) fn heard_lately(&self) -> Option<HeardLately> {
        let take = self.take.as_ref().filter(|take| !take.refused)?;
        let lately = heard_lately(&take.blocks, take.listening.info().sample_rate);
        Some(match take.listens {
            Listens::Hum => lately,
            Listens::Beatbox(_) => HeardLately { pitch: None, ..lately },
        })
    }

    pub(crate) fn end(&mut self) -> Option<VoiceTake> {
        self.take.take()
    }

    pub(crate) fn pass_ended(&mut self) {
        if let Some(take) = self.take.as_mut() {
            take.passes_ended += 1;
        }
    }

    pub(crate) fn waits_on_a_pass(&self) -> bool {
        self.take.as_ref().is_some_and(VoiceTake::waits_on_a_pass)
    }

    pub(crate) fn passes_to_join(&mut self, project: &Project, sample_rate: u32) -> Option<(Vec<SungPass>, Listens)> {
        self.take.as_mut().map(|take| (take.passes_to_join(project, sample_rate), take.listens.clone()))
    }
}

impl VoiceTake {
    fn listening_to(listening: Listening, listens: Listens) -> Self {
        Self { listens, hits: HitsCounted::default(), listening, blocks: Vec::new(), anchors: Vec::new(), held_at: None, refused: false, passes_ended: 0, passes_joined: 0 }
    }

    pub(crate) fn ended(mut self, project: &Project, track: TrackId, sample_rate: u32) -> VoiceTakeEnded {
        self.blocks.extend(self.listening.read());
        if self.refused {
            self.listening.close();
            return VoiceTakeEnded::Refused;
        }
        let placed = self.placed(project, sample_rate);
        self.listening.close();
        let every_pass = placed.len();
        let (to_join, _) = not_yet_joined(placed, self.passes_joined, every_pass);
        let heard = heard_passes(&to_join, &self.listens, project, track, sample_rate);
        VoiceTakeEnded::Passes(PassesHeard { hits: heard.hits.map(|hits| self.hits.with(hits)), ..heard })
    }

    fn anchored(&mut self, moment: TakeMoment) {
        match moment {
            TakeMoment::CountingIn(held) => self.held_at = self.held_at.or(held.map(|held| held.frame)),
            TakeMoment::Recording(Some(anchor)) if self.anchors.last() != Some(&anchor) => self.anchors.push(anchor),
            TakeMoment::Recording(_) | TakeMoment::NoTake => {}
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

const BETWEEN_PASSES_SECONDS: f32 = 0.5;

fn after(before: &[TakeHit], pass: Vec<TakeHit>) -> Vec<TakeHit> {
    let Some(last) = before.iter().map(|hit| hit.seconds).reduce(f32::max) else { return pass };
    let first = pass.iter().map(|hit| hit.seconds).fold(f32::INFINITY, f32::min);
    let shift = last + BETWEEN_PASSES_SECONDS - first;
    pass.into_iter().map(|hit| TakeHit { seconds: hit.seconds + shift, ..hit }).collect()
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

#[cfg(test)]
mod tests {
    use saw_core::HitSound;
    use saw_engine::MonoSound;

    use super::{TakeHit, after};

    fn hit(seconds: f32) -> TakeHit {
        TakeHit { sound: HitSound { brightness: 60.0, low_share: 1.0, high_share: 0.0, noisiness: 0.0, decay: 0.2 }, clip: MonoSound { samples: vec![], rate: 48_000 }, seconds }
    }

    fn seconds(hits: &[TakeHit]) -> Vec<f32> {
        hits.iter().map(|hit| hit.seconds).collect()
    }

    #[test]
    fn a_takes_next_pass_is_shown_after_the_one_before_not_over_it() {
        assert_eq!(seconds(&after(&[], vec![hit(2.0), hit(2.5)])), [2.0, 2.5]);
        assert_eq!(seconds(&after(&[hit(2.0), hit(3.0)], vec![hit(2.0), hit(2.25)])), [3.5, 3.75]);
    }
}
