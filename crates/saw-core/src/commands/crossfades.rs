use std::collections::{HashMap, HashSet};

use crate::{AudioSource, Clip, ClipId, ClipPlacement, Fades, Project, Track, TrackId};

use super::{Applied, CommandError, CrossfadeTooLong, MaybeClipAt, TrackPlacements, clip_order_after, seconds_words};

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfadeJoin {
    pub next: ClipId,
    pub next_name: String,
    pub join_tick: u64,
    pub heard_frames: u64,
    pub longest_frames: u64,
    pub rate: u32,
    pub refused: Option<CommandError>,
}

#[derive(Clone, Copy)]
struct Placed<'a> {
    at: ClipPlacement,
    clip: &'a Clip,
    source: &'a AudioSource,
}

impl Placed<'_> {
    fn end_tick(&self) -> u64 {
        self.at.ticks_covered(self.clip.length_ticks).end
    }

    fn ticks_into_its_last_time_through(&self) -> u64 {
        let length = self.clip.length_ticks.max(1);
        match self.end_tick().saturating_sub(self.at.start_tick) {
            0 => 0,
            played => (played - 1) % length + 1,
        }
    }

    fn name(&self) -> String {
        self.clip.name().to_string()
    }
}

fn audio_placed<'a>(placements: &[ClipPlacement], clip_of: impl Fn(ClipId) -> Option<&'a Clip>) -> Vec<Placed<'a>> {
    let mut placed: Vec<Placed> = placements
        .iter()
        .filter_map(|at| {
            let clip = clip_of(at.clip)?;
            Some(Placed { at: *at, clip, source: clip.audio_source()? })
        })
        .collect();
    placed.sort_by_key(|each| each.at.start_tick);
    placed
}

fn next_after<'a>(placed: &[Placed<'a>], first: &Placed) -> Option<Placed<'a>> {
    placed.iter().find(|each| each.at.start_tick == first.end_tick() && each.at != first.at).copied()
}

fn crossfaded_into<'a>(placed: &[Placed<'a>], second: &Placed) -> Option<Placed<'a>> {
    placed.iter().find(|each| each.end_tick() == second.at.start_tick && each.at != second.at && each.source.crossfade_frames > 0).copied()
}

fn at_rate(frames: u64, from: u32, to: u32) -> u64 {
    u64::try_from(u128::from(frames) * u128::from(to) / u128::from(from.max(1))).unwrap_or(u64::MAX)
}

