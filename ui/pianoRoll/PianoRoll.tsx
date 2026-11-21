// Canvas piano roll. Drawing is checked by eye; the maths lives in geometry.ts.

import { useEffect, useRef, useState } from "react";

import type { ProjectView } from "../transport";
import { fitViewport, noteRect, pitchToY, rowHeight, tickToX, type Viewport } from "./geometry";

const KEY_GUTTER = 44;
const BLACK_KEYS = new Set([1, 3, 6, 8, 10]);
const NOTE_NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/** Read the current theme's colour tokens (they change with the macOS appearance). */
function themeColours() {
  const style = getComputedStyle(document.documentElement);
  const token = (name: string) => style.getPropertyValue(name).trim();
  return {
    surface: token("--surface"),
    keyWhite: token("--key-white"),
    keyBlack: token("--key-black"),
    gridLine: token("--grid-line"),
    gridBarLine: token("--grid-bar-line"),
    textMuted: token("--text-muted"),
    note: token("--note"),
    playhead: token("--playhead"),
    loopRegion: token("--loop-region"),
  };
}

function draw(ctx: CanvasRenderingContext2D, project: ProjectView, vp: Viewport, playheadTick: number) {
  const c = themeColours();
  const row = rowHeight(vp);

  ctx.clearRect(0, 0, vp.width + KEY_GUTTER, vp.height);

  // Pitch rows and the key gutter.
  for (let pitch = vp.lowPitch; pitch <= vp.highPitch; pitch++) {
    const y = pitchToY(pitch, vp);
    const black = BLACK_KEYS.has(pitch % 12);
    ctx.fillStyle = black ? c.keyBlack : c.keyWhite;
    ctx.fillRect(KEY_GUTTER, y, vp.width, row);
    ctx.fillStyle = black ? c.keyBlack : c.surface;
    ctx.fillRect(0, y, KEY_GUTTER, row);
    if (pitch % 12 === 0) {
      ctx.fillStyle = c.textMuted;
      ctx.font = "10px system-ui";
      ctx.textBaseline = "middle";
      ctx.fillText(`${NOTE_NAMES[0]}${Math.floor(pitch / 12) - 1}`, 6, y + row / 2);
    }
  }

  ctx.save();
  ctx.translate(KEY_GUTTER, 0);

  // Loop region.
  const loopX = tickToX(project.loopRange.startTick, vp);
  ctx.fillStyle = c.loopRegion;
  ctx.fillRect(loopX, 0, tickToX(project.loopRange.endTick, vp) - loopX, vp.height);

  // Beat and bar lines.
  for (let tick = vp.startTick; tick <= vp.endTick; tick += project.ticksPerBeat) {
    const x = Math.round(tickToX(tick, vp)) + 0.5;
    ctx.strokeStyle = tick % project.ticksPerBar === 0 ? c.gridBarLine : c.gridLine;
    ctx.beginPath();
    ctx.moveTo(x, 0);
    ctx.lineTo(x, vp.height);
    ctx.stroke();
  }

  // Notes.
  ctx.fillStyle = c.note;
  for (const note of project.notes) {
    const r = noteRect(note, vp);
    ctx.globalAlpha = 0.55 + 0.45 * (note.velocity / 127);
    ctx.fillRect(r.x + 0.5, r.y + 1, Math.max(r.width - 1, 1), r.height - 2);
  }
  ctx.globalAlpha = 1;

  // Playhead.
  const px = Math.round(tickToX(playheadTick, vp)) + 0.5;
  ctx.strokeStyle = c.playhead;
  ctx.lineWidth = 2;
  ctx.beginPath();
  ctx.moveTo(px, 0);
  ctx.lineTo(px, vp.height);
  ctx.stroke();

  ctx.restore();
}

export function PianoRoll({ project, playheadTick }: { project: ProjectView; playheadTick: number }) {
  const containerRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [size, setSize] = useState({ width: 0, height: 0 });
  const [themeVersion, setThemeVersion] = useState(0);

  // Track the container size.
  useEffect(() => {
    const el = containerRef.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(([entry]) => {
      const { width, height } = entry.contentRect;
      setSize({ width: Math.floor(width), height: Math.floor(height) });
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  // Redraw when the macOS appearance switches between light and dark.
  useEffect(() => {
    const query = window.matchMedia?.("(prefers-color-scheme: dark)");
    if (!query) return;
    const onChange = () => setThemeVersion((v) => v + 1);
    query.addEventListener("change", onChange);
    return () => query.removeEventListener("change", onChange);
  }, []);

  useEffect(() => {
    const canvas = canvasRef.current;
    const ctx = canvas?.getContext("2d");
    if (!canvas || !ctx || size.width <= KEY_GUTTER || size.height === 0) return;

    const dpr = window.devicePixelRatio || 1;
    canvas.width = size.width * dpr;
    canvas.height = size.height * dpr;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    const vp = fitViewport(project.notes, project.loopRange, {
      width: size.width - KEY_GUTTER,
      height: size.height,
    });
    draw(ctx, project, vp, playheadTick);
  }, [project, playheadTick, size, themeVersion]);

  return (
    <div ref={containerRef} style={{ flex: 1, minHeight: 0, position: "relative" }}>
      <canvas
        ref={canvasRef}
        aria-label="Piano roll"
        style={{ position: "absolute", inset: 0, width: "100%", height: "100%" }}
      />
    </div>
  );
}
