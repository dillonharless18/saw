import type { CurvePoint, Tick } from "./bridge";

export type Curve = readonly CurvePoint[];

export interface Followed {
  value: number;
  byCurve: boolean;
}

const along = (from: CurvePoint, to: CurvePoint, tick: Tick) =>
  from.value + ((to.value - from.value) * (tick - from.tick)) / (to.tick - from.tick);

export function curveValueAt(curve: Curve, tick: Tick): number | null {
  if (curve.length === 0) return null;
  const after = curve.findIndex((point) => point.tick > tick);
  if (after === 0) return curve[0].value;
  if (after === -1) return curve[curve.length - 1].value;
  return along(curve[after - 1], curve[after], tick);
}

export const curveSetsIt = (setting: string) => (readout: string) =>
  `${setting} follows its curve: ${readout} here. Clear the curve to set it by hand.`;

export function followed(own: number, curve: Curve, tick: Tick): Followed {
  const value = curveValueAt(curve, tick);
  return value === null ? { value: own, byCurve: false } : { value, byCurve: true };
}
