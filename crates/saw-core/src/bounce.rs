use crate::commands::Applied;
use crate::{
    Clip, ClipContent, ClipPlacement, Command, CommandError, Output, Pan, PickedAudio, Project, REST_VOLUME, Strip, TimeSignature, Track, TrackAutomation, TrackColour, TrackId, TrackKind,
    TrackSetting, first_free_track_name,
};

const BOUNCED_ENDING: &str = " (audio)";
const BAR_1: u32 = 1;

#[derive(Debug, Clone, PartialEq)]
pub struct BounceSource {
    track: Track,
    clips: Vec<(ClipPlacement, Clip)>,
    tempo_bpm: f64,
    time_signature: TimeSignature,
    length_bars: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NothingToBounce {
    UnknownTrack,
    Empty,
}

impl Track {
    fn before_its_fader(&self) -> Track {
        Track {
            strip: Strip { muted: false, soloed: false, volume: REST_VOLUME, pan: Pan::CENTRE, sends: Vec::new(), ..self.strip.clone() },
            output: Output::Master,
            automation: TrackAutomation::default(),
            ..self.clone()
        }
    }

    fn as_a_source(&self) -> Track {
        Track { name: String::new(), colour: TrackColour::FIRST, folded: false, shown_on_others: true, shows_others: true, ..self.before_its_fader() }
    }

    fn bounced_from(&self, id: TrackId, name: String, clip: ClipPlacement) -> Track {
        let fresh = Track::new(id, &name, TrackKind::Audio, self.colour);
        Track {
            placements: vec![clip],
            strip: Strip { effects: Vec::new(), effects_on: Vec::new(), effect_slots: Vec::new(), ..self.strip.clone() },
            output: self.output,
            automation: self.automation.clone(),
            pans_as_an_instrument: self.pans_as_an_instrument || self.takes_notes(),
            ..fresh
        }
    }
}

impl Project {
    pub fn track_bounced(&self, track: TrackId) -> Project {
        let mut alone = self.track_alone(track);
        alone.tracks = alone.tracks.iter().map(Track::before_its_fader).collect();
        alone
    }

    pub fn bounce_source(&self, track: TrackId) -> Result<BounceSource, NothingToBounce> {
        let found = self.track_with(track).ok_or(NothingToBounce::UnknownTrack)?;
        if self.clips_placed_on(found).all(|(_, clip)| holds_nothing(clip)) {
            return Err(NothingToBounce::Empty);
        }
        Ok(BounceSource {
            track: found.as_a_source(),
            clips: self.clips_placed_on(found).map(|(placed, clip)| (*placed, clip.clone())).collect(),
            tempo_bpm: self.tempo_bpm,
            time_signature: self.time_signature,
            length_bars: self.length_bars,
        })
    }

    pub fn bounce_name(&self, track: TrackId) -> Option<String> {
        let name = &self.track_with(track)?.name;
        Some(first_free_track_name(name, BOUNCED_ENDING, |taken| self.tracks.iter().any(|t| t.name == taken)))
    }

    pub fn bounce_placed(&self, of: TrackId, audio: &PickedAudio) -> Result<Vec<Command>, CommandError> {
        let name = self.bounce_name(of).ok_or(CommandError::UnknownTrack(of))?;
        let song_end = self.frame_at_tick(self.length_ticks(), audio.rate);
        let clip = ringing_out_from(self.audio_import(None, BAR_1, audio)?.clip.named(&name), song_end);
        Ok(vec![
            Command::PlaceBounce { of, name, clip },
            Command::SetTrackSetting { track: of, setting: TrackSetting::Soloed(false) },
            Command::SetTrackSetting { track: of, setting: TrackSetting::Muted(true) },
        ])
    }

    pub(crate) fn place_bounce(&mut self, of: TrackId, name: String, clip: Clip) -> Result<Applied, CommandError> {
        let index = self.track_index(of)?;
        let added = self.add_empty_audio_track_named(&name)?;
        let empty = self.tracks.remove(self.track_index(added)?);
        let clip = self.add_clip(clip);
        let bounced = self.tracks[index].bounced_from(added, empty.name, ClipPlacement::at(clip, 0));
        self.tracks.insert(index + 1, bounced);
        Ok((Vec::new(), Command::RemoveTrack { track: added }))
    }

    pub(crate) fn rings_out_until(&self, placement: &ClipPlacement, clip: &Clip, project_end: u64) -> u64 {
        if self.rings_on_past(placement, clip, project_end) { u64::MAX } else { project_end }
    }

    fn rings_on_past(&self, placement: &ClipPlacement, clip: &Clip, project_end: u64) -> bool {
        let Some(source) = clip.audio_source() else { return false };
        let Some(rings_out_from) = source.rings_out_from else { return false };
        let clock = self.clock(source.rate);
        let heard_for_by_the_end = clock.frame_at(project_end).saturating_sub(clock.frame_at(placement.start_tick));
        placement.start_tick < project_end && source.first_frame_heard().saturating_add(heard_for_by_the_end) >= rings_out_from
    }
}

fn ringing_out_from(clip: Clip, song_end: u64) -> Clip {
    match clip.content {
        ClipContent::Audio(source) => Clip { content: ClipContent::Audio(source.ringing_out_from(Some(song_end))), ..clip },
        ClipContent::Midi { .. } => clip,
    }
}

fn holds_nothing(clip: &Clip) -> bool {
    match &clip.content {
        ClipContent::Midi { notes } => notes.is_empty(),
        ClipContent::Audio(_) => false,
    }
}
