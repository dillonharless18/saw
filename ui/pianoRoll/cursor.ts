import { hitTest, inGutter, type NoteLike, type Point, type Viewport } from "./geometry";

const PENCIL_SVG =
  "<svg xmlns='http://www.w3.org/2000/svg' width='20' height='20' viewBox='0 0 20 20'>" +
  "<path d='M2 18l1.5-5L14 2.5l3.5 3.5L7 16.5z' fill='white' stroke='black' stroke-width='1.2' stroke-linejoin='round'/>" +
  "<path d='M2 18l1.5-5 3.5 3.5z' fill='black'/></svg>";

const PENCIL_TIP = "2 18";

export const PENCIL_CURSOR = `url("data:image/svg+xml,${encodeURIComponent(PENCIL_SVG)}") ${PENCIL_TIP}, crosshair` as const;

export type Cursor = "pointer" | "default" | "crosshair" | "ew-resize" | "grab" | typeof PENCIL_CURSOR;

export function cursorAt(
  point: Point,
  notes: readonly NoteLike[],
  vp: Viewport,
  pads: readonly { pitch: number }[] | null,
  pencil: boolean,
): Cursor {
  if (inGutter(point)) return pads ? "pointer" : "default";
  const hit = hitTest(notes, point, vp);
  if (!hit) return pencil ? PENCIL_CURSOR : "crosshair";
  return hit.part === "end" ? "ew-resize" : "grab";
}
