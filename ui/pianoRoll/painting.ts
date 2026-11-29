import type { Rect } from "./geometry";

export function themeColours<Colour extends string>(tokens: Record<Colour, string>): Record<Colour, string> {
  const style = getComputedStyle(document.documentElement);
  const entries = Object.entries<string>(tokens).map(([colour, token]) => [colour, style.getPropertyValue(token).trim()]);
  return Object.fromEntries(entries) as Record<Colour, string>;
}

export function clipToGrid(ctx: CanvasRenderingContext2D, gutter: number, area: Rect) {
  ctx.translate(gutter, 0);
  ctx.beginPath();
  ctx.rect(area.x, area.y, area.width, area.height);
  ctx.clip();
}
