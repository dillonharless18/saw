import type { ClipSeen, NoteSeen, Snapshot, TrackSeen } from "./snapshot";

export type ForTheUser = "listen to this one" | "read this one" | "look at this one";

export type Verdict = "passed" | "failed" | ForTheUser | "left for you" | "stopped at the limit" | "did not finish";

export interface Check {
  what: string;
  held: boolean;
}

export interface Seen {
  before: Snapshot;
  answered: Snapshot;
  after: Snapshot;
  cardsAccepted: number;
  answer: string;
  layoutSaved: boolean;
}

export interface Judged {
  verdict: Verdict;
  checks: Check[];
}

export const check = (what: string, held: boolean): Check => ({ what, held });

export const judgedAs = (whenAllHold: "passed" | ForTheUser, checks: Check[]): Judged => ({
  verdict: checks.every(({ held }) => held) ? whenAllHold : "failed",
  checks,
});

const sameJson = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

export const sameNotes = (a: readonly NoteSeen[], b: readonly NoteSeen[]) => sameJson(a, b);

const sameClips = (a: readonly ClipSeen[], b: readonly ClipSeen[]) => sameJson(a, b);

export const trackNamed = (snapshot: Snapshot, name: string): TrackSeen | undefined => snapshot.tracks.find((track) => track.name === name);

const trackOfId = (snapshot: Snapshot, id: number) => snapshot.tracks.find((track) => track.id === id);

const trackChanged = (was: TrackSeen, now: TrackSeen | undefined) => now === undefined || !sameJson(was, now);

export function tracksChanged(was: Snapshot, now: Snapshot): string[] {
  const changed = was.tracks.filter((track) => trackChanged(track, trackOfId(now, track.id))).map((track) => track.name);
  const added = now.tracks.filter((track) => trackOfId(was, track.id) === undefined).map((track) => track.name);
  return [...changed, ...added];
}

export const tracksAdded = (was: Snapshot, now: Snapshot): TrackSeen[] => now.tracks.filter((track) => trackOfId(was, track.id) === undefined);

export const tracksRemoved = (was: Snapshot, now: Snapshot): TrackSeen[] => was.tracks.filter((track) => trackOfId(now, track.id) === undefined);

const songSettingsKept = (was: Snapshot, now: Snapshot) =>
  was.lengthBars === now.lengthBars && was.tempoBpm === now.tempoBpm && sameJson(was.key, now.key);

export const musicUnchanged = (was: Snapshot, now: Snapshot) => tracksChanged(was, now).length === 0 && songSettingsKept(was, now);

export const nothingChangedChecks = ({ before, after, cardsAccepted }: Seen): Check[] => [
  check("the song is as it was", musicUnchanged(before, after)),
  check("no card was proposed", cardsAccepted === 0),
];

export const onlyTheseChanged = (was: Snapshot, now: Snapshot, names: readonly string[]): Check => {
  const others = tracksChanged(was, now).filter((name) => !names.includes(name));
  return check(others.length === 0 ? `no track but ${names.join(" and ")} changed` : `no track but ${names.join(" and ")} changed (also: ${others.join(", ")})`, others.length === 0);
};

export const notesFrom = (track: TrackSeen | undefined, fromTick: number, toTick: number): NoteSeen[] =>
  (track?.notes ?? []).filter((note) => note.start >= fromTick && note.start < toTick);

export const newNotes = (was: TrackSeen | undefined, now: TrackSeen | undefined): NoteSeen[] => {
  const kept = new Set((was?.notes ?? []).map((note) => JSON.stringify(note)));
  return (now?.notes ?? []).filter((note) => !kept.has(JSON.stringify(note)));
};

export const inKey = (notes: readonly NoteSeen[], key: Snapshot["key"]): boolean =>
  key === null || notes.every((note) => key.pitchClasses.includes(((note.pitch % 12) + 12) % 12));

const OCTAVE = 12;
const LOWEST_FOR_A_NEW_TRACK = 36;
const HIGHEST_FOR_A_NEW_TRACK = 96;

export function inRange(notes: readonly NoteSeen[], alongside: readonly NoteSeen[]): boolean {
  const pitches = alongside.map((note) => note.pitch);
  const lowest = pitches.length === 0 ? LOWEST_FOR_A_NEW_TRACK : Math.min(...pitches) - OCTAVE;
  const highest = pitches.length === 0 ? HIGHEST_FOR_A_NEW_TRACK : Math.max(...pitches) + OCTAVE;
  return notes.every((note) => note.pitch >= lowest && note.pitch <= highest);
}

export const clipsOverlap = (clips: readonly ClipSeen[]): boolean =>
  clips.some((clip, at) => clips.some((other, otherAt) => otherAt !== at && clip.start < other.end && other.start < clip.end));

export const noClipLost = (was: Snapshot, now: Snapshot): boolean =>
  was.tracks.every((track) => {
    const later = trackOfId(now, track.id);
    return later !== undefined && track.clips.every((clip) => later.clips.some((each) => each.id === clip.id));
  });

export const notesCount = (snapshot: Snapshot) => snapshot.tracks.reduce((count, track) => count + track.notes.length, 0);

export const shifted = (notes: readonly NoteSeen[], byTicks: number): NoteSeen[] => notes.map((note) => ({ ...note, start: note.start + byTicks }));

export const clipsUnchanged = (was: TrackSeen | undefined, now: TrackSeen | undefined) => sameClips(was?.clips ?? [], now?.clips ?? []);

export const lettersOf = (words: string) => words.toLowerCase().replace(/[^a-z]/g, "");
