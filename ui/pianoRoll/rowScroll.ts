import { pitchToY, rowHeight, rowOf, type Rows, type Viewport } from "./geometry";
import type { Wheel } from "./view";

export const LEAST_PAD_ROW_HEIGHT = 32;

const leastHeightOf = (rows: Rows): number => (rows.kind === "pads" ? rows.padPitches.length * LEAST_PAD_ROW_HEIGHT : 0);

export function gridHeightFor(rows: Rows, frameHeight: number): number {
  return frameHeight <= 0 ? frameHeight : Math.max(frameHeight, leastHeightOf(rows));
}

export function rowsOverflow(rows: Rows, frameHeight: number): boolean {
  return gridHeightFor(rows, frameHeight) > frameHeight;
}

export function scrollTopAtTheFoot(rows: Rows, frameHeight: number): number {
  return gridHeightFor(rows, frameHeight) - frameHeight;
}

export interface RowsBand {
  top: number;
  bottom: number;
}

export function rowsBandOf(pitches: readonly number[], vp: Viewport): RowsBand | null {
  const tops = pitches.filter((pitch) => rowOf(pitch, vp.rows) >= 0).map((pitch) => pitchToY(pitch, vp));
  if (tops.length === 0) return null;
  return { top: Math.min(...tops), bottom: Math.max(...tops) + rowHeight(vp) };
}

export interface ScrollFrame {
  scrollTop: number;
  height: number;
}

export function scrollTopShowing(band: RowsBand, frame: ScrollFrame): number {
  if (band.bottom - band.top > frame.height) return frame.scrollTop;
  if (band.top < frame.scrollTop) return band.top;
  if (band.bottom > frame.scrollTop + frame.height) return band.bottom - frame.height;
  return frame.scrollTop;
}

export interface WheelPlace {
  overRows: boolean;
  overflowing: boolean;
}

export type WheelGoesTo = "rows" | "time";

export function wheelGoesTo(wheel: Pick<Wheel, "deltaX" | "deltaY" | "zooming">, place: WheelPlace): WheelGoesTo {
  const upAndDown = Math.abs(wheel.deltaY) > Math.abs(wheel.deltaX);
  return place.overRows && place.overflowing && upAndDown && !wheel.zooming ? "rows" : "time";
}
