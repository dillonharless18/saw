use std::ops::Range;

use crate::commands::bar_number;
use crate::cut::{Cut, cuts_over};
use crate::{AudioSource, ClipChange, Clip, ClipPlacement, Command, CommandError, NoteRef, Project, TrackId, TrackKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickedAudio {
    pub file: String,
    pub frames: u64,
    pub rate: u32,
}

impl PickedAudio {
    pub fn clip_name(&self) -> String {
        let file_name = self.file.rsplit('/').next().unwrap_or(&self.file);
        match file_name.rsplit_once('.') {
            Some((stem, _)) if !stem.is_empty() => stem.to_string(),
            _ => file_name.to_string(),
        }
    }
}

impl<'a> ClipChange<'a> {
    pub fn with_audio(self, picked: Option<&'a PickedAudio>) -> ClipChange<'a> {
        match self {
            ClipChange::Import { track, bar, .. } => ClipChange::Import { track, bar, audio: picked },
            other => other,
        }
    }
}

impl From<PickedAudio> for AudioSource {
    fn from(picked: PickedAudio) -> Self {
        AudioSource { file: picked.file, start_frame: 0, frames: picked.frames, rate: picked.rate, trimmed_frames: 0 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioOnto {
    Track(TrackId),
    NewTrack(String),
}

pub(crate) struct AudioImport {
    pub(crate) onto: AudioOnto,
    pub(crate) start_tick: u64,
    pub(crate) clip: Clip,
    pub(crate) landing: AudioLanding,
}

impl AudioImport {
    pub(crate) fn into_command(self) -> Command {
        Command::PlaceAudio { onto: self.onto, start_tick: self.start_tick, clip: self.clip }
    }
}

pub(crate) struct AudioLanding {
    pub(crate) span: Range<u64>,
    pub(crate) cuts: Vec<Cut>,
}

impl Project {
    pub fn bars_to_hold(&self, picked: &PickedAudio) -> u32 {
        let ticks = self.ticks_reaching_frame(picked.frames, picked.rate);
        let ticks_per_bar = self.time_signature.ticks_per_bar();
        ticks.div_ceil(ticks_per_bar).max(1) as u32
    }

    pub(crate) fn ticks_reaching_frame(&self, frame: u64, rate: u32) -> u64 {
        let ticks = self.tick_at_frame(frame, rate);
        if self.frame_at_tick(ticks, rate) < frame { ticks.saturating_add(1) } else { ticks }
    }

    pub fn audio_placed(&self, onto: Option<TrackId>, bar: u32, picked: &PickedAudio) -> Result<Command, CommandError> {
        self.audio_import(onto, bar, picked).map(AudioImport::into_command)
    }

    pub(crate) fn audio_import(&self, onto: Option<TrackId>, bar: u32, picked: &PickedAudio) -> Result<AudioImport, CommandError> {
        let start_tick = self.audio_start_tick(bar)?;
        let length_ticks = u64::from(self.bars_to_hold(picked)) * self.time_signature.ticks_per_bar();
        let onto = match onto {
            Some(track) => AudioOnto::Track(track),
            None => AudioOnto::NewTrack(self.next_track_name(TrackKind::Audio.track_name())),
        };
        let clip = Clip::audio(length_ticks, picked.clone().into()).named(&picked.clip_name());
        let landing = self.audio_landing(&onto, start_tick, &clip)?;
        Ok(AudioImport { onto, start_tick, clip, landing })
    }

    pub(crate) fn audio_start_tick(&self, bar: u32) -> Result<u64, CommandError> {
        let past_the_end = CommandError::StartsPastTheEnd { bar, length_bars: self.length_bars };
        self.tick_of_bar(bar).filter(|tick| *tick < self.length_ticks()).ok_or(past_the_end)
    }

    fn audio_landing(&self, onto: &AudioOnto, start_tick: u64, clip: &Clip) -> Result<AudioLanding, CommandError> {
        if start_tick >= self.length_ticks() {
            return Err(CommandError::StartsPastTheEnd {
                bar: bar_number(start_tick, self.time_signature.ticks_per_bar()),
                length_bars: self.length_bars,
            });
        }
        let span = start_tick..start_tick + clip.length_ticks;
        let cuts = match onto {
            AudioOnto::NewTrack(_) => Vec::new(),
            AudioOnto::Track(track) => {
                let on = self.track_with(*track).ok_or(CommandError::UnknownTrack(*track))?;
                if on.sound().is_some() {
                    return Err(CommandError::AudioOnAnInstrument { clip: clip.name().to_string(), track: on.name.clone() });
                }
                cuts_over(&self.placed_on(on), span.clone())
            }
        };
        Ok(AudioLanding { span, cuts })
    }

    pub(crate) fn place_audio(&mut self, onto: AudioOnto, start_tick: u64, clip: Clip) -> Result<(Vec<NoteRef>, Command), CommandError> {
        let landing = self.audio_landing(&onto, start_tick, &clip)?;
        let placed = |id| ClipPlacement::at(id, landing.span.start);
        match onto {
            AudioOnto::Track(track) => self.place_new_clip(track, &landing.cuts, clip, placed),
            AudioOnto::NewTrack(name) => {
                let track = self.add_empty_audio_track_named(&name)?;
                self.place_new_clip(track, &[], clip, placed)?;
                Ok((Vec::new(), Command::RemoveTrack { track }))
            }
        }
    }
}
