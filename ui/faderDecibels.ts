const DECIBELS_A_TENFOLD_FADER = 40;
const MINUS = "−";
const INFINITY = "∞";

export const decibelsOfTheFader = (volume: number, restVolume: number) => DECIBELS_A_TENFOLD_FADER * Math.log10(volume / restVolume);

const signed = (decibels: number, words: string) => (decibels < 0 && words !== "0" && words !== "0.0" ? `${MINUS}${words}` : words);

const markWords = (decibels: number) => (decibels === -Infinity ? `${MINUS}${INFINITY}` : signed(decibels, String(Math.abs(decibels))));

export function decibelsInWords(decibels: number) {
  if (decibels === -Infinity) return `${MINUS}${INFINITY} dB`;
  return `${signed(decibels, Math.abs(decibels).toFixed(1))} dB`;
}

export const FADER_STEPS = 100;

export const stepsInDecibels = (steps: number) => decibelsInWords(decibelsOfTheFader(steps, FADER_STEPS));

export const placeOnTheFader = (decibels: number) => 100 * 10 ** (decibels / DECIBELS_A_TENFOLD_FADER);

export interface ScaleMark {
  decibels: number;
  words: string;
  place: number;
}

export const FADER_SCALE: readonly ScaleMark[] = [0, -10, -20, -40, -Infinity].map((decibels) => ({
  decibels,
  words: markWords(decibels),
  place: placeOnTheFader(decibels),
}));

export const meterFillOnTheFaderScale = ({ dbfs, fill }: { dbfs: number; fill: number }) => (fill > 0 ? placeOnTheFader(dbfs) / 100 : 0);
