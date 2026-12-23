import type { EffectControl } from "./bridge";

export const FREQUENCY_STEPS = 100;

const HZ_IN_A_KHZ = 1000;
const FINE_KHZ_BELOW = 10;

type Span = Pick<EffectControl, "least" | "most">;

export const isFrequency = (control: Pick<EffectControl, "unit" | "least" | "most">): boolean =>
  control.unit === "Hz" && control.least > 0 && control.most > control.least;

const clampedStep = (step: number) => Math.max(0, Math.min(FREQUENCY_STEPS, Math.round(step)));

export const stepOfHz = ({ least, most }: Span, hz: number): number =>
  clampedStep((FREQUENCY_STEPS * Math.log(Math.max(hz, least) / least)) / Math.log(most / least));

export const hzAtStep = ({ least, most }: Span, step: number): number =>
  Math.round(least * (most / least) ** (clampedStep(step) / FREQUENCY_STEPS));

export function frequencyInWords(hz: number): string {
  if (Math.round(hz) < HZ_IN_A_KHZ) return `${Math.round(hz)} Hz`;
  const khz = hz / HZ_IN_A_KHZ;
  const places = khz < FINE_KHZ_BELOW ? 2 : 1;
  return `${Number(khz.toFixed(places))} kHz`;
}

export const frequencyReadout =
  (control: Pick<EffectControl, "least" | "most" | "value">) =>
  (step: number): string =>
    frequencyInWords(step === stepOfHz(control, control.value) ? control.value : hzAtStep(control, step));
