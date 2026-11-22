// The strip above the piano roll: bar numbers, beat ticks and the loop. A
// click moves the playhead; a drag sets the loop to the bars it passes over
// (beats with Option held); a double-click loops the whole project.
// Drawing is checked by eye; the maths is in geometry.ts.

import { useEffect, useRef } from "react";

import {
  gridPoint,
  loopFromDrag,
  rulerMarks,
  rulerTick,
  tickToX,
  xToTick,
  type Meter,
  type TickRange,
  type Viewport,
} from "./geometry";

export const RULER_HEIGHT = 22;
/** Height of the solid bar that marks the loop along the ruler's bottom edge. */
const LOOP_BAR_HEIGHT = 3;
/** Pointer travel (px) below which a press-and-release counts as a click. */
const CLICK_SLOP = 3;

export interface RulerProps {
  /** The roll's view; null until it has been measured. */
  viewport: Viewport | null;
  /** Width of the key gutter to the left of the grid, in pixels. */
  gutter: number;
  meter: Meter;
  playheadTick: number;
  /** The loop to show: the project's, or the one being dragged. */
  loop: TickRange;
  /** The project's length: a loop cannot reach past it. */
  lengthTicks: number;
  /** Grid step in ticks: where a click lands. */
  grid: number;
  /** Bumped when the colour theme changes, to redraw. */
  themeVersion: number;
  onSeek(tick: number): void;
  /** The loop a drag in progress would set so far; null when the drag is abandoned. */
  onLoopDrag(range: TickRange | null): void;
  /** Set the loop (a finished drag, or a double-click for the whole project). After a drag, the range last given to `onLoopDrag` is still showing. */
  onLoop(range: TickRange): void;
}

export function Ruler(props: RulerProps) {
  const { viewport, gutter, meter, playheadTick, loop, lengthTicks, themeVersion, onLoop } = props;
  const canvasRef = useRef<HTMLCanvasElement>(null);
  // Window listeners outlive a render, so they read the latest values from here.
  const latest = useRef(props);
  latest.current = props;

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
    // The loop: shaded like the roll below, with a solid bar along the bottom.
    const loopX = tickToX(loop.startTick, viewport);
    const loopWidth = tickToX(loop.endTick, viewport) - loopX;
    ctx.fillStyle = token("--loop-region");
    ctx.fillRect(loopX, 0, loopWidth, RULER_HEIGHT);
    ctx.fillStyle = token("--accent");
    ctx.fillRect(loopX, RULER_HEIGHT - LOOP_BAR_HEIGHT, loopWidth, LOOP_BAR_HEIGHT);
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
    loop.startTick,
    loop.endTick,
    themeVersion,
  ]);

  // A press in progress follows the pointer anywhere in the window until release.
  const stopGesture = useRef<() => void>(() => {});
  useEffect(() => () => stopGesture.current(), []);

  /** Where a pointer event is along the grid, or null over the key gutter. */
  function gridX(event: { clientX: number; clientY: number }, canvas: Element): number | null {
    const { x } = gridPoint(event, canvas, gutter);
    return x < 0 ? null : x;
  }

  function onMouseDown(event: React.MouseEvent<HTMLCanvasElement>) {
    // A press whose release was never seen (it went to a menu, say) is over.
    stopGesture.current();
    const canvas = event.currentTarget;
    const originX = gridX(event, canvas);
    if (event.button !== 0 || !viewport || originX === null) return;
    // The second click of a double-click sets the loop; it does not move the playhead again.
    const repeatClick = event.detail > 1;
    // The drag is held in ticks, so it stays put if the view moves under it.
    const fromTick = xToTick(originX, viewport);
    let dragging = false;

    /** The loop the drag means so far (bars, or beats with Option held), or null while it is still a click. */
    function loopSoFar(pointer: MouseEvent): TickRange | null {
      const { viewport: view, meter: m, lengthTicks: length } = latest.current;
      if (!view) return null;
      const x = gridPoint(pointer, canvas, gutter).x;
      dragging ||= Math.abs(x - originX!) >= CLICK_SLOP;
      if (!dragging) return null;
      const unit = pointer.altKey ? m.ticksPerBeat : m.ticksPerBar;
      return loopFromDrag(fromTick, xToTick(x, view), unit, length);
    }
    function onMove(pointer: MouseEvent) {
      const range = loopSoFar(pointer);
      if (range) latest.current.onLoopDrag(range);
    }
    function onUp(pointer: MouseEvent) {
      if (pointer.button !== 0) return;
      const range = loopSoFar(pointer);
      stopGesture.current();
      const { viewport: view, grid: step, onSeek, onLoop: setLoop } = latest.current;
      if (range) setLoop(range);
      else if (!dragging && !repeatClick && view) onSeek(rulerTick(originX!, view, step));
    }
    function onKey(event: KeyboardEvent) {
      if (event.key !== "Escape") return;
      // Escape abandons the drag and means nothing else while one is under way.
      event.stopPropagation();
      stopGesture.current();
      latest.current.onLoopDrag(null);
    }
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    window.addEventListener("keydown", onKey, true);
    stopGesture.current = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
      window.removeEventListener("keydown", onKey, true);
      stopGesture.current = () => {};
    };
  }

  function onDoubleClick(event: React.MouseEvent<HTMLCanvasElement>) {
    if (gridX(event, event.currentTarget) !== null) onLoop({ startTick: 0, endTick: lengthTicks });
  }

  return (
    <canvas
      ref={canvasRef}
      aria-label="Ruler"
      onMouseDown={onMouseDown}
      onDoubleClick={onDoubleClick}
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
