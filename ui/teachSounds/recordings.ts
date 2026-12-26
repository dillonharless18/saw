import type { TaughtHitView, TaughtSoundView, TaughtView } from "../bridge";
import { hitsShown, placedOnALine, soundShownName, type PlacedHit } from "./teachingViews";

export const TAUGHT_BEFORE_RECORDINGS = "Taught from a take, or before SAW kept recordings apart";

export type RecordingKey = number | null;

export interface Recording {
  key: RecordingKey;
  name: string;
  hits: PlacedHit[];
  length: number;
}

function keysIn(sounds: readonly TaughtSoundView[]): RecordingKey[] {
  const keys = new Set(sounds.flatMap((sound) => sound.hits.map((hit) => hit.phrase)));
  const timed = [...keys].filter((key): key is number => key !== null).sort((a, b) => a - b);
  return keys.has(null) ? [null, ...timed] : timed;
}

function inRecording(key: RecordingKey) {
  return (hit: TaughtHitView) => hit.phrase === key;
}

export function recordingsOf(sounds: readonly TaughtSoundView[]): Recording[] {
  let numbered = 0;
  return keysIn(sounds).map((key) => {
    const heard = sounds.flatMap((sound) =>
      sound.hits.flatMap((hit, place) => (inRecording(key)(hit) ? [{ sound, hit: place, seconds: hit.seconds }] : [])),
    );
    const name = key === null ? TAUGHT_BEFORE_RECORDINGS : `Recording ${++numbered}`;
    return { key, name, ...placedOnALine(heard) };
  });
}

export function newestTitle(recording: Pick<Recording, "key" | "name">): { title: string; shown: string | null } {
  return recording.key === null ? { title: recording.name, shown: null } : { title: "Newest recording", shown: recording.name };
}

export function earlierTitle(count: number): string {
  return count === 1 ? "Earlier recording" : "Earlier recordings";
}

export function recordingCalled(recording: Pick<Recording, "key" | "name">): string {
  return recording.key === null ? "the hits taught from a take, or before SAW kept recordings apart" : recording.name;
}

export function soundsOnlyIn(sounds: readonly TaughtSoundView[], key: RecordingKey): TaughtSoundView[] {
  return sounds.filter((sound) => sound.hits.length > 0 && sound.hits.every(inRecording(key)));
}

export function listed(parts: readonly string[]): string {
  if (parts.length <= 1) return parts.join("");
  if (parts.length === 2) return `${parts[0]} and ${parts[1]}`;
  return `${parts.slice(0, -1).join(", ")}, and ${parts[parts.length - 1]}`;
}

export function removeQuestion(sounds: readonly TaughtSoundView[], recording: Recording): string {
  const asked = `Remove ${recordingCalled(recording)}? SAW forgets its ${hitsShown(recording.hits.length)} and their clips. Your other recordings stay as they are.`;
  const going = soundsOnlyIn(sounds, recording.key).map(soundShownName);
  if (going.length === 0) return asked;
  const has = going.length === 1 ? "has no other hits, so it goes" : "have no other hits, so they go";
  return `${asked} ${listed(going)} ${has} too.`;
}

export const NOTHING_BEFORE_CHANGED = "Nothing you taught before changed.";

interface SoundAddedTo {
  count: number;
  words: string;
}

const heardBefore = (before: TaughtView | null, key: number) => before !== null && before.sounds.some((sound) => sound.hits.some(inRecording(key)));

function addedTo(before: TaughtView | null, after: TaughtView, key: number): SoundAddedTo[] {
  const known = new Set(before?.sounds.map((sound) => sound.id) ?? []);
  return after.sounds.flatMap((sound) => {
    const count = sound.hits.filter(inRecording(key)).length;
    if (count === 0) return [];
    return [{ count, words: known.has(sound.id) ? `to ${soundShownName(sound)}` : `as a new sound, ${soundShownName(sound)}` }];
  });
}

function whereAdded(parts: readonly SoundAddedTo[]): string {
  if (parts.length === 1) return ` ${parts[0].words}`;
  return `: ${listed(parts.map((part) => `${part.count} ${part.words}`))}`;
}

const addedWords = (parts: readonly SoundAddedTo[]): string => `Added ${hitsShown(parts.reduce((sum, part) => sum + part.count, 0))}${whereAdded(parts)}. ${NOTHING_BEFORE_CHANGED}`;

export function recordingAdded(before: TaughtView | null, after: TaughtView): string | null {
  const newest = keysIn(after.sounds).at(-1);
  if (newest === undefined || newest === null || heardBefore(before, newest)) return null;
  return addedWords(addedTo(before, after, newest));
}
