import type { TaughtSoundView } from "../bridge";
import { padShown } from "./teaching";

export const TEACHING_VIEWS = ["Track", "Kit", "Stacks"] as const;

export type TeachingView = (typeof TEACHING_VIEWS)[number];

export const FIRST_TEACHING_VIEW: TeachingView = "Track";

export const TEACHING_VIEW_KEPT = "saw.teachingView";

export const SOUND_COLOURS = ["blue", "orange", "green", "yellow", "violet", "teal", "red", "lime", "rose", "sand"] as const;

const PHRASE_LEAD_SECONDS = 0.15;
const PHRASE_TAIL_SECONDS = 0.35;
const UNTIMED_STEP_SECONDS = 0.2;

export const PIXELS_PER_SECOND = 160;
const LEAST_LANE_WIDTH = 480;

export function laneWidth(seconds: number): number {
  return Math.max(LEAST_LANE_WIDTH, Math.ceil(seconds * PIXELS_PER_SECOND));
}

export function teachingViewKept(kept: string | null): TeachingView {
  return TEACHING_VIEWS.find((view) => view === kept) ?? FIRST_TEACHING_VIEW;
}

export function colourPlace(colour: number): number {
  return ((colour % SOUND_COLOURS.length) + SOUND_COLOURS.length) % SOUND_COLOURS.length;
}

export function colourName(colour: number): string {
  return SOUND_COLOURS[colourPlace(colour)];
}

export function colourShown(colour: number): string {
  return `var(--sound-${colourPlace(colour)})`;
}

export function soundShownName(sound: Pick<TaughtSoundView, "pad" | "colour" | "name">): string {
  return sound.name ?? `${padShown(sound.pad)} · ${colourName(sound.colour)}`;
}

export function hitsShown(count: number): string {
  return count === 1 ? "1 hit" : `${count} hits`;
}

export function soundsShown(count: number): string {
  return count === 1 ? "1 sound" : `${count} sounds`;
}

export interface PlacedHit {
  sound: TaughtSoundView;
  hit: number;
  seconds: number;
}

export interface PhraseSpan {
  start: number;
  end: number;
}

export interface TimeLine {
  hits: PlacedHit[];
  phrases: PhraseSpan[];
  length: number;
}

export interface Heard {
  sound: TaughtSoundView;
  hit: number;
  seconds: number | null;
}

type Timed = Heard & { seconds: number };

function spacedOut(heard: readonly Heard[]): Timed[] {
  const untimed = heard.filter((each) => each.seconds === null);
  return heard.map((each) => (each.seconds === null ? { ...each, seconds: untimed.indexOf(each) * UNTIMED_STEP_SECONDS } : (each as Timed)));
}

function placedFrom(start: number, heard: readonly Heard[]): { hits: PlacedHit[]; end: number } {
  const timed = spacedOut(heard);
  const first = Math.min(...timed.map((each) => each.seconds));
  const last = Math.max(...timed.map((each) => each.seconds));
  const shift = start + PHRASE_LEAD_SECONDS - first;
  return { hits: timed.map((each) => ({ ...each, seconds: each.seconds + shift })), end: last + shift + PHRASE_TAIL_SECONDS };
}

export function placedOnALine(heard: readonly Heard[]): { hits: PlacedHit[]; length: number } {
  if (heard.length === 0) return { hits: [], length: 0 };
  const { hits, end } = placedFrom(0, heard);
  return { hits: hits.sort((a, b) => a.seconds - b.seconds), length: end };
}

function phrasesOf(sounds: readonly TaughtSoundView[]): Heard[][] {
  const byPhrase = new Map<number | null, Heard[]>();
  for (const sound of sounds) {
    sound.hits.forEach((heard, hit) => {
      const key = heard.seconds === null ? null : heard.phrase;
      byPhrase.set(key, [...(byPhrase.get(key) ?? []), { sound, hit, seconds: heard.seconds }]);
    });
  }
  const untimed = byPhrase.get(null) ?? [];
  const inOrder = [...byPhrase.entries()].filter(([key]) => key !== null).sort(([a], [b]) => (a ?? 0) - (b ?? 0)).map(([, hits]) => hits);
  return [untimed, ...inOrder].filter((hits) => hits.length > 0);
}

export function timeLine(sounds: readonly TaughtSoundView[]): TimeLine {
  const placed: PlacedHit[] = [];
  const phrases: PhraseSpan[] = [];
  let at = 0;
  for (const heard of phrasesOf(sounds)) {
    const start = at;
    const { hits, end } = placedFrom(start, heard);
    placed.push(...hits);
    at = end;
    phrases.push({ start, end: at });
  }
  placed.sort((a, b) => a.seconds - b.seconds);
  return { hits: placed, phrases, length: at };
}

export function stacksOf(sounds: readonly TaughtSoundView[], pads: readonly string[]): Map<string, PlacedHit[]> {
  const { hits } = timeLine(sounds);
  return new Map(pads.map((pad) => [pad, hits.filter((placed) => placed.sound.pad === pad)]));
}

export function soundsOn(sounds: readonly TaughtSoundView[], pad: string): TaughtSoundView[] {
  return sounds.filter((sound) => sound.pad === pad);
}

export function dropMoves(sound: Pick<TaughtSoundView, "pad"> | null, pad: string | null): boolean {
  return sound !== null && pad !== null && sound.pad !== pad;
}
