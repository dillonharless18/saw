use std::collections::BTreeSet;

use crate::{AudioSource, Project};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MissingAudio(BTreeSet<String>);

impl MissingAudio {
    pub fn none() -> Self {
        Self::default()
    }

    pub fn of(files: impl IntoIterator<Item = String>) -> Self {
        Self(files.into_iter().collect())
    }

    pub fn holds(&self, source: &AudioSource) -> bool {
        self.0.contains(&source.file)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

struct SilentClip<'a> {
    name: &'a str,
    file: &'a str,
}

fn silent_clips<'a>(project: &'a Project, missing: &'a MissingAudio) -> Vec<SilentClip<'a>> {
    project
        .tracks()
        .iter()
        .flat_map(|track| project.clips_on(track))
        .filter_map(|on| {
            let source = on.clip.audio_source().filter(|source| missing.holds(source))?;
            Some(SilentClip { name: on.clip.name(), file: &source.file })
        })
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
            many.iter().map(|clip| format!("“{}” ({})", clip.name, clip.file)).collect::<Vec<_>>().join(", ")
        )),
    }
}
