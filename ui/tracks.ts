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
 * `whole` with the track `wanted` showing. If there is no such track (it
 * was never chosen, or an undo took it away), the first track shows.
 *
 * A note of another track is drawn behind the showing one when three of
 * the project's settings all allow it: other tracks are shown at all, the
 * note's track is shown on others, and the showing track shows others.
 */
export function showTrack(whole: ProjectView, wanted: number | null): ShownProject {
  const showing =
    whole.tracks.find((track) => track.id === wanted) ?? whole.tracks.find((track) => track.id === whole.trackId);
  const trackId = showing?.id ?? whole.trackId;
  const project = { ...whole, trackId, notes: whole.notes.filter((note) => note.trackId === trackId) };
  const seesOthers = whole.othersShown && (showing?.showsOthers ?? true);
  const shownOnOthers = (id: number) => whole.tracks.find((track) => track.id === id)?.shownOnOthers ?? true;
  return {
    trackId,
    project,
    onRoll: whole.proposal?.trackId === trackId ? project : { ...project, proposal: null },
    behind: seesOthers ? whole.notes.filter((note) => note.trackId !== trackId && shownOnOthers(note.trackId)) : [],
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
