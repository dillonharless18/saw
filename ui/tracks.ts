// Which track of the project is showing, and the project as the editor
// sees it: that track's notes to work on, the rest to draw behind.

import type { NoteView, PadView, ProjectView, ProposalView, SoundView, TrackView } from "./bridge";
import type { PitchRange } from "./pianoRoll/geometry";

/** The project with one track showing. */
export interface ShownProject {
  /** The id of the track that is showing, or null if the project has none. */
  trackId: number | null;
  /**
   * The project as every editing command sees it: only the showing track's
   * notes, and that track as the one new notes go to. The open proposal is
   * here whichever track it is for: it is still there to be answered.
   */
  project: ProjectView;
  /**
   * `project` as the roll draws it: its proposal holding only its part for
   * this track, or no proposal if it changes other tracks only, whose ghost
   * notes are not this track's to show.
   */
  onRoll: ProjectView;
  /** The other tracks' notes: drawn faintly behind, never selected or edited. */
  behind: NoteView[];
  /**
   * The kit's pads if the showing track is a drum track: its rows are
   * these, and its notes are hits on them. Null for a synth, whose rows are
   * the piano's.
   */
  pads: PadView[] | null;
  /**
   * The rows the showing track has while it has no notes: where its sound
   * sits (low, for a bass). Null if the sound is not one the core lists.
   */
  home: PitchRange | null;
}

/**
 * `whole` with the track `wanted` showing. If there is no such track (it
 * was never chosen, or an undo took it away), the first track shows.
 *
 * A note of another track is drawn behind the showing one when three of
 * the project's settings all allow it: other tracks are shown at all, the
 * note's track is shown on others, and the showing track shows others.
 * And only if that track's notes are the same kind of thing: a synth's or a
 * bass's pitches mean nothing on a kit's pad rows, nor a kit's hits on the
 * piano's.
 */
export function showTrack(whole: ProjectView, wanted: number | null): ShownProject {
  const showing = shownTrackOf(whole, wanted);
  const trackId = showing?.id ?? whole.trackId;
  const sound = soundOfTrack(whole, showing);
  const project = { ...whole, trackId, notes: notesOfTrack(whole, trackId) };
  return {
    trackId,
    project,
    onRoll: { ...project, proposal: onTrack(whole.proposal, trackId) },
    behind: notesBehind(whole, showing, trackId),
    pads: sound?.kit ? whole.pads : null,
    home: homeRowsOf(sound),
  };
}

const trackOf = (whole: ProjectView, id: number | null) => whole.tracks.find((track) => track.id === id);

const shownTrackOf = (whole: ProjectView, wanted: number | null) => trackOf(whole, wanted) ?? trackOf(whole, whole.trackId);

const soundOfTrack = (whole: ProjectView, track: TrackView | undefined) =>
  whole.sounds.find((sound) => sound.id === track?.sound);

const notesOfTrack = (whole: ProjectView, trackId: number | null) => whole.notes.filter((note) => note.trackId === trackId);

const isShownOnOthers = (track: TrackView | undefined) => track?.shownOnOthers ?? true;

const showsOthersHere = (whole: ProjectView, showing: TrackView | undefined) =>
  whole.othersShown && (showing?.showsOthers ?? true);

const homeRowsOf = (sound: SoundView | undefined): PitchRange | null =>
  sound ? { lowPitch: sound.lowPitch, highPitch: sound.highPitch } : null;

function notesBehind(whole: ProjectView, showing: TrackView | undefined, trackId: number | null): NoteView[] {
  if (!showsOthersHere(whole, showing)) return [];
  const kit = soundOfTrack(whole, showing)?.kit;
  const drawnBehind = (id: number) => {
    const other = trackOf(whole, id);
    return isShownOnOthers(other) && soundOfTrack(whole, other)?.kit === kit;
  };
  return whole.notes.filter((note) => note.trackId !== trackId && drawnBehind(note.trackId));
}

/** `proposal` with only its part for the track `trackId`, or null if it has none (or there is no proposal). */
function onTrack(proposal: ProposalView | null, trackId: number | null): ProposalView | null {
  const parts = proposal?.parts.filter((part) => part.trackId === trackId) ?? [];
  return proposal && parts.length > 0 ? { ...proposal, parts } : null;
}

/** The ids of the tracks whose notes differ between `before` and `after`, in the order `after` lists its tracks (then any that are gone). */
export function changedTracks(before: ProjectView, after: ProjectView): number[] {
  const notesOf = (project: ProjectView, trackId: number) =>
    JSON.stringify(project.notes.filter((note) => note.trackId === trackId));
  const ids = [...after.tracks, ...before.tracks].map((track) => track.id);
  return [...new Set(ids)].filter((id) => notesOf(before, id) !== notesOf(after, id));
}

/** A track that `after` has and `before` had not (a delete undone, an add redone), or null. */
export function appearedTrack(before: ProjectView, after: ProjectView): number | null {
  return after.tracks.find((track) => !before.tracks.some((earlier) => earlier.id === track.id))?.id ?? null;
}

/**
 * The track to show in place of `trackId`, which `before` had and `after`
 * has not: the one that came after it, or the one before if it was last.
 * With `prefer` "before" it is the other way about: the one before it, as
 * when a track goes because the step that made it was undone (a copy gives
 * way to the track it was copied from). Null if it has not gone, or there
 * is nothing to show in its place.
 */
export function neighbourOf(
  before: ProjectView,
  after: ProjectView,
  trackId: number | null,
  prefer: "after" | "before" = "after",
): number | null {
  const place = before.tracks.findIndex((track) => track.id === trackId);
  const still = (track: { id: number }) => after.tracks.some((kept) => kept.id === track.id);
  if (place < 0 || still(before.tracks[place])) return null;
  const later = before.tracks.slice(place + 1).find(still);
  const earlier = before.tracks.slice(0, place).reverse().find(still);
  return (prefer === "after" ? (later ?? earlier) : (earlier ?? later))?.id ?? null;
}
