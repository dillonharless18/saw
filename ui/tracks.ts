import type { ClipView, NoteView, PadView, ProjectView, ProposalView, SoundView, TrackId, TrackView } from "./bridge";
import type { PitchRange } from "./pianoRoll/geometry";

export interface ShownProject {
  trackId: TrackId | null;
  project: ProjectView;
  onRoll: ProjectView;
  behind: NoteView[];
  clips: ClipView[];
  pads: PadView[] | null;
  home: PitchRange | null;
}

export function showTrack(whole: ProjectView, wanted: TrackId | null): ShownProject {
  const showing = shownTrackOf(whole, wanted);
  const trackId = showing?.id ?? whole.trackId;
  const sound = soundOfTrack(whole, showing);
  const project = { ...whole, trackId, notes: notesOfTrack(whole, trackId) };
  return {
    trackId,
    project,
    onRoll: { ...project, proposal: withOnlyItsPartFor(whole.proposal, trackId) },
    behind: notesBehind(whole, showing, trackId),
    clips: showing?.clips ?? [],
    pads: sound?.kit ? whole.pads : null,
    home: homeRowsOf(sound),
  };
}

const trackOf = (whole: ProjectView, id: TrackId | null) => whole.tracks.find((track) => track.id === id);

const shownTrackOf = (whole: ProjectView, wanted: TrackId | null) => trackOf(whole, wanted) ?? trackOf(whole, whole.trackId);

const soundOfTrack = (whole: ProjectView, track: TrackView | undefined) =>
  whole.sounds.find((sound) => sound.id === track?.sound);

const notesOfTrack = (whole: ProjectView, trackId: TrackId | null) => whole.notes.filter((note) => note.trackId === trackId);

const isShownOnOthers = (track: TrackView | undefined) => track?.shownOnOthers ?? true;

const showsOthersHere = (whole: ProjectView, showing: TrackView | undefined) =>
  whole.othersShown && (showing?.showsOthers ?? true);

const homeRowsOf = (sound: SoundView | undefined): PitchRange | null =>
  sound ? { lowPitch: sound.lowPitch, highPitch: sound.highPitch } : null;

function notesBehind(whole: ProjectView, showing: TrackView | undefined, trackId: TrackId | null): NoteView[] {
  if (!showsOthersHere(whole, showing)) return [];
  const kit = soundOfTrack(whole, showing)?.kit;
  const isSameKindOfNotes = (other: TrackView | undefined) => soundOfTrack(whole, other)?.kit === kit;
  const drawnBehind = (id: TrackId) => {
    const other = trackOf(whole, id);
    return isShownOnOthers(other) && isSameKindOfNotes(other);
  };
  return whole.notes.filter((note) => note.trackId !== trackId && drawnBehind(note.trackId));
}

function withOnlyItsPartFor(proposal: ProposalView | null, trackId: TrackId | null): ProposalView | null {
  const parts = proposal?.parts.filter((part) => part.trackId === trackId) ?? [];
  return proposal && parts.length > 0 ? { ...proposal, parts } : null;
}

export function changedTracks(before: ProjectView, after: ProjectView): TrackId[] {
  const notesOf = (project: ProjectView, trackId: TrackId) =>
    JSON.stringify(project.notes.filter((note) => note.trackId === trackId));
  const ids = [...after.tracks, ...before.tracks].map((track) => track.id);
  return [...new Set(ids)].filter((id) => notesOf(before, id) !== notesOf(after, id));
}

export function appearedTrack(before: ProjectView, after: ProjectView): TrackId | null {
  return after.tracks.find((track) => !before.tracks.some((earlier) => earlier.id === track.id))?.id ?? null;
}

export function neighbourOf(
  before: ProjectView,
  after: ProjectView,
  trackId: TrackId | null,
  prefer: "after" | "before" = "after",
): TrackId | null {
  const place = before.tracks.findIndex((track) => track.id === trackId);
  const still = (track: { id: TrackId }) => after.tracks.some((kept) => kept.id === track.id);
  if (place < 0 || still(before.tracks[place])) return null;
  const later = before.tracks.slice(place + 1).find(still);
  const earlier = before.tracks.slice(0, place).reverse().find(still);
  return (prefer === "after" ? (later ?? earlier) : (earlier ?? later))?.id ?? null;
}

export const firstNotShowing = (tracks: readonly TrackId[], showing: TrackId | null): TrackId | null =>
  tracks.length > 0 && (showing === null || !tracks.includes(showing)) ? tracks[0] : null;

export function trackToShowAfter(was: ProjectView, now: ProjectView, shownTrack: TrackId | null, undone: boolean): TrackId | null {
  const stillThere = changedTracks(was, now).filter((id) => now.tracks.some((track) => track.id === id));
  return (
    appearedTrack(was, now) ??
    neighbourOf(was, now, shownTrack, undone ? "before" : "after") ??
    firstNotShowing(stillThere, shownTrack)
  );
}
