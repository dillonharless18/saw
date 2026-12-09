use saw_core::{AudioSource, Clip, ClipChange, ClipId, Project, Session, Sound, TrackId, TrackKind};

use super::{BAR, BAR_9, C4, FOUR_BARS, four_four_bars_long, open_proposal_on, quarter_note};

pub struct Takes {
    pub session: Session,
    pub riff: ClipId,
    pub vocals: TrackId,
    pub verse: ClipId,
    pub chorus: ClipId,
}

pub fn source(file: &str) -> AudioSource {
    AudioSource { file: file.to_string(), start_frame: 4_410, frames: 705_600, rate: 44_100 }
}

fn verse_take() -> Clip {
    Clip::audio(FOUR_BARS, source("audio/verse.wav")).named("Verse take")
}

fn chorus_take() -> Clip {
    Clip::audio(FOUR_BARS, source("audio/chorus.wav")).named("Chorus take")
}

pub fn a_synth_and_two_takes() -> Takes {
    takes_and(|_, _| ())
}

pub fn takes_and(more: impl FnOnce(&mut Project, TrackId)) -> Takes {
    let mut project = four_four_bars_long(16);
    let synth = project.add_track_playing("Synth", Sound::Synth);
    let riff = project.add_clip(Clip::midi(BAR, vec![quarter_note(C4, 0)]).named("Riff"));
    project.place_clip(synth, riff, 0);
    let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
    let verse = project.add_clip(verse_take());
    let chorus = project.add_clip(chorus_take());
    project.place_clip(vocals, verse, 0);
    project.place_clip(vocals, chorus, BAR_9);
    more(&mut project, vocals);
    Takes { session: Session::new(project), riff, vocals, verse, chorus }
}

pub fn claude(takes: &mut Takes, change: ClipChange) -> Result<Vec<String>, String> {
    takes.session.change_clip(change).map(|made| made.changes).map_err(|refused| refused.to_string())
}

pub fn source_of(p: &Project, clip: ClipId) -> AudioSource {
    p.clip(clip).and_then(Clip::audio_source).cloned().expect("an audio clip")
}

pub fn open_proposal_id(takes: &mut Takes) -> u32 {
    open_proposal_on(&mut takes.session, "Synth", 3).id
}

pub fn proposal_open(takes: &Takes) -> Option<u32> {
    takes.session.proposal().map(|open| open.id)
}
