import { rulerMarks, tickSpan, tickToX, type Meter, type Point, type Rect, type RulerMark, type TickRange, type Viewport } from "./geometry";

export const RULER_HEIGHT = 22;
const CYCLE_BAR_HEIGHT = 3;
const BEAT_TICK_HEIGHT = 6;
const LABEL_INSET = 4;
const LABEL_TOP = 3;
const PLAYHEAD_MARKER_HALF_WIDTH = 5;
const PLAYHEAD_MARKER_HEIGHT = 8;

export type RulerColour = "surface" | "cycleRegion" | "cycleRegionOff" | "accent" | "cycleBarOff" | "textMuted" | "gridBarLine" | "playhead";

export type RulerColours = Record<RulerColour, string>;

export interface RulerFill {
  colour: RulerColour;
  rect: Rect;
}

export interface RulerScene {
  viewport: Viewport;
  gutter: number;
  meter: Meter;
  playheadTick: number;
  cycle: TickRange;
  cycleOn: boolean;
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
  cycleShade: RulerFill;
  cycleBar: RulerFill;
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

const CYCLE_COLOURS_ON = { shade: "cycleRegion", bar: "accent" } as const;
const CYCLE_COLOURS_OFF = { shade: "cycleRegionOff", bar: "cycleBarOff" } as const;

export function rulerPicture({ viewport, gutter, meter, playheadTick, cycle, cycleOn }: RulerScene): RulerPicture {
  const colours = cycleOn ? CYCLE_COLOURS_ON : CYCLE_COLOURS_OFF;
  const { x: cycleX, width: cycleWidth } = tickSpan(cycle, viewport);
  return {
    background: { x: 0, y: 0, width: viewport.width + gutter, height: RULER_HEIGHT },
    gutter,
    gridArea: { x: 0, y: 0, width: viewport.width, height: RULER_HEIGHT },
    cycleShade: { colour: colours.shade, rect: { x: cycleX, y: 0, width: cycleWidth, height: RULER_HEIGHT } },
    cycleBar: { colour: colours.bar, rect: { x: cycleX, y: RULER_HEIGHT - CYCLE_BAR_HEIGHT, width: cycleWidth, height: CYCLE_BAR_HEIGHT } },
    lines: rulerMarks(viewport, meter).map(rulerLine),
    playheadMarker: playheadMarker(pixelCentred(tickToX(playheadTick, viewport))),
  };
}
