import { useEffect, useRef } from "react";

import { unitsSpanned, gridPoint, rulerTick, xToTick, type Meter, type TickRange, type Viewport } from "./geometry";
import { paintRuler, rulerColours } from "./paintRuler";
import { DRAG_START_PX } from "./pointerDrag";
import { RULER_HEIGHT, rulerPicture } from "./rulerPicture";

export interface RulerProps {
  viewport: Viewport | null;
  gutter: number;
  meter: Meter;
  playheadTick: number;
  cycle: TickRange;
  cycleOn: boolean;
  lengthTicks: number;
  grid: number;
  themeVersion: number;
  onSeek(tick: number): void;
  onCycleDrag(range: TickRange | null): void;
  onCycle(range: TickRange): void;
}

export function Ruler(props: RulerProps) {
  const { viewport, gutter, meter, playheadTick, cycle, cycleOn, lengthTicks, themeVersion, onCycle } = props;
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const latestProps = useRef(props);
  latestProps.current = props;

  useEffect(() => {
    const canvas = canvasRef.current;
    const ctx = canvas?.getContext("2d");
    if (!canvas || !ctx || !viewport) return;

    const picture = rulerPicture({ viewport, gutter, meter, playheadTick, cycle, cycleOn });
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
    cycle.startTick,
    cycle.endTick,
    cycleOn,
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

    const cycleSoFar = (pointer: MouseEvent): TickRange | null => {
      const { viewport: view, meter: m, lengthTicks: length } = latestProps.current;
      if (!view) return null;
      const x = gridPoint(pointer, canvas, gutter).x;
      dragging ||= Math.abs(x - originX) >= DRAG_START_PX;
      if (!dragging) return null;
      const unit = pointer.altKey ? m.ticksPerBeat : m.ticksPerBar;
      return unitsSpanned(fromTick, xToTick(x, view), unit, length);
    };
    function onMove(pointer: MouseEvent) {
      const range = cycleSoFar(pointer);
      if (range) latestProps.current.onCycleDrag(range);
    }
    const onUp = (pointer: MouseEvent) => {
      if (pointer.button !== 0) return;
      const range = cycleSoFar(pointer);
      stopGesture.current();
      const aPlainClick = !dragging && !secondClickOfDouble;
      const { viewport: view, grid: step, onSeek, onCycle: setCycle } = latestProps.current;
      if (range) setCycle(range);
      else if (aPlainClick && view) onSeek(rulerTick(originX, view, step));
    };
    function onKey(event: KeyboardEvent) {
      if (event.key !== "Escape") return;
      event.stopPropagation();
      stopGesture.current();
      latestProps.current.onCycleDrag(null);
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
    if (gridX(event, event.currentTarget) !== null) onCycle({ startTick: 0, endTick: lengthTicks });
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
        borderBottom: "1px solid var(--divider)",
      }}
    />
  );
}
