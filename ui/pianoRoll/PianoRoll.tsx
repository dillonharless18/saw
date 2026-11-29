import { useEffect, useRef, useState } from "react";

import type { EditCommand, NoteRef, NoteView, PadView, ProjectView } from "../bridge";
import { dragEffect, gestureOutcome, pressOutcome, type Drag, type PressOutcome } from "./editing";
import { paintRoll, themeColours } from "./paintRoll";
import { rollPicture } from "./rollPicture";
import { Ruler } from "./Ruler";
import { fitted, follow, isFitted, keepInside, scrollBy, showing, zoomAt, type View, type ViewLimits } from "./view";
import {
  cursorAt,
  firstPitchRange,
  gridPoint as pointOnGrid,
  nextPitchRange,
  rollRows,
  rowsFor,
  samePitchRange,
  viewportOf,
  reachableTick,
  sameTickRange,
  type PitchRange,
  type Point,
  type TickRange,
  type Viewport,
} from "./geometry";

const KEY_GUTTER = 44;
export const PAD_GUTTER = 76;
const NONE_BEHIND: readonly NoteView[] = [];

type TakenPress = Exclude<PressOutcome, { kind: "ignore" }>;

export const WHEEL_ZOOM_RATE = 0.01;
const MAX_WHEEL_ZOOM_STEP = 70;
const PX_PER_WHEEL_LINE = 16;

function ranOffView(view: View, before: number, now: number): boolean {
  const inView = (tick: number) => tick >= view.startTick && tick < view.endTick;
  return inView(before) && !inView(now);
}

function blurFocusedField() {
  if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
}

function clearPageSelection() {
  window.getSelection()?.removeAllRanges();
}

export interface PianoRollProps {
  project: ProjectView;
  behind?: readonly NoteView[];
  pads?: readonly PadView[] | null;
  home?: PitchRange | null;
  playheadTick: number;
  selection: readonly NoteRef[];
  grid: number;
  onEdit(command: EditCommand): void;
  onAudition?(pitch: number): void;
  onSelect(selection: NoteRef[]): void;
  onSeek(tick: number): void;
  playing: boolean;
  viewRequest: ViewRequest;
  onViewChange?(view: View): void;
  onPreview?(preview: DragEffect | null): void;
}

export interface ViewRequest {
  serial: number;
  show: "all" | View;
}

export const NO_VIEW_REQUEST: ViewRequest = { serial: 0, show: "all" };

export interface DragEffect {
  landedNotes: NoteView[];
}

