import type { Bridge } from "../bridge";

export const PART_FOR_SYNTHESIZER_V = "SAW part for Synthesizer V";
export const PART_FROM_SYNTHESIZER_V = "Synthesizer V part for SAW";
const PART_VERSION = 1;

export interface LyricNote {
  pitch: number;
  startTick: number;
  durationTicks: number;
  lyric: string;
}

export interface SingerPart {
  track: string;
  tempoBpm: number;
  language: string;
  notes: readonly LyricNote[];
}

export interface PartSentBack {
  track: string;
  tempoBpm: number;
  notes: (LyricNote & { language: string })[];
}

interface NoteSentBack {
  pitch: number;
  onsetBlicks: number;
  durationBlicks: number;
  lyric: string;
  language: string;
}

interface BodySentBack {
  version: number;
  blicksPerQuarter: number;
  track: string;
  tempoBpm: number;
  notes: NoteSentBack[];
}

export const partForSynthesizerV = (part: SingerPart, ticksPerQuarter: number): string =>
  `${PART_FOR_SYNTHESIZER_V}\n${JSON.stringify({ version: PART_VERSION, ticksPerQuarter, ...part })}`;

export const copyForSynthesizerV = (bridge: Pick<Bridge, "copyText">, part: SingerPart, ticksPerQuarter: number): Promise<void> =>
  bridge.copyText(partForSynthesizerV(part, ticksPerQuarter));

const bodyAfter = (heading: string, text: string): unknown => {
  if (!text.startsWith(`${heading}\n`)) return null;
  try {
    return JSON.parse(text.slice(heading.length + 1));
  } catch {
    return null;
  }
};

const isBodySentBack = (body: unknown): body is BodySentBack => {
  if (typeof body !== "object" || body === null) return false;
  const { version, blicksPerQuarter, track, tempoBpm, notes } = body as BodySentBack;
  return version === PART_VERSION && typeof blicksPerQuarter === "number" && blicksPerQuarter > 0 && typeof track === "string" && typeof tempoBpm === "number" && Array.isArray(notes);
};

export function partFromSynthesizerV(text: string, ticksPerQuarter: number): PartSentBack | null {
  const body = bodyAfter(PART_FROM_SYNTHESIZER_V, text);
  if (!isBodySentBack(body)) return null;
  const ticksOf = (blicks: number) => Math.round((blicks * ticksPerQuarter) / body.blicksPerQuarter);
  return {
    track: body.track,
    tempoBpm: body.tempoBpm,
    notes: body.notes.map((note) => ({
      pitch: note.pitch,
      startTick: ticksOf(note.onsetBlicks),
      durationTicks: ticksOf(note.durationBlicks),
      lyric: note.lyric,
      language: note.language,
    })),
  };
}