fn half_of(crossfade_frames: u64) -> u64 {
    crossfade_frames / 2
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Limit {
    HiddenAfter,
    HiddenBefore,
    FirstLasts { beside_a_fade: bool },
    SecondLasts { beside_a_fade: bool },
}

struct Reach {
    limits: [(u64, Limit); 4],
}

impl Reach {
    fn binding(&self) -> (u64, Limit) {
        *self.limits.iter().min_by_key(|(frames, _)| *frames).expect("four limits")
    }

    fn half(&self) -> u64 {
        self.binding().0
    }

    fn hidden(&self, which: Limit) -> u64 {
        self.limits.iter().find(|(_, limit)| *limit == which).map_or(0, |(frames, _)| *frames)
    }

    fn fitted(&self, crossfade_frames: u64) -> u64 {
        if half_of(crossfade_frames) <= self.half() { crossfade_frames } else { 2 * self.half() }
    }
}

impl Project {
    fn reach(&self, first: &Placed, second: &Placed, first_start: u64, second_end: u64) -> Reach {
        let (first_rate, second_rate) = (first.source.rate, second.source.rate);
        let frames_at = |ticks, rate| self.frame_at_tick(ticks, rate);
        let room = |placed: &Placed, ticks: u64, used: u64| placed.source.fade_room(frames_at(ticks, placed.source.rate)).saturating_sub(used);
        let last_time_through = first.ticks_into_its_last_time_through();
        let first_start_in_its_last_time_through = if first.end_tick() - first.at.start_tick > first.clip.length_ticks { 0 } else { first_start };
        let hidden_after = first.source.frames_after(frames_at(first.ticks_into_its_last_time_through(), first_rate));
        let hidden_before = at_rate(second.source.trimmed_frames, second_rate, first_rate);
        let second_room = at_rate(room(second, second.clip.length_ticks, second_end), second_rate, first_rate);
        Reach {
            limits: [
                (hidden_after, Limit::HiddenAfter),
                (hidden_before, Limit::HiddenBefore),
                (room(first, last_time_through, first_start_in_its_last_time_through), Limit::FirstLasts { beside_a_fade: first_start_in_its_last_time_through > 0 }),
                (second_room, Limit::SecondLasts { beside_a_fade: second_end > 0 }),
            ],
        }
    }

    fn reach_between(&self, placed: &[Placed], first: &Placed, second: &Placed, crossfade_of: impl Fn(&Placed) -> u64) -> Reach {
        let first_start = edges_of(placed, first, first.source.fades, &crossfade_of).in_frames;
        let second_end = edges_of(placed, second, second.source.fades, &crossfade_of).out_frames;
        self.reach(first, second, first_start, second_end)
    }

    fn joined<'a>(&self, placed: &[Placed<'a>], first: Placed<'a>) -> Option<Joined<'a>> {
        let second = next_after(placed, &first)?;
        let reach = self.reach_between(placed, &first, &second, |each| each.source.crossfade_frames);
        Some(Joined { first, second, reach })
    }

    pub fn crossfaded_edges(&self, clip: ClipId) -> Fades {
        let edges = || {
            let (track_id, placement) = self.placed_where(clip)?;
            let placed = audio_placed(&self.track_with(track_id)?.placements, |id| self.clip(id));
            let this = placed.iter().find(|each| each.at == placement)?;
            Some(edges_of(&placed, this, Fades::NONE, |each| each.source.crossfade_frames))
        };
        edges().unwrap_or(Fades::NONE)
    }

    pub fn crossfade_join(&self, clip: ClipId) -> Option<CrossfadeJoin> {
        let (track_id, placement) = self.placed_where(clip)?;
        let track = self.track_with(track_id)?;
        let placed = audio_placed(&track.placements, |id| self.clip(id));
        let Joined { first, second, reach } = self.joined(&placed, *placed.iter().find(|each| each.at == placement)?)?;
        Some(CrossfadeJoin {
            next: second.at.clip,
            next_name: second.name(),
            join_tick: first.end_tick(),
            heard_frames: reach.fitted(first.source.crossfade_frames),
            longest_frames: 2 * reach.half(),
            rate: first.source.rate,
            refused: no_hidden_audio(&first, &second, &reach).or_else(|| (reach.half() == 0).then(|| too_long(&first, &second, &track.name, &reach))),
        })
    }

    pub fn crossfade_refused(&self, clip: ClipId, frames: u64) -> Option<CommandError> {
        let (track_id, placement) = self.placed_where(clip)?;
        self.crossfaded(self.track_with(track_id)?, placement, frames).err()
    }

    pub(super) fn crossfade_clips(&mut self, clip: ClipId, frames: u64) -> Result<Applied, CommandError> {
        let (track_id, placement) = self.placed_where(clip).ok_or(CommandError::UnknownClip(clip))?;
        let track = self.track_with(track_id).ok_or(CommandError::UnknownTrack(track_id))?;
        let named = self.clip(clip).ok_or(CommandError::UnknownClip(clip))?;
        if !named.is_audio() {
            return Err(CommandError::NotesDoNotCrossfade { clip: named.name().to_string(), track: track.name.clone() });
        }
        let changed = if frames == 0 { vec![(clip, named.clone().without_its_crossfade())] } else { self.crossfaded(track, placement, frames)? };
        let entries = changed.into_iter().map(|(id, clip)| (self.place_of_clip(id).expect("a placed clip is in the list"), id, Some(clip))).collect();
        self.restore_clips_as_they_were(Vec::new(), entries)
    }

    fn crossfaded(&self, track: &Track, placement: ClipPlacement, frames: u64) -> Result<Vec<(ClipId, Clip)>, CommandError> {
        let placed = audio_placed(&track.placements, |id| self.clip(id));
        let first = *placed.iter().find(|each| each.at == placement).expect("an audio clip is among the audio placed on its track");
        let Joined { first, second, reach } =
            self.joined(&placed, first).ok_or_else(|| CommandError::NothingToCrossfadeWith { clip: first.name(), track: track.name.clone() })?;
        if let Some(refused) = no_hidden_audio(&first, &second, &reach) {
            return Err(refused);
        }
        if half_of(frames) > reach.half() {
            return Err(too_long(&first, &second, &track.name, &reach));
        }
        let first_clip = first.clip.with_fades_changed(|fades| Fades { out_frames: 0, ..fades }).with_crossfade(frames);
        let second_clip = second.clip.with_fades_changed(|fades| Fades { in_frames: 0, ..fades });
        Ok(vec![(first.at.clip, first_clip), (second.at.clip, second_clip)])
    }

    pub(super) fn with_crossfades_kept_where_they_join(&self, tracks: &[TrackPlacements], mut clips: Vec<MaybeClipAt>) -> Vec<MaybeClipAt> {
        let changed = self.crossfades_changed_by(tracks, &clips);
        let mut added = Vec::new();
        for (id, frames) in changed {
            match clips.iter_mut().find(|(_, listed, _)| *listed == id) {
                Some((_, _, Some(clip))) => clip.set_crossfade(frames),
                Some((_, _, None)) => {}
                None => added.push((id, frames)),
            }
        }
        let Ok(order) = clip_order_after(self.clips.iter().map(|(id, _)| *id).collect(), &clips) else { return clips };
        for (id, frames) in added {
            let place = order.ids().iter().position(|listed| *listed == id).expect("a clip left as it was keeps its place");
            let clip = self.clip(id).expect("a placed clip is in the list").clone().with_crossfade(frames);
            clips.push((place, id, Some(clip)));
        }
        clips
    }

    fn crossfades_changed_by(&self, tracks: &[TrackPlacements], clips: &[MaybeClipAt]) -> Vec<(ClipId, u64)> {
        let after: HashMap<ClipId, Option<&Clip>> = clips.iter().map(|(_, id, clip)| (*id, clip.as_ref())).collect();
        let clip_after = |id: ClipId| after.get(&id).copied().unwrap_or_else(|| self.clip(id));
        let mut changed = Vec::new();
        for track in self.tracks_touched(tracks, clips) {
            let joined_before = self.crossfaded_joins_on(track);
            let placements_after = tracks.iter().find(|(id, _)| *id == track.id).map_or(track.placements.as_slice(), |(_, placements)| placements.as_slice());
            let placed = audio_placed(placements_after, clip_after);
            let mut decided: HashMap<ClipId, u64> = HashMap::new();
            for first in placed.iter().filter(|each| each.source.crossfade_frames > 0) {
                let wanted = first.source.crossfade_frames;
                let made_by_this_edit = self.clip(first.at.clip).is_none();
                let same_join = |second: &Placed| {
                    joined_before.get(&(first.end_tick(), second.at.clip)).is_some_and(|was_first| *was_first == first.at.clip || made_by_this_edit)
                };
                let kept = next_after(&placed, first).filter(same_join);
                let fitted = kept.map_or(0, |second| {
                    self.reach_between(&placed, first, &second, |each| decided.get(&each.at.clip).copied().unwrap_or(each.source.crossfade_frames)).fitted(wanted)
                });
                decided.insert(first.at.clip, fitted);
                if fitted != wanted {
                    changed.push((first.at.clip, fitted));
                }
            }
        }
        changed
    }

    fn crossfaded_joins_on(&self, track: &Track) -> HashMap<(u64, ClipId), ClipId> {
        let placed = audio_placed(&track.placements, |id| self.clip(id));
        placed
            .iter()
            .filter(|first| first.source.crossfade_frames > 0)
            .filter_map(|first| Some(((first.end_tick(), next_after(&placed, first)?.at.clip), first.at.clip)))
            .collect()
    }

    fn tracks_touched(&self, tracks: &[TrackPlacements], clips: &[MaybeClipAt]) -> Vec<&Track> {
        let mut ids: Vec<TrackId> = tracks.iter().map(|(id, _)| *id).collect();
        ids.extend(clips.iter().filter_map(|(_, clip, _)| Some(self.placed_where(*clip)?.0)));
        let mut seen = HashSet::new();
        ids.into_iter().filter(|id| seen.insert(*id)).filter_map(|id| self.track_with(id)).collect()
    }

    pub(super) fn fade_edges_used(&self, track: TrackId, placement: ClipPlacement, fades: Fades) -> Result<Fades, CommandError> {
        let Some(on) = self.track_with(track) else { return Ok(fades) };
        let placed = audio_placed(&on.placements, |id| self.clip(id));
        let Some(this) = placed.iter().find(|each| each.at == placement) else { return Ok(fades) };
        let refused = |with: &Placed, edge| CommandError::FadeWhereItCrossfades { clip: this.name(), track: on.name.clone(), with: with.name(), edge };
        if fades.out_frames > 0
            && this.source.crossfade_frames > 0
            && let Some(next) = next_after(&placed, this)
        {
            return Err(refused(&next, "end"));
        }
        if fades.in_frames > 0
            && let Some(before) = crossfaded_into(&placed, this)
        {
            return Err(refused(&before, "start"));
        }
        Ok(edges_of(&placed, this, fades, |each| each.source.crossfade_frames))
    }
}

