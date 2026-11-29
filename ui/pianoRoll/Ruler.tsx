import { useEffect, useRef } from "react";

import { gridPoint, loopFromDrag, rulerTick, xToTick, type Meter, type TickRange, type Viewport } from "./geometry";
import { paintRuler, rulerColours } from "./paintRuler";
import { RULER_HEIGHT, rulerPicture } from "./rulerPicture";

export { RULER_HEIGHT };

const DRAG_START_PX = 3;

export interface RulerProps {
  viewport: Viewport | null;
  gutter: number;
  meter: Meter;
  playheadTick: number;
  loop: TickRange;
  lengthTicks: number;
  grid: number;
  themeVersion: number;
  onSeek(tick: number): void;
  onLoopDrag(range: TickRange | null): void;
  onLoop(range: TickRange): void;
}

export function Ruler(props: RulerProps) {
  const { viewport, gutter, meter, playheadTick, loop, lengthTicks, themeVersion, onLoop } = props;
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const latestProps = useRef(props);
  latestProps.current = props;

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

  const stopGesture = useRef<() => void>(() => {});
  useEffect(() => () => stopGesture.current(), []);

  function gridX(event: { clientX: number; clientY: number }, canvas: Element): number | null {
    const { x } = gridPoint(event, canvas, gutter);
    return x < 0 ? null : x;
  }

  function onMouseDown(event: React.MouseEvent<HTMLCanvasElement>) {
    stopGesture.current();
    const canvas = event.currentTarget;
    const originX = gridX(event, canvas);
    if (event.button !== 0 || !viewport || originX === null) return;
    const secondClickOfDouble = event.detail > 1;
    const fromTick = xToTick(originX, viewport);
    let dragging = false;

    function loopSoFar(pointer: MouseEvent): TickRange | null {
      const { viewport: view, meter: m, lengthTicks: length } = latestProps.current;
      if (!view) return null;
      const x = gridPoint(pointer, canvas, gutter).x;
      dragging ||= Math.abs(x - originX!) >= DRAG_START_PX;
      if (!dragging) return null;
      const unit = pointer.altKey ? m.ticksPerBeat : m.ticksPerBar;
      return loopFromDrag(fromTick, xToTick(x, view), unit, length);
    }
    function onMove(pointer: MouseEvent) {
      const range = loopSoFar(pointer);
      if (range) latestProps.current.onLoopDrag(range);
    }
    function onUp(pointer: MouseEvent) {
      if (pointer.button !== 0) return;
      const range = loopSoFar(pointer);
      stopGesture.current();
      const { viewport: view, grid: step, onSeek, onLoop: setLoop } = latestProps.current;
      if (range) setLoop(range);
      else if (!dragging && !secondClickOfDouble && view) onSeek(rulerTick(originX!, view, step));
    }
    function onKey(event: KeyboardEvent) {
      if (event.key !== "Escape") return;
      event.stopPropagation();
      stopGesture.current();
      latestProps.current.onLoopDrag(null);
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
        boxSizing: "content-box",
        flexShrink: 0,
        cursor: "pointer",
        borderBottom: "1px solid var(--border)",
      }}
    />
  );
}
