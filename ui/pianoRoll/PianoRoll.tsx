// Canvas piano roll. Drawing is checked by eye; the maths lives in geometry.ts
// and editing.ts. Edits never touch the project here: each gesture becomes one
// command for the Rust core, and the roll redraws from the project it returns.

import { useEffect, useRef, useState } from "react";

import { sameNote, type EditCommand, type NoteRef, type NoteView, type PadView, type ProjectView } from "../bridge";
import { moveDelta, resizeDelta, snapDown, type MoveDelta } from "./editing";
import { Ruler } from "./Ruler";
import { asStep, hitsToClear, stepsBetween, stepsToFill } from "./steps";
import { fitted, follow, isFitted, keepInside, scrollBy, zoomAt, type View, type ViewLimits } from "./view";
import {
  gridPoint as pointOnGrid,
  hitTest,
  notesInBox,
  noteRect,
  pitchToY,
  pointToCell,
  rowHeight,
  padRange,
  rollRows,
  stablePitchRange,
  tickToX,
  type NoteLike,
  type PitchRange,
  type Point,
  type Rect,
  type TickRange,
  type Viewport,
} from "./geometry";

const KEY_GUTTER = 44;
/** Width (px) of the gutter on a drum track, where it holds the pads' names. */
export const PAD_GUTTER = 76;
/** No other track's notes to draw. */
const NONE_BEHIND: readonly NoteView[] = [];
/** Width (px) of the marker, at the gutter's inner edge, beside each piano key that is in the project's scale; wider for its root. */
const SCALE_MARKER_WIDTH = 4;
const ROOT_MARKER_WIDTH = 10;
/** Thickness (px) of the line drawn along the foot of the root's rows, across the grid. */
const ROOT_LINE = 2;
/** Pointer travel (px) below which a press-and-release counts as a click. */
const CLICK_SLOP = 3;
const NEW_NOTE_VELOCITY = 100;
/** Grid-step lines closer together than this (px) are left out. */
const MIN_GRID_LINE_GAP = 6;
/** The step grid's cells are drawn while a step is at least this wide (px); narrower, there is nothing to see of one. */
const MIN_CELL_WIDTH = 5;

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

/**
 * A gesture in progress, in grid pixels. On the step grid a press that is
 * not a selecting one is "paint" (it began on an empty cell, and puts hits)
 * or "clear" (it began on a hit, and takes hits away).
 */
interface Drag {
  kind: "move" | "resize" | "box" | "paint" | "clear";
  origin: Point;
  current: Point;
  /** The notes a move or resize applies to. */
  notes: NoteView[];
  /** The note under the press, for a move or resize. */
  grabbed?: NoteView;
  additive: boolean;
}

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
    noteSelected: token("--note-selected"),
    noteGhost: token("--note-ghost"),
    noteBehind: token("--note-behind"),
    noteProposed: token("--note-proposed"),
    playhead: token("--playhead"),
    loopRegion: token("--loop-region"),
    scaleMarker: token("--scale-marker"),
    scaleRootLine: token("--scale-root-line"),
  };
}

/** How far notes may be moved: anywhere in the project, within the pitch rows shown. */
function moveBounds(project: ProjectView, vp: Viewport) {
  return { startTick: 0, endTick: project.lengthTicks, lowPitch: vp.lowPitch, highPitch: vp.highPitch };
}

/** What a paint or a clear on the step grid comes to: hits to put at these steps of this pad, or these hits to take away. */
type StepEffect = { kind: "fill"; pitch: number; steps: number[] } | { kind: "clear"; hits: NoteView[] };

/**
 * What the step grid's drag does, so far or in the end. It keeps to the pad
 * it began on. A press that goes nowhere on a hit takes away that hit alone;
 * a drag takes away every hit in the steps it passes over, and the one it
 * began on wherever that one starts.
 */
