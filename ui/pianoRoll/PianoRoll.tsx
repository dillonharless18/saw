// Canvas piano roll. Drawing is checked by eye; the maths lives in geometry.ts
// and editing.ts. Edits never touch the project here: each gesture becomes one
// command for the Rust core, and the roll redraws from the project it returns.

import { useEffect, useRef, useState } from "react";

import { noteKey, noteKeys, sameNote, type EditCommand, type NoteRef, type NoteView, type PadView, type ProjectView } from "../bridge";
import { dragPreview, landed, snapDown, type Drag } from "./editing";
import { paintRoll, themeColours } from "./paintRoll";
import { rollPicture } from "./rollPicture";
import { Ruler } from "./Ruler";
import { fitted, follow, isFitted, keepInside, scrollBy, showing, zoomAt, type View, type ViewLimits } from "./view";
import {
  gridPoint as pointOnGrid,
  hitTest,
  notesInBox,
  padRows,
  pitchAt,
  pointToCell,
  rollRows,
  semitoneRows,
  stablePitchRange,
  type PitchRange,
  type Point,
  type TickRange,
  type Viewport,
} from "./geometry";

const KEY_GUTTER = 44;
/** Width (px) of the gutter on a drum track, where it holds the pads' names. */
export const PAD_GUTTER = 76;
/** No other track's notes to draw. */
const NONE_BEHIND: readonly NoteView[] = [];
/** Pointer travel (px) below which a press-and-release counts as a click. */
const CLICK_SLOP = 3;
const NEW_NOTE_VELOCITY = 100;

/**
 * How fast the wheel zooms: the view's span is multiplied by
 * e^(wheel movement × this), so equal movements zoom by equal ratios.
 */
export const WHEEL_ZOOM_RATE = 0.01;
/** The most one wheel event may zoom by (a mouse wheel's notch is far bigger than a pinch's steps). */
const MAX_WHEEL_ZOOM_STEP = 70;
/** Pixels to a line, for wheels that report lines. */
const WHEEL_LINE_PX = 16;

const refOf = (n: NoteView): NoteRef => ({ clipId: n.clipId, noteId: n.noteId });

/** The command for a new note, or a new hit: one grid step long, at the velocity every new one has. */
function newNote(trackId: number, pitch: number, startTick: number, grid: number): EditCommand {
  return { type: "addNote", trackId, pitch, startTick, durationTicks: grid, velocity: NEW_NOTE_VELOCITY };
}

export interface PianoRollProps {
  /** The project with the track being edited: its notes are the ones drawn in full and worked on. */
  project: ProjectView;
  /** The other tracks' notes, drawn faintly behind and never selected or edited. */
  behind?: readonly NoteView[];
  /**
   * The kit's pads, if the track being edited is a drum track: its rows are
   * then the pads, each named, in place of piano keys.
   */
  pads?: readonly PadView[] | null;
  /**
   * The rows the track has while it has no notes: where its sound sits
   * (low, for a bass). When this changes (another sound is showing), the
   * rows are fitted afresh.
   */
  home?: PitchRange | null;
  playheadTick: number;
  selection: readonly NoteRef[];
  /** Grid step in ticks: where clicks land and how far drags move. */
  grid: number;
  onEdit(command: EditCommand): void;
  /** Play the pad whose hits are written as this pitch: its name was clicked. */
  onAudition?(pitch: number): void;
  onSelect(selection: NoteRef[]): void;
  /** Move the playhead to a tick (a click on the ruler). */
  onSeek(tick: number): void;
  /** Whether the transport is playing: the view follows the playhead only then. */
  playing: boolean;
  /** A stretch of the project to bring into view: each new request is acted on once. */
  viewRequest: ViewRequest;
  /** The stretch in view, whenever it changes (and as the roll first shows). */
  onViewChange?(view: View): void;
  /** What a drag in progress would do to which notes, or null when none is. */
  onPreview?(preview: DragEffect | null): void;
}

/**
 * A request to bring a stretch of the project into view. `serial` counts
 * the requests from 1, so that asking for the same stretch twice is two
 * requests; 0 is none yet.
 */
export interface ViewRequest {
  serial: number;
  /** What to show: the whole project, or a stretch of it (kept inside the project). */
  show: "all" | View;
}

/** No stretch has been asked for. */
export const NO_VIEW_REQUEST: ViewRequest = { serial: 0, show: "all" };

