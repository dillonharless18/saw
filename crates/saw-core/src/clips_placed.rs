use std::collections::{HashMap, HashSet};

use crate::{ClipId, ClipPlacement, Sound, Track};

#[derive(Debug)]
pub(crate) struct ClipsPlaced {
    first: HashMap<ClipId, ClipPlacement>,
    sounds: HashMap<ClipId, Sound>,
}

impl ClipsPlaced {
    pub(crate) fn of(tracks: &[Track], clips: impl IntoIterator<Item = ClipId>) -> ClipsPlaced {
        let wanted: HashSet<ClipId> = clips.into_iter().collect();
        let mut first: HashMap<ClipId, ClipPlacement> = HashMap::with_capacity(wanted.len());
        let mut sounds: HashMap<ClipId, Sound> = HashMap::with_capacity(wanted.len());
        for track in tracks {
            let sound = track.sound();
            for placed in track.placements.iter().filter(|placed| wanted.contains(&placed.clip)) {
                first.entry(placed.clip).and_modify(|held| *held = earlier_of(*held, *placed)).or_insert(*placed);
                if let Some(sound) = sound {
                    sounds.entry(placed.clip).and_modify(|held| *held = Sound::strictest_of([*held, sound].into_iter())).or_insert(sound);
                }
            }
        }
        ClipsPlaced { first, sounds }
    }

    pub(crate) fn first_placement(&self, clip: ClipId) -> ClipPlacement {
        self.first.get(&clip).copied().unwrap_or(ClipPlacement::at(clip, 0))
    }

    pub(crate) fn sound_of(&self, clip: ClipId) -> Sound {
        self.sounds.get(&clip).copied().unwrap_or_default()
    }
}

fn earlier_of(held: ClipPlacement, placed: ClipPlacement) -> ClipPlacement {
    if placed.start_tick < held.start_tick { placed } else { held }
}

#[cfg(test)]
mod tests {
    use super::ClipsPlaced;
    use crate::{Clip, ClipPlacement, Project, Sound, TimeSignature};

    const BAR: u64 = 3_840;

    #[test]
    fn a_clip_is_found_at_its_earliest_placement_on_any_track_and_the_first_placed_wins_a_tie() {
        let mut p = Project::new(120.0, TimeSignature::new(4, 4));
        let clip = p.add_clip(Clip::midi(BAR, Vec::new()));
        let upper = p.add_track("Upper");
        let lower = p.add_track("Lower");
        p.place_clip(upper, clip, 3 * BAR);
        p.place(upper, ClipPlacement { offset_ticks: 1, ..ClipPlacement::at(clip, BAR) });
        p.place(upper, ClipPlacement { offset_ticks: 3, ..ClipPlacement::at(clip, BAR) });
        p.place(lower, ClipPlacement { offset_ticks: 2, ..ClipPlacement::at(clip, BAR) });
        p.place_clip(lower, clip, 2 * BAR);

        let placed = ClipsPlaced::of(p.tracks(), [clip]);

        assert_eq!(placed.first_placement(clip), ClipPlacement { offset_ticks: 1, ..ClipPlacement::at(clip, BAR) });
    }

    #[test]
    fn a_clip_on_no_track_is_found_at_tick_0_playing_the_synth() {
        let mut p = Project::new(120.0, TimeSignature::new(4, 4));
        let clip = p.add_clip(Clip::midi(BAR, Vec::new()));

        let placed = ClipsPlaced::of(p.tracks(), [clip]);

        assert_eq!((placed.first_placement(clip), placed.sound_of(clip)), (ClipPlacement::at(clip, 0), Sound::Synth));
    }

    #[test]
    fn each_clip_asked_for_is_played_with_the_kit_if_a_kit_track_holds_it_or_else_the_first_track_s_sound() {
        let mut p = Project::new(120.0, TimeSignature::new(4, 4));
        let bass = p.add_track_playing("Bass", Sound::Bass);
        let kit = p.add_track_playing("Kit", Sound::DrumKit);
        let pad = p.add_track_playing("Pad", Sound::WarmPad);
        let shared = p.add_clip(Clip::midi(BAR, Vec::new()));
        let only_bass = p.add_clip(Clip::midi(BAR, Vec::new()));
        let on_pad_and_bass = p.add_clip(Clip::midi(BAR, Vec::new()));
        p.place_clip(bass, shared, 0);
        p.place_clip(kit, shared, BAR);
        p.place_clip(bass, only_bass, 2 * BAR);
        p.place_clip(pad, on_pad_and_bass, 0);
        p.place_clip(bass, on_pad_and_bass, 3 * BAR);
        let clips = [shared, only_bass, on_pad_and_bass];

        let placed = ClipsPlaced::of(p.tracks(), clips);

        let sounds: Vec<Sound> = clips.iter().map(|clip| placed.sound_of(*clip)).collect();
        assert_eq!(sounds, [Sound::DrumKit, Sound::Bass, Sound::Bass]);
    }
}
