export interface ClickSound {
  volume: number;
  semitones: number;
  lengthMs: number;
}

export type ClickAsked = { [part in keyof ClickSound]: number | null };

export const CLICK_AS_BUILT: ClickSound = { volume: 100, semitones: 0, lengthMs: 30 };

export const CLICK_RANGES: { [part in keyof ClickSound]: { min: number; max: number } } = {
  volume: { min: 0, max: 100 },
  semitones: { min: -12, max: 12 },
  lengthMs: { min: 10, max: 100 },
};

export const CLICK_PITCHES: readonly string[] = Array.from(
  { length: CLICK_RANGES.semitones.max - CLICK_RANGES.semitones.min + 1 },
  (_, at) => String(CLICK_RANGES.semitones.min + at),
);

export function clickAfter(now: ClickSound, asked: ClickAsked): ClickSound {
  return {
    volume: asked.volume ?? now.volume,
    semitones: asked.semitones ?? now.semitones,
    lengthMs: asked.lengthMs ?? now.lengthMs,
  };
}

export const semitonesInWords = (semitones: number) => (semitones > 0 ? `+${semitones}` : String(semitones));

const CLICK_PART_WORDS: { [part in keyof ClickSound]: (value: number) => string } = {
  volume: (volume) => `volume ${volume}%`,
  semitones: (semitones) => `pitch ${semitonesInWords(semitones)} semitones`,
  lengthMs: (ms) => `length ${ms} ms`,
};

export function clickAskedInWords(asked: ClickAsked): string | null {
  const parts = (Object.keys(CLICK_PART_WORDS) as (keyof ClickSound)[]).flatMap((part) => {
    const value = asked[part];
    return value === null ? [] : [CLICK_PART_WORDS[part](value)];
  });
  return parts.length === 0 ? null : `The metronome's click is set to ${parts.join(", ")}, kept for SAW as a whole and not an undo step`;
}
