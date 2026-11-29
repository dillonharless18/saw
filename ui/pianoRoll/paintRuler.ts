import type { Rect } from "./geometry";
import type { RulerColour, RulerColours, RulerLine, RulerPicture, Triangle } from "./rulerPicture";

const COLOUR_TOKENS: Record<RulerColour, string> = {
  surface: "--surface",
  loopRegion: "--loop-region",
  accent: "--accent",
  textMuted: "--text-muted",
  gridBarLine: "--grid-bar-line",
  playhead: "--playhead",
};

const LABEL_FONT = "11px system-ui";

export function rulerColours(): RulerColours {
  const style = getComputedStyle(document.documentElement);
  const entries = Object.entries(COLOUR_TOKENS).map(([colour, token]) => [colour, style.getPropertyValue(token).trim()]);
  return Object.fromEntries(entries) as RulerColours;
}

type Ctx = CanvasRenderingContext2D;

function fill(ctx: Ctx, colour: string, r: Rect) {
  ctx.fillStyle = colour;
  ctx.fillRect(r.x, r.y, r.width, r.height);
}

function clipToGrid(ctx: Ctx, gutter: number, area: Rect) {
  ctx.translate(gutter, 0);
  ctx.beginPath();
  ctx.rect(area.x, area.y, area.width, area.height);
  ctx.clip();
}

function paintLine(ctx: Ctx, colours: RulerColours, { x, top, colour, label }: RulerLine, bottom: number) {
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
  fill(ctx, colours.loopRegion, picture.loopShade);
  fill(ctx, colours.accent, picture.loopBar);
  ctx.font = LABEL_FONT;
  ctx.textBaseline = "top";
  for (const line of picture.lines) paintLine(ctx, colours, line, picture.gridArea.height);
  paintPlayheadMarker(ctx, colours, picture.playheadMarker);
  ctx.restore();
}
