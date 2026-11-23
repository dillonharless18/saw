// Which track of the project is showing, and the project as the editor
// sees it: that track's notes to work on, the rest to draw behind.

import type { NoteView, ProjectView } from "./bridge";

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
   * `project` as the roll draws it: without a proposal that is for another
   * track, whose ghost notes are not this track's to show.
   */
  onRoll: ProjectView;
  /** The other tracks' notes: drawn faintly behind, never selected or edited. */
  behind: NoteView[];
}

/**
 * Which of the other tracks' notes are drawn behind the track being edited.
 * A note of one track is drawn behind another when all three allow it.
 */
export interface NotesBehind {
  /** The switch for all tracks: off, no track's notes are drawn behind any other. */
  all: boolean;
  /** The tracks (by id) whose notes are drawn nowhere but on themselves. */
  unseen: readonly number[];
  /** The tracks (by id) that have no other track's notes drawn behind them. */
  unseeing: readonly number[];
}

/** Every track's notes drawn behind every other: how a project starts. */
export const ALL_SHOWN: NotesBehind = { all: true, unseen: [], unseeing: [] };

/**
 * `whole` with the track `wanted` showing. If there is no such track (it
 * was never chosen, or an undo took it away), the first track shows.
 * `notesBehind` says which of the other tracks' notes are drawn behind it.
 */
export function showTrack(whole: ProjectView, wanted: number | null, notesBehind: NotesBehind = ALL_SHOWN): ShownProject {
  const trackId = whole.tracks.some((track) => track.id === wanted) ? wanted : whole.trackId;
  const project = { ...whole, trackId, notes: whole.notes.filter((note) => note.trackId === trackId) };
  const seesOthers = notesBehind.all && (trackId === null || !notesBehind.unseeing.includes(trackId));
  return {
    trackId,
    project,
    onRoll: whole.proposal?.trackId === trackId ? project : { ...project, proposal: null },
    behind: seesOthers
      ? whole.notes.filter((note) => note.trackId !== trackId && !notesBehind.unseen.includes(note.trackId))
      : [],
  };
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
 * Null if it has not gone, or there is nothing to show in its place.
 */
export function neighbourOf(before: ProjectView, after: ProjectView, trackId: number | null): number | null {
  const place = before.tracks.findIndex((track) => track.id === trackId);
  const still = (track: { id: number }) => after.tracks.some((kept) => kept.id === track.id);
  if (place < 0 || still(before.tracks[place])) return null;
  const later = before.tracks.slice(place + 1).find(still);
  const earlier = before.tracks.slice(0, place).reverse().find(still);
  return (later ?? earlier)?.id ?? null;
}
