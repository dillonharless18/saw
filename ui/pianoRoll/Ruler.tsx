// The strip above the piano roll: bar numbers, beat ticks and the loop. A
// click moves the playhead; a drag sets the loop to the bars it passes over
// (beats with Option held); a double-click loops the whole project.
// Drawing is checked by eye; the maths is in geometry.ts.

import { useEffect, useRef } from "react";

import { gridPoint, loopFromDrag, rulerTick, xToTick, type Meter, type TickRange, type Viewport } from "./geometry";
import { paintRuler, rulerColours } from "./paintRuler";
import { RULER_HEIGHT, rulerPicture } from "./rulerPicture";

export { RULER_HEIGHT };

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

    const picture = rulerPicture({ viewport, gutter, meter, playheadTick, loop });
    const dpr = window.devicePixelRatio || 1;
    canvas.width = picture.background.width * dpr;
    canvas.height = picture.background.height * dpr;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    paintRuler(ctx, rulerColours(), picture);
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
