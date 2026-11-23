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
 */
export function showTrack(whole: ProjectView, wanted: number | null): ShownProject {
  const trackId = whole.tracks.some((track) => track.id === wanted) ? wanted : whole.trackId;
  const project = { ...whole, trackId, notes: whole.notes.filter((note) => note.trackId === trackId) };
  return {
    trackId,
    project,
    onRoll: whole.proposal?.trackId === trackId ? project : { ...project, proposal: null },
    behind: whole.notes.filter((note) => note.trackId !== trackId),
  };
}

/** The ids of the tracks whose notes differ between `before` and `after`, in the order `after` lists its tracks (then any that are gone). */
export function changedTracks(before: ProjectView, after: ProjectView): number[] {
  const notesOf = (project: ProjectView, trackId: number) =>
    JSON.stringify(project.notes.filter((note) => note.trackId === trackId));
  const ids = [...after.tracks, ...before.tracks].map((track) => track.id);
  return [...new Set(ids)].filter((id) => notesOf(before, id) !== notesOf(after, id));
}
