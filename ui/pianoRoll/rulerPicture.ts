import { rulerMarks, tickToX, type Meter, type Point, type Rect, type RulerMark, type TickRange, type Viewport } from "./geometry";

export const RULER_HEIGHT = 22;
const LOOP_BAR_HEIGHT = 3;
const BEAT_TICK_HEIGHT = 6;
const LABEL_INSET = 4;
const LABEL_TOP = 3;
const PLAYHEAD_MARKER_HALF_WIDTH = 5;
const PLAYHEAD_MARKER_HEIGHT = 8;

export type RulerColour = "surface" | "loopRegion" | "accent" | "textMuted" | "gridBarLine" | "playhead";

export type RulerColours = Record<RulerColour, string>;

export interface RulerScene {
  viewport: Viewport;
  gutter: number;
  meter: Meter;
  playheadTick: number;
  loop: TickRange;
}

export interface BarLabel {
  text: string;
  x: number;
  y: number;
}

export interface RulerLine {
  x: number;
  top: number;
  bottom: number;
  colour: RulerColour;
  label: BarLabel | null;
}

export type Triangle = [Point, Point, Point];

export interface RulerPicture {
  background: Rect;
  gutter: number;
  gridArea: Rect;
  loopShade: Rect;
  loopBar: Rect;
  lines: RulerLine[];
  playheadMarker: Triangle;
}

const pixelCentred = (x: number) => Math.round(x) + 0.5;

function rulerLine(mark: RulerMark): RulerLine {
  const x = pixelCentred(mark.x);
  if (mark.bar === null) return { x, top: RULER_HEIGHT - BEAT_TICK_HEIGHT, bottom: RULER_HEIGHT, colour: "gridBarLine", label: null };
  return { x, top: 0, bottom: RULER_HEIGHT, colour: "textMuted", label: { text: String(mark.bar), x: x + LABEL_INSET, y: LABEL_TOP } };
}

function playheadMarker(x: number): Triangle {
  const top = RULER_HEIGHT - PLAYHEAD_MARKER_HEIGHT;
  return [
    { x: x - PLAYHEAD_MARKER_HALF_WIDTH, y: top },
    { x: x + PLAYHEAD_MARKER_HALF_WIDTH, y: top },
    { x, y: RULER_HEIGHT },
  ];
}

export function rulerPicture({ viewport, gutter, meter, playheadTick, loop }: RulerScene): RulerPicture {
  const loopX = tickToX(loop.startTick, viewport);
  const loopWidth = tickToX(loop.endTick, viewport) - loopX;
  return {
    background: { x: 0, y: 0, width: viewport.width + gutter, height: RULER_HEIGHT },
    gutter,
    gridArea: { x: 0, y: 0, width: viewport.width, height: RULER_HEIGHT },
    loopShade: { x: loopX, y: 0, width: loopWidth, height: RULER_HEIGHT },
    loopBar: { x: loopX, y: RULER_HEIGHT - LOOP_BAR_HEIGHT, width: loopWidth, height: LOOP_BAR_HEIGHT },
    lines: rulerMarks(viewport, meter).map(rulerLine),
    playheadMarker: playheadMarker(pixelCentred(tickToX(playheadTick, viewport))),
  };
}
