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
    project
        .tracks()
        .iter()
        .flat_map(|track| project.clips_on(track))
        .filter(|on| missing.silences(on.clip))
        .filter_map(|on| Some(SilentClip { name: on.clip.name(), file: &on.clip.audio_source()?.file }))
        .collect()
}

pub fn missing_audio_notice(project: &Project, missing: &MissingAudio) -> Option<String> {
    match silent_clips(project, missing).as_slice() {
        [] => None,
        [only] => Some(format!(
            "The audio clip “{}” is silent: its file {} is missing or cannot be read. Put it back in the project folder and open the project again.",
            only.name, only.file
        )),
        many => Some(format!(
            "{} audio clips are silent because their files are missing or cannot be read: {}. Put them back in the project folder and open the project again.",
            many.len(),
            listed(many)
        )),
    }
}

pub fn missing_audio_in_export_notice(project: &Project, missing: &MissingAudio) -> Option<String> {
    match silent_clips(project, missing).as_slice() {
        [] => None,
        [only] => Some(format!(
            "The audio clip “{}” is silent in its stem: its file {} is missing or cannot be read. Put it back in the project folder and export again.",
            only.name, only.file
        )),
        many => Some(format!(
            "{} audio clips are silent in their stems because their files are missing or cannot be read: {}. Put them back in the project folder and export again.",
            many.len(),
            listed(many)
        )),
    }
}