function stepEffect(drag: Drag, project: ProjectView, vp: Viewport, grid: number): StepEffect | null {
  if (drag.kind !== "paint" && drag.kind !== "clear") return null;
  const from = pointToCell(drag.origin, vp);
  const steps = stepsBetween(from.tick, pointToCell(drag.current, vp).tick, grid, project.lengthTicks);
  if (drag.kind === "paint") return { kind: "fill", pitch: from.pitch, steps: stepsToFill(project.notes, from.pitch, steps, grid) };
  const travel = Math.hypot(drag.current.x - drag.origin.x, drag.current.y - drag.origin.y);
  const passedOver = travel < CLICK_SLOP ? [] : hitsToClear(project.notes, from.pitch, steps, grid);
  const pressed = drag.grabbed;
  const going = (note: NoteView) => (pressed !== undefined && sameNote(note, pressed)) || passedOver.includes(note);
  return { kind: "clear", hits: project.notes.filter(going) };
}

/** The drag's effect so far, for drawing a preview. */
function dragPreview(drag: Drag, project: ProjectView, vp: Viewport, grid: number): { move?: MoveDelta; resize?: number } {
  const from = pointToCell(drag.origin, vp);
  const to = pointToCell(drag.current, vp);
  if (drag.kind === "move") return { move: moveDelta(drag.notes, from, to, grid, moveBounds(project, vp)) };
  if (drag.kind === "resize" && drag.grabbed) {
    return { resize: resizeDelta(drag.notes, drag.grabbed, from.tick, to.tick, grid) };
  }
  return {};
}

/** The command for a new note, or a new hit: one grid step long, at the velocity every new one has. */
function newNote(trackId: number, pitch: number, startTick: number, grid: number): EditCommand {
  return { type: "addNote", trackId, pitch, startTick, durationTicks: grid, velocity: NEW_NOTE_VELOCITY };
}

/** Fill a note's place on the grid: just inside its row and its start, and never thinner than a pixel. */
function fillNote(ctx: CanvasRenderingContext2D, r: Rect) {
  ctx.fillRect(r.x + 0.5, r.y + 1, Math.max(r.width - 1, 1), r.height - 2);
}

