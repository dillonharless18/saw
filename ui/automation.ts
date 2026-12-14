import type { CurvePoint, Tick } from "./bridge";

export type Curve = readonly CurvePoint[];

export interface Followed {
  value: number;
  byCurve: boolean;
}

export const STRAIGHT = 0;

export const MOST_BEND = 1;

export const MOST_POINTS = 10_000;

const STEEPEST_POWER_OF_TWO = 3;

export const bendOf = (point: CurvePoint) => point.bend ?? STRAIGHT;

export const keptBend = ({ bend }: CurvePoint): Pick<CurvePoint, "bend"> => (bend ? { bend } : {});

function bent(along: number, bend: number, rising: boolean): number {
  if (bend === STRAIGHT) return along;
  const power = 2 ** (STEEPEST_POWER_OF_TWO * Math.abs(bend));
  const fastStart = bend > STRAIGHT === rising;
  return fastStart ? 1 - (1 - along) ** power : along ** power;
}

export function rampValue(from: CurvePoint, to: CurvePoint, tick: Tick): number {
  const along = (tick - from.tick) / (to.tick - from.tick);
  return from.value + (to.value - from.value) * bent(along, bendOf(from), to.value > from.value);
}

export function curveValueAt(curve: Curve, tick: Tick): number | null {
  if (curve.length === 0) return null;
  const after = curve.findIndex((point) => point.tick > tick);
  if (after === 0) return curve[0].value;
  if (after === -1) return curve[curve.length - 1].value;
  return rampValue(curve[after - 1], curve[after], tick);
}

export const curveSetsIt = (setting: string) => (readout: string) =>
  `${setting} follows its curve: ${readout} here. Clear the curve to set it by hand.`;

export function followed(own: number, curve: Curve, tick: Tick): Followed {
  const value = curveValueAt(curve, tick);
  return value === null ? { value: own, byCurve: false } : { value, byCurve: true };
}
