use std::collections::BTreeSet;

use crate::{Clip, Project};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MissingAudio(BTreeSet<String>);

impl MissingAudio {
    pub fn none() -> Self {
        Self::default()
    }

    pub fn of(files: impl IntoIterator<Item = String>) -> Self {
        Self(files.into_iter().collect())
    }

    pub fn silences(&self, clip: &Clip) -> bool {
        clip.audio_source().is_some_and(|source| self.0.contains(&source.file))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

struct SilentClip<'a> {
    name: &'a str,
    file: &'a str,
}

impl SilentClip<'_> {
    fn named_with_its_file(&self) -> String {
        format!("“{}” ({})", self.name, self.file)
    }
}

fn listed(clips: &[SilentClip]) -> String {
    clips.iter().map(SilentClip::named_with_its_file).collect::<Vec<_>>().join(", ")
}

fn silent_clips<'a>(project: &'a Project, missing: &'a MissingAudio) -> Vec<SilentClip<'a>> {
    let mut named = BTreeSet::new();
    project
        .tracks()
        .iter()
        .flat_map(|track| project.clips_on(track))
        .filter(|on| missing.silences(on.clip) && named.insert(on.placement.clip))
        .filter_map(|on| Some(SilentClip { name: on.clip.name(), file: &on.clip.audio_source()?.file }))
        .collect()
}

struct NoticeWords {
    silent_alone: &'static str,
    silent_together: &'static str,
    put_back_and: &'static str,
}

fn notice(clips: &[SilentClip], words: NoticeWords) -> Option<String> {
    let NoticeWords { silent_alone, silent_together, put_back_and } = words;
    match clips {
        [] => None,
        [only] => Some(format!(
            "The audio clip “{}” is {silent_alone}: its file {} is missing or cannot be read. Put it back in the project folder and {put_back_and}.",
            only.name, only.file
        )),
        many => Some(format!(
            "{} audio clips are {silent_together} because their files are missing or cannot be read: {}. Put them back in the project folder and {put_back_and}.",
            many.len(),
            listed(many)
        )),
    }
}

pub fn missing_audio_notice(project: &Project, missing: &MissingAudio) -> Option<String> {
    let words = NoticeWords { silent_alone: "silent", silent_together: "silent", put_back_and: "open the project again" };
    notice(&silent_clips(project, missing), words)
}

pub fn missing_audio_in_export_notice(project: &Project, missing: &MissingAudio) -> Option<String> {
    let words = NoticeWords { silent_alone: "silent in its stem and in the mix", silent_together: "silent in their stems and in the mix", put_back_and: "export again" };
    notice(&silent_clips(project, missing), words)
}

pub fn missing_audio_in_bounce_notice(project: &Project, missing: &MissingAudio) -> Option<String> {
    let words = NoticeWords { silent_alone: "not there to bounce", silent_together: "not there to bounce", put_back_and: "bounce again" };
    notice(&silent_clips(project, missing), words)
}

pub fn missing_audio_in_song_wav_notice(project: &Project, missing: &MissingAudio) -> Option<String> {
    let words = NoticeWords { silent_alone: "silent in the song's WAV", silent_together: "silent in the song's WAV", put_back_and: "export again" };
    notice(&silent_clips(project, missing), words)
}