function draw(
  ctx: CanvasRenderingContext2D,
  project: ProjectView,
  behind: readonly NoteView[],
  vp: Viewport,
  playheadTick: number,
  selection: readonly NoteRef[],
  drag: Drag | null,
  grid: number,
  loop: TickRange,
  pads: readonly PadView[] | null,
  gutter: number,
) {
  const c = themeColours();
  const row = rowHeight(vp);

  ctx.clearRect(0, 0, vp.width + gutter, vp.height);

  // The rows and the gutter: piano keys, or on a drum track the kit's pads.
  for (const { pitch, label, band, mark } of rollRows(vp, project.key, pads)) {
    const y = pitchToY(pitch, vp);
    // The bands always mean the piano's white and black keys; a pad's row is plain.
    ctx.fillStyle = band === "black" ? c.keyBlack : c.keyWhite;
    ctx.fillRect(gutter, y, vp.width, row);
    ctx.fillStyle = band === "black" ? c.keyBlack : c.surface;
    ctx.fillRect(0, y, gutter, row);
    if (band === "pad") {
      // A line under each pad's row, gutter and all: there are no bands to tell the rows apart by.
      ctx.fillStyle = c.gridBarLine;
      ctx.fillRect(0, y + row - 1, gutter + vp.width, 1);
    }
    // The project's key is marked beside the piano keys: a marker for each of its notes,
    // a wider one for its root, and a line along the foot of the root's row to find it by
    // far from the gutter. Nothing fills a row, so its band still says white key or black.
    if (mark !== "none") {
      const width = mark === "root" ? ROOT_MARKER_WIDTH : SCALE_MARKER_WIDTH;
      ctx.fillStyle = c.scaleMarker;
      // Inset from the rows either side, but never to nothing on a very short row.
      ctx.fillRect(gutter - width, y + 1, width, Math.max(row - 2, 1));
    }
    if (mark === "root") {
      ctx.fillStyle = c.scaleRootLine;
      ctx.fillRect(gutter, y + row - ROOT_LINE, vp.width, ROOT_LINE);
    }
    if (label !== null) {
      ctx.fillStyle = c.textMuted;
      ctx.font = band === "pad" ? "11px system-ui" : "10px system-ui";
      ctx.textBaseline = "middle";
      ctx.fillText(label, 6, y + row / 2);
    }
  }

  ctx.save();
  ctx.translate(gutter, 0);
  // A scrolled view has things to the left of the grid: keep them off the key gutter.
  ctx.beginPath();
  ctx.rect(0, 0, vp.width, vp.height);
  ctx.clip();

  // Loop region.
  const loopX = tickToX(loop.startTick, vp);
  ctx.fillStyle = c.loopRegion;
  ctx.fillRect(loopX, 0, tickToX(loop.endTick, vp) - loopX, vp.height);

  // Bar, beat and grid-step lines, each fainter than the last. Steps between
  // beats are left out when they would crowd together.
  const stepGap = tickToX(vp.startTick + grid, vp);
  // The step grid: a cell for every step of every pad, so that an empty step is seen as a place
  // for a hit. Shaded beat by beat, the first beat of each pair the stronger, to count along by.
  const cells = pads !== null && stepGap >= MIN_CELL_WIDTH;
  if (cells) {
    ctx.fillStyle = c.keyBlack;
    const end = Math.min(vp.endTick, project.lengthTicks);
    for (let step = snapDown(vp.startTick, grid); step < end; step += grid) {
      const x = tickToX(step, vp);
      ctx.globalAlpha = Math.floor(step / project.ticksPerBeat) % 2 === 0 ? 1 : 0.55;
      for (const pad of pads) {
        ctx.fillRect(x + 1.5, pitchToY(pad.pitch, vp) + 2, stepGap - 3, row - 5);
      }
    }
    ctx.globalAlpha = 1;
  }
  // On the step grid the lines are the columns: every step, however the steps fall against the beats.
  const lineStep = cells || (grid < project.ticksPerBeat && stepGap >= MIN_GRID_LINE_GAP) ? grid : project.ticksPerBeat;
  const firstLine = Math.ceil(vp.startTick / lineStep) * lineStep;
  for (let tick = firstLine; tick <= vp.endTick; tick += lineStep) {
    const x = Math.round(tickToX(tick, vp)) + 0.5;
    const onBar = tick % project.ticksPerBar === 0;
    const onBeat = tick % project.ticksPerBeat === 0;
    ctx.strokeStyle = onBeat ? c.gridBarLine : c.gridLine;
    ctx.globalAlpha = onBar || !onBeat ? 1 : 0.6;
    ctx.beginPath();
    ctx.moveTo(x, 0);
    ctx.lineTo(x, vp.height);
    ctx.stroke();
  }
  ctx.globalAlpha = 1;

  // On the step grid a hit is drawn a step wide from where it starts, whatever its note's length.
  const placeOf = (note: NoteLike) => noteRect(pads ? asStep(note, grid) : note, vp);
  const stepping = drag ? stepEffect(drag, project, vp, grid) : null;

  // Notes; a note being dragged shows where it will land, its original as a ghost.
  const preview = drag ? dragPreview(drag, project, vp, grid) : {};
  const dragged = (n: NoteView) => drag?.notes.some((d) => sameNote(d, n)) ?? false;
  // The other tracks' notes first, so the track being edited is drawn over them. Outlines, not
  // fills: a filled faint note on a white-key row is the shade of a black-key band.
  ctx.globalAlpha = 1;
  ctx.strokeStyle = c.noteBehind;
  ctx.lineWidth = 1;
  for (const note of behind) {
    const r = placeOf(note);
    ctx.strokeRect(r.x + 1, r.y + 1.5, Math.max(r.width - 2, 1), Math.max(r.height - 3, 1));
  }

  // With a proposal open, the side being heard is drawn solid and the other
  // side faintly, so the roll shows what is playing: notes the proposal would
  // remove fade while it plays, and are ringed while the original does.
  const proposal = project.proposal;
  const hearingProposal = proposal?.hearing === "proposal";
  for (const note of project.notes) {
    // While the proposal plays, a note it would remove is a ghost of itself; so is a hit a drag is taking away.
    const beingCleared = stepping?.kind === "clear" && stepping.hits.some((cleared) => sameNote(cleared, note));
    if (beingCleared || (hearingProposal && proposal?.removed.some((r) => sameNote(r, note)))) {
      const r = placeOf(note);
      ctx.globalAlpha = 1;
      ctx.fillStyle = c.noteGhost;
      fillNote(ctx, r);
      continue;
    }
    const selected = selection.some((s) => sameNote(s, note));
    let shown = note;
    if (dragged(note) && (preview.move || preview.resize)) {
      const r = placeOf(note);
      ctx.globalAlpha = 1;
      ctx.fillStyle = c.noteGhost;
      fillNote(ctx, r);
      shown = {
        ...note,
        startTick: note.startTick + (preview.move?.deltaTicks ?? 0),
        pitch: note.pitch + (preview.move?.deltaPitch ?? 0),
        durationTicks: note.durationTicks + (preview.resize ?? 0),
      };
    }
    const r = placeOf(shown);
    ctx.fillStyle = selected ? c.noteSelected : c.note;
    ctx.globalAlpha = 0.55 + 0.45 * (note.velocity / 127);
    fillNote(ctx, r);
    if (proposal?.removed.some((removed) => sameNote(removed, note))) {
      // Playing now, but the proposal would take it away.
      ctx.globalAlpha = 1;
      ctx.strokeStyle = c.noteProposed;
      ctx.lineWidth = 1;
      ctx.setLineDash([3, 2]);
      ctx.strokeRect(r.x + 1, r.y + 1.5, Math.max(r.width - 2, 1), r.height - 3);
      ctx.setLineDash([]);
    }
  }
  ctx.globalAlpha = 1;

  // The notes the open proposal would add, in their own colour: filled while
  // the proposal plays, an outline only while the original does.
  for (const note of proposal?.added ?? []) {
    const r = placeOf(note);
    const width = Math.max(r.width - 1, 1);
    if (hearingProposal) {
      ctx.fillStyle = c.noteProposed;
      ctx.globalAlpha = 0.45 + 0.35 * (note.velocity / 127);
      fillNote(ctx, r);
    }
    ctx.globalAlpha = hearingProposal ? 1 : 0.7;
    ctx.strokeStyle = c.noteProposed;
    ctx.lineWidth = 1;
    ctx.strokeRect(r.x + 1, r.y + 1.5, Math.max(width - 1, 1), r.height - 3);
  }
  ctx.globalAlpha = 1;

  // The hits a drag across the step grid is putting down.
  if (stepping?.kind === "fill") {
    ctx.fillStyle = c.note;
    ctx.globalAlpha = 0.6;
    for (const step of stepping.steps) {
      fillNote(ctx, noteRect({ pitch: stepping.pitch, startTick: step, durationTicks: grid }, vp));
    }
    ctx.globalAlpha = 1;
  }

  // Box selection.
  if (drag?.kind === "box") {
    const x = Math.min(drag.origin.x, drag.current.x);
    const y = Math.min(drag.origin.y, drag.current.y);
    const w = Math.abs(drag.current.x - drag.origin.x);
    const h = Math.abs(drag.current.y - drag.origin.y);
    ctx.fillStyle = c.noteGhost;
    ctx.fillRect(x, y, w, h);
    ctx.strokeStyle = c.noteSelected;
    ctx.lineWidth = 1;
    ctx.strokeRect(x + 0.5, y + 0.5, w, h);
  }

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
  playheadTick: number;
  selection: readonly NoteRef[];
  /** Grid step in ticks: where clicks land and how far drags move. */
  grid: number;
  onEdit(command: EditCommand): void;
  /**
   * What a click or a drag on the step grid asks for: these commands as one
   * edit, one undo step. The hits it puts down are not to be left selected.
   */
  onSteps(commands: EditCommand[]): void;
  /** Play the pad whose hits are written as this pitch: its name was clicked. */
  onAudition?(pitch: number): void;
  onSelect(selection: NoteRef[]): void;
  /** Move the playhead to a tick (a click on the ruler). */
  onSeek(tick: number): void;
  /** Whether the transport is playing: the view follows the playhead only then. */
  playing: boolean;
  /** Bump this to show the whole project again (the Fit command). */
  fitRequest: number;
  /** What a drag in progress would do to which notes, or null when none is. */
  onPreview?(preview: DragEffect | null): void;
}

