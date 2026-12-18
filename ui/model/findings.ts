import { noteKey, type NoteView, type TrackId } from "../bridge";

export type NoteAsChecked = Pick<NoteView, "clipId" | "noteId" | "pitch" | "startTick" | "durationTicks" | "lyric">;

export type OnFindings = (checker: string, trackIds: readonly TrackId[], findings: readonly Finding[]) => void;

export interface Finding {
  checker: string;
  trackId: TrackId;
  notes: readonly NoteAsChecked[];
  bar: number;
  beat: number;
  about: string;
  what: string;
  why: string;
}

export const NO_FINDINGS: readonly Finding[] = [];

export const asChecked = ({ clipId, noteId, pitch, startTick, durationTicks, lyric }: NoteAsChecked): NoteAsChecked => ({
  clipId,
  noteId,
  pitch,
  startTick,
  durationTicks,
  lyric,
});

const unchanged = (was: NoteAsChecked, now: NoteAsChecked | undefined) =>
  now !== undefined && now.pitch === was.pitch && now.startTick === was.startTick && now.durationTicks === was.durationTicks && now.lyric === was.lyric;

export function stillAsChecked(notes: readonly NoteView[]): (was: NoteAsChecked) => boolean {
  const byKey = new Map(notes.map((note) => [noteKey(note), note]));
  return (was) => unchanged(was, byKey.get(noteKey(was)));
}

export function findingsStillTrue(findings: readonly Finding[], trackId: TrackId | null, notes: readonly NoteView[]): Finding[] {
  const unchangedNow = stillAsChecked(notes);
  return findings.filter((finding) => finding.trackId === trackId && finding.notes.every(unchangedNow));
}
