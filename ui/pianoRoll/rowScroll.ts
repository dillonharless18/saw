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

export interface RowsSpan {
  top: number;
  bottom: number;
}

export function rowsSpanOf(pitches: readonly number[], vp: Viewport): RowsSpan | null {
  const tops = pitches.filter((pitch) => rowOf(pitch, vp.rows) >= 0).map((pitch) => pitchToY(pitch, vp));
  if (tops.length === 0) return null;
  return { top: Math.min(...tops), bottom: Math.max(...tops) + rowHeight(vp) };
}

export interface ScrollFrame {
  scrollTop: number;
  height: number;
}

export function scrollTopShowing(span: RowsSpan, frame: ScrollFrame): number {
  if (span.bottom - span.top > frame.height) return frame.scrollTop;
  if (span.top < frame.scrollTop) return span.top;
  if (span.bottom > frame.scrollTop + frame.height) return span.bottom - frame.height;
  return frame.scrollTop;
}

export interface WheelPlace {
  overRows: boolean;
  rowsOverflow: boolean;
}

export type WheelGoesTo = "rows" | "time";

export function wheelGoesTo(wheel: Pick<Wheel, "deltaX" | "deltaY" | "zooming">, place: WheelPlace): WheelGoesTo {
  const upAndDown = Math.abs(wheel.deltaY) > Math.abs(wheel.deltaX);
  return place.overRows && place.rowsOverflow && upAndDown && !wheel.zooming ? "rows" : "time";
}
