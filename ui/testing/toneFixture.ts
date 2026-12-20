import type { DrumsReading, ToneExample, ToneReading } from "../bridge";

const BANDS = [-24, -18, -20, -22, -25, -27, -30, -33, -38, -45];

export const anExample = (tempoBpm: number): ToneExample => ({
  seconds: 30,
  tempoBpm,
  key: null,
  swing: null,
  drums: { asRead: null, half: null, double: null },
  integratedLufs: -9,
  crestDb: 8,
  centroidHz: 1_900,
  bandsDb: BANDS,
});

const steps = (count: number, hit: (step: number) => number) => Array.from({ length: count }, (_, step) => ({ share: hit(step), faint: hit(step) === 0 }));

export const drumsAt = (count: number, examples: number[]): DrumsReading => ({
  examples,
  low: steps(count, (step) => (step === 0 ? 0.9 : step === 10 ? 0.85 : 0)),
  mid: steps(count, (step) => (step % 8 === 4 ? 0.95 : 0)),
  high: steps(count, (step) => (step % 2 === 0 ? 0.7 : 0.2)),
});

export const aReading = (reading: Partial<ToneReading> & Pick<ToneReading, "examples">): ToneReading => ({
  tempo: [],
  tempoSelected: null,
  key: [],
  keySelected: null,
  swing: [],
  swingSelected: null,
  integratedLufs: { median: -9, low: -10, high: -8 },
  crestDb: { median: 8, low: 7, high: 9 },
  centroidHz: { median: 1_900, low: 1_700, high: 2_100 },
  bandsDb: BANDS,
  ...reading,
});
