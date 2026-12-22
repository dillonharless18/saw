import { isAudioTrack, type ClipView, type NoteView, type PadView, type ProjectView, type ProposalView, type SoundView, type TrackId, type TrackView } from "./bridge";
import type { PitchRange } from "./pianoRoll/geometry";

export interface ShownProject {
  trackId: TrackId | null;
  project: ProjectView;
  onRoll: ProjectView;
  behind: NoteView[];
  clips: ClipView[];
  pads: PadView[] | null;
  home: PitchRange | null;
  audio: boolean;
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
    audio: showing !== undefined && isAudioTrack(showing),
  };
}

export const trackOf = (whole: ProjectView, id: TrackId | null) => whole.tracks.find((track) => track.id === id);

const shownTrackOf = (whole: ProjectView, wanted: TrackId | null) => trackOf(whole, wanted) ?? trackOf(whole, whole.trackId);

const soundOfTrack = (whole: ProjectView, track: TrackView | undefined) =>
  whole.sounds.find((sound) => sound.id === track?.sound);

export const isKitTrack = (whole: ProjectView, track: TrackView | undefined): boolean => soundOfTrack(whole, track)?.kit ?? false;

export const notesOfTrack = (whole: ProjectView, trackId: TrackId | null) => whole.notes.filter((note) => note.trackId === trackId);

const isShownOnOthers = (track: TrackView | undefined) => track?.shownOnOthers ?? true;

const showsOthersHere = (whole: ProjectView, showing: TrackView | undefined) =>
  whole.othersShown && (showing?.showsOthers ?? true);

const homeRowsOf = (sound: SoundView | undefined): PitchRange | null =>
  sound ? { lowPitch: sound.lowPitch, highPitch: sound.highPitch } : null;

function notesBehind(whole: ProjectView, showing: TrackView | undefined, trackId: TrackId | null): NoteView[] {
  if (!showsOthersHere(whole, showing) || (showing && isAudioTrack(showing))) return [];
  const kit = soundOfTrack(whole, showing)?.kit;
  const isSameKindOfNotes = (other: TrackView | undefined) => soundOfTrack(whole, other)?.kit === kit;
  const drawnBehind = onceForEach((id: TrackId) => {
    const other = trackOf(whole, id);
    return isShownOnOthers(other) && isSameKindOfNotes(other);
  });
  return whole.notes.filter((note) => note.trackId !== trackId && drawnBehind(note.trackId));
}

function onceForEach<K, V>(work: (key: K) => V): (key: K) => V {
  const done = new Map<K, V>();
  return (key) => {
    if (!done.has(key)) done.set(key, work(key));
    return done.get(key) as V;
  };
}

function withOnlyItsPartFor(proposal: ProposalView | null, trackId: TrackId | null): ProposalView | null {
  const parts = proposal?.parts.filter((part) => part.trackId === trackId) ?? [];
  return proposal && parts.length > 0 ? { ...proposal, parts } : null;
}

export function changedTracks(before: ProjectView, after: ProjectView): TrackId[] {
  const [notesBefore, notesAfter] = [notesByTrack(before), notesByTrack(after)];
  const notesOf = (notes: Map<TrackId, NoteView[]>, trackId: TrackId) => JSON.stringify(notes.get(trackId) ?? []);
  const ids = [...after.tracks, ...before.tracks].map((track) => track.id);
  return [...new Set(ids)].filter((id) => notesOf(notesBefore, id) !== notesOf(notesAfter, id));
}

function notesByTrack(project: ProjectView): Map<TrackId, NoteView[]> {
  const byTrack = new Map<TrackId, NoteView[]>();
  for (const note of project.notes) {
    const notes = byTrack.get(note.trackId);
    if (notes) notes.push(note);
    else byTrack.set(note.trackId, [note]);
  }
  return byTrack;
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
  return nearestFirst(before.tracks, place, prefer).find(still)?.id ?? null;
}

function nearestFirst<T>(tracks: readonly T[], place: number, prefer: "after" | "before"): T[] {
  const later = tracks.slice(place + 1);
  const earlier = tracks.slice(0, place).reverse();
  return prefer === "after" ? [...later, ...earlier] : [...earlier, ...later];
}

export const firstNotShowing = (tracks: readonly TrackId[], showing: TrackId | null): TrackId | null =>
  tracks.length > 0 && (showing === null || !tracks.includes(showing)) ? tracks[0] : null;

export type TrackToShow = (was: ProjectView, now: ProjectView, shownTrack: TrackId | null) => TrackId | null;

export const neighbourAfter: TrackToShow = (was, now, shownTrack) => neighbourOf(was, now, shownTrack, "after");

export function trackToShowAfter(was: ProjectView, now: ProjectView, shownTrack: TrackId | null, undone: boolean): TrackId | null {
  const stillThere = changedTracks(was, now).filter((id) => now.tracks.some((track) => track.id === id));
  return (
    appearedTrack(was, now) ??
    neighbourOf(was, now, shownTrack, undone ? "before" : "after") ??
    firstNotShowing(stillThere, shownTrack)
  );
}
