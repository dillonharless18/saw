// The strip above the piano roll: bar numbers and beat ticks. A click moves
// the playhead. Drawing is checked by eye; the maths is in geometry.ts.

import { useEffect, useRef } from "react";

import { rulerMarks, rulerTick, tickToX, type Meter, type Viewport } from "./geometry";

export const RULER_HEIGHT = 22;

export interface RulerProps {
  /** The roll's view; null until it has been measured. */
  viewport: Viewport | null;
  /** Width of the key gutter to the left of the grid, in pixels. */
  gutter: number;
  meter: Meter;
  playheadTick: number;
  /** Grid step in ticks: where a click lands. */
  grid: number;
  /** Bumped when the colour theme changes, to redraw. */
  themeVersion: number;
  onSeek(tick: number): void;
}

export function Ruler({ viewport, gutter, meter, playheadTick, grid, themeVersion, onSeek }: RulerProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    const ctx = canvas?.getContext("2d");
    if (!canvas || !ctx || !viewport) return;

    const style = getComputedStyle(document.documentElement);
    const token = (name: string) => style.getPropertyValue(name).trim();
    const width = viewport.width + gutter;
    const dpr = window.devicePixelRatio || 1;
    canvas.width = width * dpr;
    canvas.height = RULER_HEIGHT * dpr;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    ctx.fillStyle = token("--surface");
    ctx.fillRect(0, 0, width, RULER_HEIGHT);
    ctx.save();
    ctx.translate(gutter, 0);
    // A scrolled view has marks to the left of the grid: keep them off the gutter.
    ctx.beginPath();
    ctx.rect(0, 0, viewport.width, RULER_HEIGHT);
    ctx.clip();
    ctx.font = "11px system-ui";
    ctx.textBaseline = "top";
    for (const mark of rulerMarks(viewport, meter)) {
      const x = Math.round(mark.x) + 0.5;
      const numbered = mark.bar !== null;
      ctx.strokeStyle = token(numbered ? "--text-muted" : "--grid-bar-line");
      ctx.beginPath();
      ctx.moveTo(x, numbered ? 0 : RULER_HEIGHT - 6);
      ctx.lineTo(x, RULER_HEIGHT);
      ctx.stroke();
      if (numbered) {
        ctx.fillStyle = token("--text-muted");
        ctx.fillText(String(mark.bar), x + 4, 3);
      }
    }
    // The playhead's marker, so the ruler shows where a click put it.
    const px = Math.round(tickToX(playheadTick, viewport)) + 0.5;
    ctx.fillStyle = token("--playhead");
    ctx.beginPath();
    ctx.moveTo(px - 5, RULER_HEIGHT - 8);
    ctx.lineTo(px + 5, RULER_HEIGHT - 8);
    ctx.lineTo(px, RULER_HEIGHT);
    ctx.closePath();
    ctx.fill();
    ctx.restore();
    // The viewport is a fresh object every render; redraw only when what it holds changes.
  }, [
    viewport?.startTick,
    viewport?.endTick,
    viewport?.width,
    gutter,
    meter.ticksPerBeat,
    meter.ticksPerBar,
    playheadTick,
    themeVersion,
  ]);

  function onClick(event: React.MouseEvent<HTMLCanvasElement>) {
    if (!viewport) return;
    const rect = event.currentTarget.getBoundingClientRect();
    const x = event.clientX - rect.left - gutter;
    if (x < 0) return; // over the key gutter
    onSeek(rulerTick(x, viewport, grid));
  }

  return (
    <canvas
      ref={canvasRef}
      aria-label="Ruler"
      onClick={onClick}
      style={{
        display: "block",
        width: "100%",
        height: RULER_HEIGHT,
        // The border sits outside the 22 px the canvas is drawn at, or the drawing is squashed.
        boxSizing: "content-box",
        flexShrink: 0,
        cursor: "pointer",
        borderBottom: "1px solid var(--border)",
      }}
    />
  );
}