struct Joined<'a> {
    first: Placed<'a>,
    second: Placed<'a>,
    reach: Reach,
}

fn no_hidden_audio(first: &Placed, second: &Placed, reach: &Reach) -> Option<CommandError> {
    if reach.hidden(Limit::HiddenAfter) == 0 {
        Some(CommandError::NoAudioAfterItsEnd { clip: first.name() })
    } else if reach.hidden(Limit::HiddenBefore) == 0 {
        Some(CommandError::NoAudioBeforeItsStart { clip: second.name() })
    } else {
        None
    }
}

fn edges_of(placed: &[Placed], this: &Placed, fades: Fades, crossfade_of: impl Fn(&Placed) -> u64) -> Fades {
    let in_frames = match crossfaded_into(placed, this) {
        Some(before) => at_rate(half_of(crossfade_of(&before)), before.source.rate, this.source.rate),
        None => fades.in_frames,
    };
    let out_frames = match crossfade_of(this) {
        0 => fades.out_frames,
        crossfade => half_of(crossfade),
    };
    Fades { in_frames, out_frames }
}

fn too_long(first: &Placed, second: &Placed, track: &str, reach: &Reach) -> CommandError {
    let (half, limit) = reach.binding();
    let words = |frames| seconds_words(frames, first.source.rate);
    let why = match limit {
        Limit::HiddenAfter => format!("{} has only {} of hidden audio after its end", quoted(first), words(half)),
        Limit::HiddenBefore => format!("{} has only {} of hidden audio before its start", quoted(second), words(half)),
        Limit::FirstLasts { beside_a_fade } => room_words(first, &words(half), beside_a_fade),
        Limit::SecondLasts { beside_a_fade } => room_words(second, &words(half), beside_a_fade),
    };
    CommandError::CrossfadeTooLong(Box::new(CrossfadeTooLong { first: first.name(), second: second.name(), track: track.to_string(), longest: words(2 * half), why }))
}

fn room_words(placed: &Placed, length: &str, beside_a_fade: bool) -> String {
    if beside_a_fade { format!("{} has only {length} left beside its other fade", quoted(placed)) } else { format!("{} lasts only {length}", quoted(placed)) }
}

fn quoted(placed: &Placed) -> String {
    crate::notation::quoted_name(placed.clip.name())
}
