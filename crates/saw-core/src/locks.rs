use std::fmt;

use crate::notation::{join_with_and, quoted_name};
use crate::session::{Proposal, Variation};
use crate::{Clip, Project, Track, TrackId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptOut {
    pub tracks: Vec<String>,
}

impl fmt::Display for KeptOut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<String> = self.tracks.iter().map(|name| quoted_name(name)).collect();
        let (it, is) = if names.len() == 1 { ("it", "it is") } else { ("them", "they are") };
        write!(
            f,
            "the user keeps AI out of {}: leave {it} as {is}, and make any change again without {it}",
            join_with_and(&names)
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Locks {
    tracks: Vec<TrackId>,
}

impl Locks {
    pub fn none() -> Locks {
        Locks { tracks: Vec::new() }
    }

    pub fn keeps_out(&self, track: TrackId) -> bool {
        self.tracks.contains(&track)
    }
}

impl Project {
    pub fn locks(&self) -> Locks {
        Locks { tracks: self.tracks().iter().filter(|track| track.locked).map(|track| track.id).collect() }
    }

    pub fn locked_tracks(&self) -> Vec<&Track> {
        let locks = self.locks();
        self.tracks().iter().filter(|track| locks.keeps_out(track.id)).collect()
    }

    pub(crate) fn kept_out_among(&self, tracks: impl IntoIterator<Item = TrackId>) -> Option<KeptOut> {
        let locks = self.locks();
        let kept_out = tracks.into_iter().filter(|&track| locks.keeps_out(track)).filter_map(|track| self.track_with(track));
        kept_out_of(kept_out.map(|track| track.name.clone()).collect())
    }

    pub fn kept_out_in_words(&self) -> String {
        let names: Vec<String> = self.locked_tracks().iter().map(|track| quoted_name(&track.name)).collect();
        if names.is_empty() {
            return String::new();
        }
        let them = if names.len() == 1 { "it" } else { "them" };
        format!(
            "The user keeps AI out of {}: read {them}, change nothing on {them}. Only the user's Keep AI Out switch lets AI back in; asked to change {them}, say so.\n",
            join_with_and(&names)
        )
    }

    fn as_kept(&self, track: TrackId) -> Option<(&Track, Vec<Option<&Clip>>)> {
        let found = self.track_with(track)?;
        Some((found, found.placements.iter().map(|placed| self.clip(placed.clip)).collect()))
    }
}

fn kept_out_of(names: Vec<String>) -> Option<KeptOut> {
    (!names.is_empty()).then_some(KeptOut { tracks: names })
}

pub(crate) fn kept_out_changed(before: &Project, after: &Project) -> Option<KeptOut> {
    let changed = before
        .locked_tracks()
        .into_iter()
        .filter(|track| before.as_kept(track.id) != after.as_kept(track.id))
        .map(|track| track.name.clone())
        .collect();
    kept_out_of(changed)
}

pub(crate) fn kept_out_proposed(project: &Project, variation: &Variation, open: Option<&Proposal>) -> Option<KeptOut> {
    let held_open = |part| open.is_some_and(|open| open.all_parts().any(|held| held == part));
    let proposed = project
        .locked_tracks()
        .into_iter()
        .filter(|track| variation.parts.iter().any(|part| part.track == track.id && !held_open(part)))
        .map(|track| track.name.clone())
        .collect();
    kept_out_of(proposed)
}

#[cfg(test)]
mod tests {
    use super::{KeptOut, kept_out_changed};
    use crate::{Command, Project, TimeSignature};

    fn kept_out_synth() -> Project {
        let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
        let synth = project.tracks()[0].id;
        project.apply(Command::SetTrackLocked { track: synth, locked: true }).unwrap();
        project
    }

    #[test]
    fn a_step_that_would_let_ai_back_in_changes_the_kept_out_track_so_ai_cannot_take_it() {
        let before = kept_out_synth();
        let mut after = before.clone();
        after.apply(Command::SetTrackLocked { track: before.tracks()[0].id, locked: false }).unwrap();

        assert_eq!(kept_out_changed(&before, &after), Some(KeptOut { tracks: vec!["Synth".to_string()] }));
    }

    #[test]
    fn a_track_not_kept_out_is_never_named() {
        let before = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
        let mut after = before.clone();
        after.apply(Command::RenameTrack { track: before.tracks()[0].id, name: "Lead".to_string() }).unwrap();

        assert_eq!(kept_out_changed(&before, &after), None);
    }

    #[test]
    fn several_tracks_kept_out_are_named_together() {
        let kept_out = KeptOut { tracks: vec!["Keys".to_string(), "Vox".to_string()] };

        assert_eq!(kept_out.to_string(), "the user keeps AI out of \"Keys\" and \"Vox\": leave them as they are, and make any change again without them");
    }
}