/** The effect so far of a move or resize being dragged. */
export interface DragEffect {
  notes: NoteRef[];
  move?: MoveDelta;
  resize?: number;
}

export function PianoRoll({
  project,
  behind = NONE_BEHIND,
  pads = null,
  playheadTick,
  selection,
  grid,
  onEdit,
  onSteps,
  onAudition,
  onSelect,
  onSeek,
  playing,
  fitRequest,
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
  const [pianoRange, setPianoRange] = useState<PitchRange>(() => stablePitchRange(null, pads ? [] : project.notes));
  const nextRange = pads ? pianoRange : stablePitchRange(pianoRange, project.notes);
  if (nextRange.lowPitch !== pianoRange.lowPitch || nextRange.highPitch !== pianoRange.highPitch) {
    setPianoRange(nextRange);
  }
  // A drum track's rows are its pads, whatever notes it holds; its gutter is wide enough for their names.
  const pitchRange = pads ? padRange(pads) : pianoRange;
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
          ...pitchRange,
          width: size.width - gutter,
          height: size.height,
        }
      : null;

  // Window listeners outlive a render, so they read the latest values from here.
  const latest = useRef({ vp, project, selection, grid, limits, playheadTick, pads, onEdit, onSteps, onSelect });
  latest.current = { vp, project, selection, grid, limits, playheadTick, pads, onEdit, onSteps, onSelect };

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
    draw(ctx, project, behind, vp, playheadTick, selection, drag, grid, loop, pads, gutter);
    // vp is derived from size, the gutter, the pitch range and the view.
  }, [project, behind, pads, playheadTick, size, pitchRange.lowPitch, pitchRange.highPitch, view, themeVersion, selection, drag, grid, loop.startTick, loop.endTick]);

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

  // The Fit command: show the whole project again.
  useEffect(() => {
    if (fitRequest === 0) return;
    leftFitted.current = true;
    setView(fitted(latest.current.limits));
  }, [fitRequest]);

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
    if (!drag || (drag.kind !== "move" && drag.kind !== "resize") || !view) reportPreview(null);
    else reportPreview({ notes: drag.notes.map(refOf), ...dragPreview(drag, latest.current.project, view, latest.current.grid) });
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
    const { project, selection, grid, pads, onEdit, onSteps, onSelect } = latest.current;
    const stepped = stepEffect(done, project, view, grid);
    if (stepped?.kind === "clear") {
      if (stepped.hits.length > 0) onSteps([{ type: "deleteNotes", notes: stepped.hits.map(refOf) }]);
      return;
    }
    if (stepped?.kind === "fill") {
      const trackId = project.trackId;
      if (trackId === null || stepped.steps.length === 0) return;
      onSteps(stepped.steps.map((startTick) => newNote(trackId, stepped.pitch, startTick, grid)));
      return;
    }
    const travel = Math.hypot(done.current.x - done.origin.x, done.current.y - done.origin.y);
    const from = pointToCell(done.origin, view);
    const to = pointToCell(done.current, view);
    const refs = done.notes.map(refOf);
    const clicked = travel < CLICK_SLOP;

    if (clicked && done.grabbed && done.additive) {
      // A Shift-click on a hit of the step grid puts it in the selection, or takes it out.
      const hit = done.grabbed;
      const isSelected = selection.some((s) => sameNote(s, hit));
      onSelect(isSelected ? selection.filter((s) => !sameNote(s, hit)) : [...selection, refOf(hit)]);
    } else if (clicked && done.grabbed) {
      // A plain click on a note picks it alone, even out of a larger selection.
      onSelect([refOf(done.grabbed)]);
    } else if (done.kind === "move") {
      const { deltaTicks, deltaPitch } = moveDelta(done.notes, from, to, grid, moveBounds(project, view));
      if (deltaTicks !== 0 || deltaPitch !== 0) onEdit({ type: "moveNotes", notes: refs, deltaTicks, deltaPitch });
    } else if (done.kind === "resize" && done.grabbed) {
      const deltaTicks = resizeDelta(done.notes, done.grabbed, from.tick, to.tick, grid);
      if (deltaTicks !== 0) onEdit({ type: "resizeNotes", notes: refs, deltaTicks });
    } else if (clicked) {
      // A plain click on empty grid adds a note; shift-click leaves things be.
      if (done.additive || project.trackId === null) return;
      onEdit(newNote(project.trackId, from.pitch, snapDown(from.tick, grid), grid));
    } else {
      // On the step grid the box takes the hits as they are drawn: a step wide.
      const drawn = pads ? project.notes.map((note) => asStep(note, grid)) : project.notes;
      const boxed = notesInBox(drawn, done.origin, done.current, view).map(refOf);
      const kept = done.additive ? selection.filter((s) => !boxed.some((b) => sameNote(b, s))) : [];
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
      const pad = pads?.find((each) => each.pitch === pointToCell(point, vp).pitch);
      if (pad) {
        takeThePress(event);
        onAudition?.(pad.pitch);
      }
      return;
    }
    takeThePress(event);
    const base = { origin: point, current: point, additive: event.shiftKey };

    // On the step grid a hit is where it is drawn: a step wide. The hit pressed is the note itself, not that drawing of it.
    const pressed = hitTest(pads ? project.notes.map((note) => asStep(note, grid)) : project.notes, point, vp);
    const hit = pressed && { ...pressed, note: project.notes.find((note) => sameNote(note, pressed.note)) ?? pressed.note };
    if (pads && !event.shiftKey) {
      // A plain press on the step grid puts hits down from an empty cell, or takes them away from a hit.
      startGesture({ ...base, kind: hit ? "clear" : "paint", notes: [], grabbed: hit?.note });
      return;
    }
    if (pads) {
      // With Shift, the step grid selects: a click on a hit, or a box from anywhere, a hit included.
      startGesture({ ...base, kind: "box", notes: [], grabbed: hit?.note });
      return;
    }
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
    const dragged = isSelected ? project.notes.filter((n) => selection.some((s) => sameNote(s, n))) : [hit.note];
    if (!isSelected) onSelect([refOf(hit.note)]);
    startGesture({ ...base, kind: hit.part === "end" ? "resize" : "move", notes: dragged, grabbed: hit.note });
  }

  /** Show what a press would do: resize at a note's end, move on its body, add on empty grid. */
  function onHover(event: React.MouseEvent<HTMLCanvasElement>) {
    if (drag || !vp || !canvasRef.current) return;
    const point = gridPoint(event);
    if (pads) {
      // The step grid: a pad's name is pressed to hear it, a cell to fill or empty it.
      canvasRef.current.style.cursor = point.x < 0 ? "pointer" : "cell";
      return;
    }
    const hit = point.x < 0 ? null : hitTest(project.notes, point, vp);
    canvasRef.current.style.cursor = point.x < 0 ? "default" : !hit ? "crosshair" : hit.part === "end" ? "ew-resize" : "grab";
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