export function PianoRoll({
  project,
  behind = NONE_BEHIND,
  pads = null,
  home = null,
  playheadTick,
  selection,
  grid,
  onEdit,
  onAudition,
  onSelect,
  onSeek,
  playing,
  viewRequest,
  onViewChange,
  onPreview,
}: PianoRollProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [size, setSize] = useState({ width: 0, height: 0 });
  const [themeVersion, setThemeVersion] = useState(0);
  const [drag, setDrag] = useState<Drag | null>(null);
  const [loopDrag, setLoopDrag] = useState<TickRange | null>(null);
  const loop = loopDrag ?? project.loopRange;
  useEffect(() => setLoopDrag(null), [project]);

  const onPads = Boolean(pads);
  const [pianoRange, setPianoRange] = useState<PitchRange>(() => firstPitchRange(project.notes, home, onPads));
  const [fittedHome, setFittedHome] = useState(home);
  const elsewhere = !samePitchRange(fittedHome, home);
  if (elsewhere) setFittedHome(home);
  const nextRange = nextPitchRange(pianoRange, project.notes, home, onPads, elsewhere);
  if (!samePitchRange(nextRange, pianoRange)) setPianoRange(nextRange);
  const rows = rowsFor(pads, pianoRange);
  const drawnRows = rollRows(pianoRange, project.key, pads);
  const gutter = onPads ? PAD_GUTTER : KEY_GUTTER;

  const limits: ViewLimits = { lengthTicks: project.lengthTicks, minSpanTicks: project.ticksPerBeat };
  const [view, setView] = useState<View>(() => fitted(limits));
  const fittedOnRequest = useRef(true);
  const [limitsSeen, setLimitsSeen] = useState(limits);
  if (limitsSeen.lengthTicks !== limits.lengthTicks || limitsSeen.minSpanTicks !== limits.minSpanTicks) {
    setView(keepInside(view, fittedOnRequest.current, limits));
    setLimitsSeen(limits);
  }

  const vp = viewportOf(view, rows, size, gutter);

  const latest = useRef({ vp, project, selection, grid, limits, playheadTick, onEdit, onSelect });
  latest.current = { vp, project, selection, grid, limits, playheadTick, onEdit, onSelect };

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
    if (!canvas || !ctx || !vp) return;

    const dpr = window.devicePixelRatio || 1;
    canvas.width = size.width * dpr;
    canvas.height = size.height * dpr;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const picture = rollPicture({ project, behind, vp, playheadTick, selection, drag, grid, loop, rows: drawnRows, gutter });
    paintRoll(ctx, themeColours(), picture);
  }, [project, behind, pads, playheadTick, size, pianoRange.lowPitch, pianoRange.highPitch, view, themeVersion, selection, drag, grid, loop.startTick, loop.endTick]);

  const wheelArea = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const area = wheelArea.current;
    if (!area) return;
    function onWheel(event: WheelEvent) {
      const { vp: shown, limits: bounds } = latest.current;
      if (!shown) return;
      event.preventDefault();
      if (gestureInProgress()) return;
      const pxPerDelta = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? PX_PER_WHEEL_LINE : 1;
      const x = Math.min(Math.max(gridPoint(event).x, 0), shown.width);
      const zooming = event.ctrlKey || event.metaKey;
      const mostlyMoved = (Math.abs(event.deltaX) > Math.abs(event.deltaY) ? event.deltaX : event.deltaY) * pxPerDelta;
      const step = Math.min(Math.max(event.deltaY * pxPerDelta, -MAX_WHEEL_ZOOM_STEP), MAX_WHEEL_ZOOM_STEP);
      setView((now) => {
        const ticksPerPx = (now.endTick - now.startTick) / shown.width;
        const next = zooming
          ? zoomAt(now, now.startTick + x * ticksPerPx, Math.exp(step * WHEEL_ZOOM_RATE), bounds)
          : scrollBy(now, mostlyMoved * ticksPerPx, bounds);
        fittedOnRequest.current = isFitted(next, bounds);
        return next;
      });
    }
    area.addEventListener("wheel", onWheel, { passive: false });
    return () => area.removeEventListener("wheel", onWheel);
  }, []);

  const viewListener = useRef(onViewChange);
  viewListener.current = onViewChange;
  useEffect(() => viewListener.current?.(view), [view.startTick, view.endTick]);

  useEffect(() => {
    if (viewRequest.serial === 0) return;
    const { limits: bounds } = latest.current;
    const next = viewRequest.show === "all" ? fitted(bounds) : showing(viewRequest.show, bounds);
    fittedOnRequest.current = isFitted(next, bounds);
    setView(next);
  }, [viewRequest]);

  const lastPlayheadTick = useRef(playheadTick);
  const viewNow = useRef(view);
  viewNow.current = view;
  useEffect(() => {
    const ranOff = ranOffView(viewNow.current, lastPlayheadTick.current, playheadTick);
    lastPlayheadTick.current = playheadTick;
    if (playing && ranOff && !gestureInProgress()) {
      fittedOnRequest.current = false;
      setView((now) => follow(now, playheadTick, latest.current.limits));
    }
  }, [playheadTick, playing]);
  useEffect(() => {
    if (!playing) return;
    setView((now) => follow(now, latest.current.playheadTick, latest.current.limits));
  }, [playing]);

  const previewListener = useRef(onPreview);
  previewListener.current = onPreview;
  const lastReportedText = useRef("null");
  function reportPreview(effect: DragEffect | null) {
    const text = JSON.stringify(effect);
    if (text === lastReportedText.current) return;
    lastReportedText.current = text;
    previewListener.current?.(effect);
  }
  useEffect(() => {
    const { vp: view, project: shown, grid: step } = latest.current;
    reportPreview(dragEffect(drag, shown.lengthTicks, view, step));
  }, [drag]);
  useEffect(() => () => reportPreview(null), []);

  function gridPoint(event: { clientX: number; clientY: number }): Point {
    return pointOnGrid(event, canvasRef.current, gutter);
  }

  const dragRef = useRef<Drag | null>(null);
  const gestureInProgress = () => dragRef.current !== null;
  const stopGesture = useRef<() => void>(() => {});
  useEffect(() => () => stopGesture.current(), []);

  function startGesture(start: Drag) {
    dragRef.current = start;
    setDrag(start);
    function onMove(event: MouseEvent) {
      if (!dragRef.current) return;
      dragRef.current = { ...dragRef.current, current: gridPoint(event) };
      setDrag(dragRef.current);
    }
    function onUp(event: MouseEvent) {
      stopGesture.current();
      const done = dragRef.current && { ...dragRef.current, current: gridPoint(event) };
      dragRef.current = null;
      setDrag(null);
      const view = latest.current.vp;
      if (done && view) finish(done, view);
    }
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    stopGesture.current = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
  }

  function finish(done: Drag, view: Viewport) {
    const { project, selection, grid, onEdit, onSelect } = latest.current;
    const outcome = gestureOutcome(done, project, selection, grid, view);
    if (!outcome) return;
    if ("select" in outcome) onSelect(outcome.select);
    else onEdit(outcome.edit);
  }

  function takeThePress(event: React.MouseEvent<HTMLCanvasElement>) {
    event.preventDefault();
    blurFocusedField();
    clearPageSelection();
  }

  function onMouseDown(event: React.MouseEvent<HTMLCanvasElement>) {
    if (event.button !== 0 || !vp) return;
    const point = gridPoint(event);
    const press = pressOutcome(point, event.shiftKey, project, selection, vp, pads);
    if (press.kind === "ignore") return;
    takeThePress(event);
    runPress(press, { origin: point, current: point, additive: event.shiftKey });
  }

  function runPress(press: TakenPress, base: Pick<Drag, "origin" | "current" | "additive">) {
    if (press.kind === "audition") return onAudition?.(press.pitch);
    if (press.kind === "box") return startGesture({ ...base, kind: "box", notes: [] });
    if (press.kind === "toggle") return onSelect(press.selection);
    if (press.select) onSelect(press.select);
    startGesture({ ...base, kind: press.kind, notes: press.notes, grabbed: press.grabbed });
  }

  function onHover(event: React.MouseEvent<HTMLCanvasElement>) {
    if (drag || !vp || !canvasRef.current) return;
    canvasRef.current.style.cursor = cursorAt(gridPoint(event), project.notes, vp, Boolean(pads));
  }

  function seekWithinReach(tick: number) {
    onSeek(reachableTick(tick, project.loopRange));
  }

  function setLoop({ startTick, endTick }: TickRange) {
    if (!sameTickRange({ startTick, endTick }, project.loopRange)) onEdit({ type: "setLoop", startTick, endTick });
    else setLoopDrag(null);
  }

  return (
    <div ref={wheelArea} style={{ flex: 1, minWidth: 0, minHeight: 0, display: "flex", flexDirection: "column" }}>
      <Ruler
        viewport={vp}
        gutter={gutter}
        meter={project}
        playheadTick={playheadTick}
        loop={loop}
        lengthTicks={project.lengthTicks}
        grid={grid}
        themeVersion={themeVersion}
        onSeek={seekWithinReach}
        onLoopDrag={setLoopDrag}
        onLoop={setLoop}
      />
      <div ref={containerRef} style={{ flex: 1, minHeight: 0, position: "relative" }}>
        <canvas
          ref={canvasRef}
          aria-label={pads ? "Step grid" : "Piano roll"}
          data-notes-behind={behind.length}
          onMouseDown={onMouseDown}
          onMouseMove={onHover}
          style={{ position: "absolute", inset: 0, width: "100%", height: "100%" }}
        />
      </div>
    </div>
  );
}
