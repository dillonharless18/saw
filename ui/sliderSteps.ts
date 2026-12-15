export interface StepRange {
  min: number;
  max: number;
}

const BIG_STEP = 10;

export const nearestStep = ({ min, max }: StepRange, wanted: number) =>
  Math.max(min, Math.min(max, Math.round(wanted)));

export const percentAlong = ({ min, max }: StepRange, at: number) =>
  max > min ? (100 * (at - min)) / (max - min) : 0;

export interface Travel {
  left: number;
  width: number;
  endInset: number;
}

export function stepUnderPointer(range: StepRange, { left, width, endInset }: Travel, clientX: number) {
  const span = width - 2 * endInset;
  const along = span > 0 ? (clientX - left - endInset) / span : 0;
  return nearestStep(range, range.min + along * (range.max - range.min));
}

export interface UprightTravel {
  top: number;
  height: number;
  endInset: number;
}

export function stepUnderPointerUp(range: StepRange, { top, height, endInset }: UprightTravel, clientY: number) {
  const span = height - 2 * endInset;
  const along = span > 0 ? (top + height - endInset - clientY) / span : 0;
  return nearestStep(range, range.min + along * (range.max - range.min));
}

export interface KeyPress {
  key: string;
  shiftKey: boolean;
  metaKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
}

export function stepForKey(range: StepRange, at: number, press: KeyPress): number | null {
  if (press.metaKey || press.ctrlKey || press.altKey) return null;
  const by = press.shiftKey ? BIG_STEP : 1;
  const to = new Map([
    ["ArrowUp", at + by],
    ["ArrowRight", at + by],
    ["ArrowDown", at - by],
    ["ArrowLeft", at - by],
    ["Home", range.min],
    ["End", range.max],
  ]);
  const wanted = to.get(press.key);
  return wanted === undefined ? null : nearestStep(range, wanted);
}

export const KNOB_TRAVEL_PX = 160;

export const stepAfterDrag = (range: StepRange, from: number, pixelsUp: number) =>
  nearestStep(range, from + (pixelsUp * (range.max - range.min)) / KNOB_TRAVEL_PX);
