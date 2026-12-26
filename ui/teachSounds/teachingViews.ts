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

type Heard = { sound: TaughtSoundView; hit: number; seconds: number };

function phrasesOf(sounds: readonly TaughtSoundView[]): Heard[][] {
  const timed = new Map<number, Heard[]>();
  const untimed: Heard[] = [];
  for (const sound of sounds) {
    sound.hits.forEach((heard, hit) => {
      if (heard.phrase === null || heard.seconds === null) untimed.push({ sound, hit, seconds: 0 });
      else timed.set(heard.phrase, [...(timed.get(heard.phrase) ?? []), { sound, hit, seconds: heard.seconds }]);
    });
  }
  const spacedOut = untimed.map((heard, place) => ({ ...heard, seconds: place * UNTIMED_STEP_SECONDS }));
  const inOrder = [...timed.entries()].sort(([a], [b]) => a - b).map(([, hits]) => hits);
  return [spacedOut, ...inOrder].filter((hits) => hits.length > 0);
}

export function timeLine(sounds: readonly TaughtSoundView[]): TimeLine {
  const placed: PlacedHit[] = [];
  const phrases: PhraseSpan[] = [];
  let at = 0;
  for (const hits of phrasesOf(sounds)) {
    const first = Math.min(...hits.map((heard) => heard.seconds));
    const last = Math.max(...hits.map((heard) => heard.seconds));
    const start = at;
    const shift = start + PHRASE_LEAD_SECONDS - first;
    placed.push(...hits.map((heard) => ({ ...heard, seconds: heard.seconds + shift })));
    at = last + shift + PHRASE_TAIL_SECONDS;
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