/** The effect so far of a move or resize being dragged. */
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
  // The loop being dragged out on the ruler, shown in place of the project's until it is set.
  const [loopDrag, setLoopDrag] = useState<TickRange | null>(null);
  const loop = loopDrag ?? project.loopRange;
  // A dragged loop stays on show after release until the core has answered
  // (with any project, changed or not), so the old loop does not flash back.
  useEffect(() => setLoopDrag(null), [project]);

  // Keep the rows still while editing; widen only if a note lands outside them.
  const [pianoRange, setPianoRange] = useState<PitchRange>(() =>
    stablePitchRange(null, pads ? [] : project.notes, home ?? undefined),
  );
  // Where the sound the rows were last fitted for sits. Another sound is another place to start from.
  const [fittedHome, setFittedHome] = useState(home);
  const elsewhere = fittedHome?.lowPitch !== home?.lowPitch || fittedHome?.highPitch !== home?.highPitch;
  if (elsewhere) setFittedHome(home);
  const nextRange = pads ? pianoRange : stablePitchRange(elsewhere ? null : pianoRange, project.notes, home ?? undefined);
  if (nextRange.lowPitch !== pianoRange.lowPitch || nextRange.highPitch !== pianoRange.highPitch) {
    setPianoRange(nextRange);
  }
  // A drum track's rows are its pads, whatever notes it holds; its gutter is wide enough for their names.
  const rows = pads ? padRows(pads) : semitoneRows(pianoRange);
  const drawnRows = rollRows(pianoRange, project.key, pads);
  const gutter = pads ? PAD_GUTTER : KEY_GUTTER;

  // The stretch of the project on screen: all of it until you zoom or scroll.
  const limits: ViewLimits = { lengthTicks: project.lengthTicks, minSpanTicks: project.ticksPerBeat };
  const [view, setView] = useState<View>(() => fitted(limits));
  // Whether the view is showing the whole project because that is what was
  // asked for (not because a zoomed view happens to match a shortened project).
  const leftFitted = useRef(true);
  const [limitsSeen, setLimitsSeen] = useState(limits);
  if (limitsSeen.lengthTicks !== limits.lengthTicks || limitsSeen.minSpanTicks !== limits.minSpanTicks) {
    // The project's length changed: a fitted view stays fitted, any other stays inside.
    setView(keepInside(view, leftFitted.current, limits));
    setLimitsSeen(limits);
  }

  const vp: Viewport | null =
    size.width > gutter && size.height > 0
      ? {
          startTick: view.startTick,
          endTick: view.endTick,
          rows,
          width: size.width - gutter,
          height: size.height,
        }
      : null;

  // Window listeners outlive a render, so they read the latest values from here.
  const latest = useRef({ vp, project, selection, grid, limits, playheadTick, onEdit, onSelect });
  latest.current = { vp, project, selection, grid, limits, playheadTick, onEdit, onSelect };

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
    if (!canvas || !ctx || !vp) return;

    const dpr = window.devicePixelRatio || 1;
    canvas.width = size.width * dpr;
    canvas.height = size.height * dpr;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const picture = rollPicture({ project, behind, vp, playheadTick, selection, drag, grid, loop, rows: drawnRows, gutter });
    paintRoll(ctx, themeColours(), picture);
    // vp is derived from size, the gutter, the pads or the pitch range, and the view.
  }, [project, behind, pads, playheadTick, size, pianoRange.lowPitch, pianoRange.highPitch, view, themeVersion, selection, drag, grid, loop.startTick, loop.endTick]);

  // Pinch or ⌘-scroll zooms around the pointer; a swipe or the wheel slides
  // along the timeline. Registered by hand because the page must be stopped
  // from scrolling or zooming, which React's own wheel handler cannot do.
  const wheelArea = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const area = wheelArea.current;
    if (!area) return;
    function onWheel(event: WheelEvent) {
      const { vp: shown, limits: bounds } = latest.current;
      if (!shown) return;
      event.preventDefault();
      // A drag reads its start through the view; moving the view under it would shift the note.
      if (dragRef.current) return;
      const lines = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? WHEEL_LINE_PX : 1;
      const x = Math.min(Math.max(gridPoint(event).x, 0), shown.width);
      const zooming = event.ctrlKey || event.metaKey;
      // Whichever way the fingers mostly moved: the roll only scrolls sideways.
      const moved = (Math.abs(event.deltaX) > Math.abs(event.deltaY) ? event.deltaX : event.deltaY) * lines;
      const step = Math.min(Math.max(event.deltaY * lines, -MAX_WHEEL_ZOOM_STEP), MAX_WHEEL_ZOOM_STEP);
      setView((now) => {
        // Worked out from the view as it is now, so several events before a redraw add up exactly.
        const ticksPerPx = (now.endTick - now.startTick) / shown.width;
        const next = zooming
          ? zoomAt(now, now.startTick + x * ticksPerPx, Math.exp(step * WHEEL_ZOOM_RATE), bounds)
          : scrollBy(now, moved * ticksPerPx, bounds);
        leftFitted.current = isFitted(next, bounds);
        return next;
      });
    }
    area.addEventListener("wheel", onWheel, { passive: false });
    return () => area.removeEventListener("wheel", onWheel);
  }, []);

  // Whoever asked is told the stretch in view, as it first is and whenever it moves.
  const viewListener = useRef(onViewChange);
  viewListener.current = onViewChange;
  useEffect(() => viewListener.current?.(view), [view.startTick, view.endTick]);

  // A request for a stretch to be shown: the whole project (the Fit command), or some of its bars.
  useEffect(() => {
    if (viewRequest.serial === 0) return;
    const { limits: bounds } = latest.current;
    const next = viewRequest.show === "all" ? fitted(bounds) : showing(viewRequest.show, bounds);
    leftFitted.current = isFitted(next, bounds);
    setView(next);
  }, [viewRequest]);

  // During playback, page the view when the playhead runs off it (or wraps
  // round to before it). Only when it was in view a moment ago: if you have
  // scrolled away to look at something else, the view stays where you put it.
  // And not while a note is being dragged, which would move the grid under the pointer.
  const lastPlayheadTick = useRef(playheadTick);
  const viewNow = useRef(view);
  viewNow.current = view;
  useEffect(() => {
    const shown = viewNow.current;
    const inView = (tick: number) => tick >= shown.startTick && tick < shown.endTick;
    // "Was in view" is judged against the view as it is now, so scrolling away counts as leaving it yourself.
    const ranOff = inView(lastPlayheadTick.current) && !inView(playheadTick);
    lastPlayheadTick.current = playheadTick;
    if (playing && ranOff && !dragRef.current) {
      leftFitted.current = false;
      setView((now) => follow(now, playheadTick, latest.current.limits));
    }
  }, [playheadTick, playing]);
  // Starting playback brings the playhead into view, wherever you had scrolled to.
  useEffect(() => {
    if (!playing) return;
    setView((now) => follow(now, latest.current.playheadTick, latest.current.limits));
  }, [playing]);

  // Tell the app what a drag would do, as it happens, so it can say where a note would land.
  const previewListener = useRef(onPreview);
  previewListener.current = onPreview;
  // What was last reported, as text, so a pointer move that changes nothing reports nothing.
  const reported = useRef("null");
  function reportPreview(effect: DragEffect | null) {
    const text = JSON.stringify(effect);
    if (text === reported.current) return;
    reported.current = text;
    previewListener.current?.(effect);
  }
  useEffect(() => {
    const view = latest.current.vp;
    if (!drag || drag.kind === "box" || !view) reportPreview(null);
    else {
      const effect = dragPreview(drag, latest.current.project.lengthTicks, view, latest.current.grid);
      reportPreview({ landedNotes: drag.notes.map((note) => landed(note, effect, view.rows)) });
    }
  }, [drag]);
  // A roll that goes away mid-drag must not leave its preview behind.
  useEffect(() => () => reportPreview(null), []);

  /** A pointer position in grid pixels (left of 0 is the key gutter). */
  function gridPoint(event: { clientX: number; clientY: number }): Point {
    return pointOnGrid(event, canvasRef.current, gutter);
  }

  // A gesture in progress follows the pointer anywhere in the window until release.
  const dragRef = useRef<Drag | null>(null);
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

  /** Turn a finished gesture into a selection change or one core command. */
  function finish(done: Drag, view: Viewport) {
    const { project, selection, grid, onEdit, onSelect } = latest.current;
    const travel = Math.hypot(done.current.x - done.origin.x, done.current.y - done.origin.y);
    const from = pointToCell(done.origin, view);
    const refs = done.notes.map(refOf);
    const clicked = travel < CLICK_SLOP;
    const effect = dragPreview(done, project.lengthTicks, view, grid);

    if (clicked && done.grabbed) {
      // A plain click on a note picks it alone, even out of a larger selection.
      onSelect([refOf(done.grabbed)]);
    } else if (effect.move) {
      const { deltaTicks, deltaRows } = effect.move;
      if (deltaTicks !== 0 || deltaRows !== 0) onEdit({ type: "moveNotes", notes: refs, deltaTicks, deltaPitch: deltaRows });
    } else if (effect.resize !== undefined) {
      if (effect.resize !== 0) onEdit({ type: "resizeNotes", notes: refs, deltaTicks: effect.resize });
    } else if (clicked) {
      // A plain click on empty grid adds a note; shift-click leaves things be.
      const pitch = pitchAt(from.row, view.rows);
      if (done.additive || project.trackId === null || pitch === null) return;
      onEdit(newNote(project.trackId, pitch, snapDown(from.tick, grid), grid));
    } else {
      const boxed = notesInBox(project.notes, done.origin, done.current, view).map(refOf);
      const boxedKeys = noteKeys(boxed);
      const kept = done.additive ? selection.filter((s) => !boxedKeys.has(noteKey(s))) : [];
      onSelect([...kept, ...boxed]);
    }
  }

  /** Keep a press for the roll, and the keyboard with it. */
  function takeThePress(event: React.MouseEvent<HTMLCanvasElement>) {
    event.preventDefault();
    // Cancelling the default also stops the press taking focus from a text
    // field (the chat box), which would keep swallowing Delete and Space.
    if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
    // Likewise it would leave text selected elsewhere on the page selected, and ⌘C would go on copying that.
    window.getSelection()?.removeAllRanges();
  }

  function onMouseDown(event: React.MouseEvent<HTMLCanvasElement>) {
    if (event.button !== 0 || !vp) return;
    const point = gridPoint(event);
    if (point.x < 0) {
      // The gutter. On the step grid it holds the pads' names, and a click on one plays it.
      const pitch = pitchAt(pointToCell(point, vp).row, vp.rows);
      const pad = pads?.find((each) => each.pitch === pitch);
      if (pad) {
        takeThePress(event);
        onAudition?.(pad.pitch);
      }
      return;
    }
    takeThePress(event);
    const base = { origin: point, current: point, additive: event.shiftKey };

    const hit = hitTest(project.notes, point, vp);
    if (!hit) {
      startGesture({ ...base, kind: "box", notes: [] });
      return;
    }
    const isSelected = selection.some((s) => sameNote(s, hit.note));
    if (event.shiftKey) {
      // Shift-click toggles a note in or out of the selection.
      onSelect(isSelected ? selection.filter((s) => !sameNote(s, hit.note)) : [...selection, refOf(hit.note)]);
      return;
    }
    const selectedKeys = noteKeys(selection);
    const dragged = isSelected ? project.notes.filter((n) => selectedKeys.has(noteKey(n))) : [hit.note];
    if (!isSelected) onSelect([refOf(hit.note)]);
    startGesture({ ...base, kind: hit.part === "end" ? "resize" : "move", notes: dragged, grabbed: hit.note });
  }

  /** Show what a press would do: resize at a note's end, move on its body, add on empty grid. */
  function onHover(event: React.MouseEvent<HTMLCanvasElement>) {
    if (drag || !vp || !canvasRef.current) return;
    const point = gridPoint(event);
    const hit = point.x < 0 ? null : hitTest(project.notes, point, vp);
    // In the gutter of the step grid a pad's name is pressed to hear it.
    const inGutter = pads ? "pointer" : "default";
    canvasRef.current.style.cursor = point.x < 0 ? inGutter : !hit ? "crosshair" : hit.part === "end" ? "ew-resize" : "grab";
  }

  /**
   * Move the playhead to a clicked tick. From at or past the loop's end
   * playback could only wrap at once, so the engine goes to the loop's start
   * instead (`Sequence::reachable`); ask for that, so the playhead shows it.
   */
  function seekWithinReach(tick: number) {
    const { startTick, endTick } = project.loopRange;
    onSeek(tick < endTick ? tick : startTick);
  }

  /** Set the loop as one edit, unless it is the loop there already is. */
  function setLoop({ startTick, endTick }: TickRange) {
    const now = project.loopRange;
    if (startTick !== now.startTick || endTick !== now.endTick) onEdit({ type: "setLoop", startTick, endTick });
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
          // How many notes of other tracks are drawn behind: a canvas cannot be read, so tests read this.
          data-notes-behind={behind.length}
          onMouseDown={onMouseDown}
          onMouseMove={onHover}
          style={{ position: "absolute", inset: 0, width: "100%", height: "100%" }}
        />
      </div>
    </div>
  );
}
