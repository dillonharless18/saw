import type { Rect } from "./geometry";
import { clipToGrid, themeColours } from "./painting";
import type { RulerColour, RulerColours, RulerFill, RulerLine, RulerPicture, Triangle } from "./rulerPicture";

const COLOUR_TOKENS: Record<RulerColour, string> = {
  surface: "--surface",
  cycleRegion: "--cycle-region",
  cycleRegionOff: "--cycle-region-off",
  onFill: "--on-fill",
  cycleBarOff: "--cycle-bar-off",
  textMuted: "--text-muted",
  gridBarLine: "--grid-bar-line",
  playhead: "--playhead",
};

const LABEL_FONT = "11px system-ui";

export function rulerColours(): RulerColours {
  return themeColours(COLOUR_TOKENS);
}

type Ctx = CanvasRenderingContext2D;

function fill(ctx: Ctx, colour: string, r: Rect) {
  ctx.fillStyle = colour;
  ctx.fillRect(r.x, r.y, r.width, r.height);
}

function paintFill(ctx: Ctx, colours: RulerColours, { colour, rect }: RulerFill) {
  fill(ctx, colours[colour], rect);
}

function paintLine(ctx: Ctx, colours: RulerColours, { x, top, bottom, colour, label }: RulerLine) {
  ctx.strokeStyle = colours[colour];
  ctx.beginPath();
  ctx.moveTo(x, top);
  ctx.lineTo(x, bottom);
  ctx.stroke();
  if (!label) return;
  ctx.fillStyle = colours.textMuted;
  ctx.fillText(label.text, label.x, label.y);
}

function paintPlayheadMarker(ctx: Ctx, colours: RulerColours, [left, right, tip]: Triangle) {
  ctx.fillStyle = colours.playhead;
  ctx.beginPath();
  ctx.moveTo(left.x, left.y);
  ctx.lineTo(right.x, right.y);
  ctx.lineTo(tip.x, tip.y);
  ctx.closePath();
  ctx.fill();
}

export function paintRuler(ctx: Ctx, colours: RulerColours, picture: RulerPicture) {
  fill(ctx, colours.surface, picture.background);
  ctx.save();
  clipToGrid(ctx, picture.gutter, picture.gridArea);
  paintFill(ctx, colours, picture.cycleShade);
  paintFill(ctx, colours, picture.cycleBar);
  ctx.font = LABEL_FONT;
  ctx.textBaseline = "top";
  for (const line of picture.lines) paintLine(ctx, colours, line);
  paintPlayheadMarker(ctx, colours, picture.playheadMarker);
  ctx.restore();
}
