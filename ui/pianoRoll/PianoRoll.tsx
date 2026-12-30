import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";

import { noteKey, sameNote, type ClipId, type ClipView, type DuplicateClip, type CrossfadeClips, type EditCommand, type FadeClip, type FadesEdit, type LiveNoteView, type LoopClip, type MoveClip, type NoteRef, type NoteView, type PadView, type ProjectView, type ResizeClip, type VelocityNote } from "../bridge";
import type { LaneSetting } from "../automationLane";
import { AudioLane } from "./AudioLane";
import { AutomationLanes } from "./AutomationLanes";
import { ClipStrip } from "./ClipStrip";
import type { TrackChoice } from "./clipToTrack";
import { clipsWhileMoving } from "./clipMove";
import { clipsWhileResizing } from "./clipResize";
import { clipsWhileLooping, loopRoom, repeatNotice, repeatNoticeAt, repeatsOf } from "./clipLoop";
import { cursorAt } from "./cursor";
import { useThemeVersion } from "./useThemeVersion";
import { showsFirstStep } from "./firstStep";
import { FirstStepHint } from "./FirstStepHint";
import { LyricBox, type LyricThen } from "./LyricBox";
import { StressMarks } from "./StressMarks";
import type { MarkReach, StressMark } from "../model/stressMarks";
import { dragEffect, gestureOutcome, isEmptyGridGesture, pressOutcome, selectedNotes, type Drag, type DragEffect, type PressOutcome } from "./editing";
import {
  gridPoint as pointOnGrid,
  hitTest,
  noteRect,
  pitchUnder,
  playRange,
  reachableTick,
  rollRows,
  rowsFor,
  sameTickRange,
  viewportOf,
  xToTick,
  type PitchRange,
  type Point,
  type TickRange,
  type Viewport,
} from "./geometry";
import { paintRoll, rollColours } from "./paintRoll";
import { useSteadyPianoRange } from "./pianoRange";
import { proposalFrame, proposedClipsOf, proposedNotesOf } from "./proposalFrame";
import { rollPicture, velocityAlpha } from "./rollPicture";
import { gridHeightFor, rowsBandOf, rowsOverflow, scrollTopAtTheFoot, scrollTopShowing, wheelGoesTo } from "./rowScroll";
import { Ruler } from "./Ruler";
import { SoundsInUseSwitch } from "./SoundsInUseSwitch";
import { useTimelineFrame, type GridSpot, type ViewRequest } from "./timelineFrame";
import { useClipDrag, type ClipDrag } from "./useClipDrag";
import { useClipDraw } from "./useClipDraw";
import { useClipResize } from "./useClipResize";
import { useClipLoop } from "./useClipLoop";
import { useClipFade } from "./useClipFade";
import { clipsWhileFading } from "./clipFades";
import { useClipCrossfade } from "./useClipCrossfade";
import { clipsWhileCrossfading, crossfadesHiddenAround } from "./clipCrossfades";
import { usePadsShown } from "./usePadsShown";
import { usePeaks, type PeaksOf } from "./usePeaks";
import { VelocityLane, VelocitySwitch } from "./VelocityLane";
import { NO_STROKE, SOLID, withStroke, type Stroke } from "./velocityStrokes";
import type { View, ViewLimits, Wheel } from "./view";
import { NONE_LIVE } from "../useLiveNotes";

const KEY_GUTTER = 44;
export const PAD_GUTTER = 76;
const NONE_BEHIND: readonly NoteView[] = [];
const NONE_MARKED: readonly NoteRef[] = [];
const NO_STRESS_MARKS: readonly StressMark[] = [];
const NO_STRESS_MARKING = () => {};
const NO_CLIPS: readonly ClipView[] = [];
const NO_PEAKS: PeaksOf = async () => null;
const NO_LANES: readonly LaneSetting[] = [];
const LEAVE_LANES = () => {};
const LEAVE_VELOCITIES = () => {};
const LEAVE_VELOCITY_SHOWN = () => {};
const NO_LYRIC_EDITING = () => {};
const LEAVE_THE_ROWS = () => {};
const FILLS_ITS_FRAME = { width: "100%", height: "100%" };
const NO_PITCHES: readonly number[] = [];
const ROWS_TAKE_FOCUS = { tabIndex: 0, role: "group", "aria-label": "Pad rows" };

export { WHEEL_ZOOM_RATE } from "./view";

type ClientPoint = { clientX: number; clientY: number };

type TakenPress = Exclude<PressOutcome, { kind: "ignore" }>;

function blurFocusedField() {
  if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
}

function clearPageSelection() {
  window.getSelection()?.removeAllRanges();
}

export interface ClipGestures {
  onSelectClip(clip: ClipId): void;
  onRenameClip(clip: ClipId, name: string): Promise<boolean>;
  onDropClip(move: MoveClip): void;
  tracksToSendTo: readonly TrackChoice[];
  onMoveClipToTrack(move: MoveClip): void;
  onCopyClipToTrack(copy: DuplicateClip): void;
  onResizeClip(resize: ResizeClip): void;
  onLoopClip(loop: LoopClip, stopped: string | null): void;
  onFadeClip(fade: FadeClip): void;
  onCrossfadeClip(crossfade: CrossfadeClips): void;
  onSetClipFades(edits: FadesEdit[]): void;
  onRepeatsPressed(notice: string): void;
  onDrawClip(drawn: TickRange): void;
}

export interface PianoRollProps {
  project: ProjectView;
  behind?: readonly NoteView[];
  marked?: readonly NoteRef[];
  stressMarks?: readonly StressMark[];
  onStressMark?(mark: StressMark, reach: MarkReach): void;
  live?: readonly LiveNoteView[];
  clips?: readonly ClipView[];
  pads?: readonly PadView[] | null;
  onlySoundsInUse?: boolean;
  onOnlySoundsInUse?(): void;
  home?: PitchRange | null;
  audio?: boolean;
  peaksOf?: PeaksOf;
  playheadTick: number;
  selection: readonly NoteRef[];
  selectedClip: ClipId | null;
  grid: number;
  pencil: boolean;
  onEdit(command: EditCommand): void;
  onAudition?(pitch: number): void;
  onSelect(selection: NoteRef[]): void;
  clipGestures: ClipGestures;
  onSeek(tick: number): void;
  playing: boolean;
  viewRequest: ViewRequest;
  onViewChange?(view: View): void;
  onPreview?(preview: DragEffect | null): void;
  lanesShown?: readonly LaneSetting[];
  onLanesShown?(shown: readonly LaneSetting[]): void;
  velocityShown?: boolean;
  velocityAsYouDrag?: boolean;
  onVelocityShown?(): void;
  onSetVelocities?(notes: VelocityNote[]): void;
  lyricOf?: NoteRef | null;
  onOpenLyric?(note: NoteView): void;
  onLyricDone?(note: NoteView, typed: string | null, then: LyricThen): void;
  sectionLane?(axis: Viewport | null, gutter: number): ReactNode;
}

export { NO_VIEW_REQUEST, type ViewRequest } from "./timelineFrame";

export type { DragEffect };

const clipHeldBy = (gesture: { clipId: ClipId } | null): ClipId | null => gesture?.clipId ?? null;

export function PianoRoll({
  project,
  behind = NONE_BEHIND,
  marked = NONE_MARKED,
  stressMarks = NO_STRESS_MARKS,
  onStressMark = NO_STRESS_MARKING,
  live = NONE_LIVE,
  clips = NO_CLIPS,
  pads: everyPad = null,
  onlySoundsInUse = false,
  onOnlySoundsInUse = LEAVE_THE_ROWS,
  home = null,
  audio = false,
  peaksOf = NO_PEAKS,
  playheadTick,
  selection,
  selectedClip,
  grid,
  pencil,
  onEdit,
  onAudition,
  onSelect,
  clipGestures,
  onSeek,
  playing,
  viewRequest,
  onViewChange,
  onPreview,
  lanesShown = NO_LANES,
  onLanesShown = LEAVE_LANES,
  velocityShown = false,
  velocityAsYouDrag = false,
  onVelocityShown = LEAVE_VELOCITY_SHOWN,
  onSetVelocities = LEAVE_VELOCITIES,
  lyricOf = null,
  onOpenLyric = NO_LYRIC_EDITING,
  onLyricDone = NO_LYRIC_EDITING,
  sectionLane,
}: PianoRollProps) {
  const { onSelectClip, onRenameClip, onDropClip, tracksToSendTo, onMoveClipToTrack, onCopyClipToTrack, onResizeClip, onLoopClip, onFadeClip, onCrossfadeClip, onSetClipFades, onRepeatsPressed, onDrawClip } = clipGestures;
  const containerRef = useRef<HTMLDivElement>(null);
  const rowsScrollerRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [size, setSize] = useState({ width: 0, height: 0 });
  const themeVersion = useThemeVersion();
  const [drag, setDrag] = useState<Drag | null>(null);
  const [cycleDrag, setCycleDrag] = useState<TickRange | null>(null);
  const cycle = cycleDrag ?? project.cycleRange;
  useEffect(() => setCycleDrag(null), [project]);

  const [laneStroke, setLaneStroke] = useState<Stroke>(NO_STROKE);
  const strokeShown = velocityAsYouDrag && velocityShown ? laneStroke : NO_STROKE;
  const projectDrawn = useMemo(() => {
    const notes = withStroke(project.notes, strokeShown);
    return notes === project.notes ? project : { ...project, notes };
  }, [project, strokeShown]);

  const onPads = Boolean(everyPad);
  const notesToShow = useMemo(() => [...project.notes, ...proposedNotesOf(project.proposal)], [project.notes, project.proposal]);
  const pitchesHit = useMemo(() => [...notesToShow, ...live].map((note) => note.pitch), [notesToShow, live]);
  const pads = usePadsShown(everyPad, { on: onlySoundsInUse, trackId: project.trackId, pitchesHit });
  const pianoRange = useSteadyPianoRange(onPads, notesToShow, home);
  const rows = rowsFor(pads, pianoRange, everyPad);
  const [hoveredPitch, setHoveredPitch] = useState<number | null>(null);
  const drawnRows = rollRows(pianoRange, project.key, pads, hoveredPitch);
  const gutter = onPads ? PAD_GUTTER : KEY_GUTTER;

  const limits: ViewLimits = { lengthTicks: project.lengthTicks, minSpanTicks: project.ticksPerBeat };
  const { view, wheelArea, dragUnderway } = useTimelineFrame({ limits, playheadTick, playing, viewRequest, frameOnce: proposalFrame(project.proposal), onViewChange, gridAt, wheelIsForRows });

  const gridHeight = gridHeightFor(rows, size.height);
  const rowsOverflowing = rowsOverflow(rows, size.height);
  const vp = viewportOf(view, rows, { width: size.width, height: gridHeight }, gutter);
  const clipGestureContext = () => ({ axis: vp, ticksPerBar: project.ticksPerBar, lengthTicks: project.lengthTicks });
  const clipDrag = useClipDrag({ dragUnderway, context: clipGestureContext, onDrop: onDropClip });
  const clipResize = useClipResize({ dragUnderway, context: clipGestureContext, onResize: onResizeClip });
  const clipLoop = useClipLoop({
    dragUnderway,
    context: clipGestureContext,
    roomFor: (clip) => loopRoom(clip, clips, project.lengthTicks),
    onLoop: onLoopClip,
  });
  const clipFade = useClipFade({ dragUnderway, context: clipGestureContext, tempoBpm: project.tempoBpm, onFade: onFadeClip });
  const clipCrossfade = useClipCrossfade({ dragUnderway, context: clipGestureContext, tempoBpm: project.tempoBpm, onCrossfade: onCrossfadeClip });
  const clipDraw = useClipDraw({
    dragUnderway,
    context: () => ({ ticksPerBar: project.ticksPerBar, lengthTicks: project.lengthTicks }),
    onDraw: onDrawClip,
  });

  const peaks = usePeaks(clips, peaksOf);
  const arranging = clipDrag.moving?.clipId ?? clipResize.resizing?.clipId ?? clipLoop.looping?.clipId ?? null;
  const clipsArranged = clipsWhileLooping(clipsWhileResizing(clipsWhileMoving(crossfadesHiddenAround(clips, arranging), clipDrag.moving), clipResize.resizing), clipLoop.looping);
  const clipsShown = clipsWhileCrossfading(clipsWhileFading(clipsArranged, clipFade.fading), clipCrossfade.crossfading);

  const latest = useRef({ vp, project, selection, grid, onEdit, onSelect, rowsOverflowing });
  latest.current = { vp, project, selection, grid, onEdit, onSelect, rowsOverflowing };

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
    const canvas = canvasRef.current;
    const ctx = canvas?.getContext("2d");
    if (!canvas || !ctx || !vp) return;

    const dpr = window.devicePixelRatio || 1;
    canvas.width = size.width * dpr;
    canvas.height = gridHeight * dpr;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const picture = rollPicture({ project: projectDrawn, behind, marked, live, vp, playheadTick, selection, drag, grid, cycle, rows: drawnRows, gutter });
    paintRoll(ctx, rollColours(), picture);
  }, [projectDrawn, behind, marked, live, pads, playheadTick, size, gridHeight, pianoRange.lowPitch, pianoRange.highPitch, view, themeVersion, selection, drag, grid, cycle.startTick, cycle.endTick, hoveredPitch]);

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
    const { vp, project, grid } = latest.current;
    reportPreview(dragEffect(drag, project, vp, grid));
  }, [drag]);
  useEffect(() => () => reportPreview(null), []);

  function gridPoint(event: ClientPoint): Point {
    return pointOnGrid(event, canvasRef.current, gutter);
  }

  function gridAt(event: ClientPoint): GridSpot | null {
    const { vp } = latest.current;
    return vp && { x: gridPoint(event).x, width: vp.width };
  }

  function wheelIsForRows(wheel: Wheel, over: EventTarget | null): boolean {
    const overRows = over instanceof Node && Boolean(rowsScrollerRef.current?.contains(over));
    return wheelGoesTo(wheel, { overRows, overflowing: latest.current.rowsOverflowing }) === "rows";
  }

  useEffect(() => {
    if (rowsScrollerRef.current) rowsScrollerRef.current.scrollTop = scrollTopAtTheFoot(rows, size.height);
  }, [project.trackId, onPads, onlySoundsInUse, rowsOverflowing]);

  const chosenPitches = useMemo(() => (onPads ? selectedNotes(project.notes, selection).map((note) => note.pitch) : NO_PITCHES), [onPads, project.notes, selection]);
  useEffect(() => {
    const scroller = rowsScrollerRef.current;
    const chosenRows = vp && rowsBandOf(chosenPitches, vp);
    if (scroller && chosenRows) scroller.scrollTop = scrollTopShowing(chosenRows, { scrollTop: scroller.scrollTop, height: size.height });
  }, [chosenPitches.join()]);

  const pointer = useRef<ClientPoint | null>(null);
  function rememberPointer({ clientX, clientY }: ClientPoint) {
    pointer.current = { clientX, clientY };
  }
  const pointerIsOverRoll = () => pointer.current !== null;

  const dragRef = useRef<Drag | null>(null);
  const stopGesture = useRef<() => void>(() => {});
  useEffect(() => () => stopGesture.current(), []);

  function startGesture(start: Drag) {
    dragRef.current = start;
    dragUnderway.current = true;
    setDrag(start);
    function onMove(event: MouseEvent) {
      if (!dragRef.current) return;
      dragRef.current = { ...dragRef.current, current: gridPoint(event) };
      setDrag(dragRef.current);
    }
    function onUp(event: MouseEvent) {
      stopGesture.current();
      if (pointerIsOverRoll()) rememberPointer(event);
      const done = dragRef.current && { ...dragRef.current, current: gridPoint(event) };
      dragRef.current = null;
      dragUnderway.current = false;
      setDrag(null);
      const { vp } = latest.current;
      if (done && vp) finish(done, vp);
    }
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    stopGesture.current = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
  }

  function finish(done: Drag, vp: Viewport) {
    const { project, selection, grid, onEdit, onSelect } = latest.current;
    const outcome = gestureOutcome(done, project, selection, vp, grid);
    if (!outcome) return;
    if ("select" in outcome) onSelect(outcome.select);
    else onEdit(outcome.edit);
  }

  function takeThePress(event: React.MouseEvent<HTMLElement>) {
    event.preventDefault();
    blurFocusedField();
    clearPageSelection();
  }

  function pressClipWith(gesture: Pick<ClipDrag, "start">) {
    return (clipId: ClipId, event: React.MouseEvent<HTMLElement>) => {
      if (event.button !== 0) return;
      takeThePress(event);
      onSelectClip(clipId);
      const clip = clips.find((each) => each.id === clipId);
      if (clip) gesture.start(clip, event);
    };
  }

  function pressRepeats(clipId: ClipId) {
    const clip = clips.find((each) => each.id === clipId);
    const repeats = clip && repeatsOf(clip);
    if (clip && repeats) onRepeatsPressed(repeatNotice({ clip, repeats }, project.ticksPerBar));
  }

  function pressEmptyStrip(event: React.MouseEvent<HTMLElement>) {
    const strip = event.currentTarget;
    const stripX = (clientX: number) => pointOnGrid({ clientX, clientY: 0 }, strip, gutter).x;
    if (audio || event.button !== 0 || !vp || stripX(event.clientX) < 0) return;
    takeThePress(event);
    clipDraw.start({ originX: event.clientX, tickAt: (clientX) => latest.current.vp && xToTick(stripX(clientX), latest.current.vp) });
  }

  function onMouseDown(event: React.MouseEvent<HTMLCanvasElement>) {
    if (event.button !== 0 || !vp) return;
    rememberPointer(event);
    const point = gridPoint(event);
    const press = pressOutcome(point, { shift: event.shiftKey, pencil }, project, selection, vp, pads);
    if (press.kind === "ignore") return;
    takeThePress(event);
    const onARepeat = isEmptyGridGesture(press) ? repeatNoticeAt(point, project, clips, vp) : null;
    if (onARepeat) return onRepeatsPressed(onARepeat);
    runPress(press, { origin: point, current: point, additive: event.shiftKey, clicks: event.detail });
  }

  function runPress(press: TakenPress, base: Pick<Drag, "origin" | "current" | "additive" | "clicks">) {
    if (press.kind === "audition") return onAudition?.(press.pitch);
    if (isEmptyGridGesture(press)) return startGesture({ ...base, kind: press.kind, notes: [] });
    if (press.kind === "toggle") return onSelect(press.selection);
    if (press.select) onSelect(press.select);
    startGesture({ ...base, kind: press.kind, notes: press.notes, grabbed: press.grabbed });
  }

  function openLyricUnder(event: React.MouseEvent<HTMLCanvasElement>) {
    const hit = !pads && vp ? hitTest(project.notes, gridPoint(event), vp) : null;
    if (hit) onOpenLyric(hit.note);
  }

  const lyricNote = lyricOf && !pads ? (project.notes.find((note) => sameNote(note, lyricOf)) ?? null) : null;

  function lyricBox() {
    if (!lyricNote || !vp) return null;
    const { x, y, width, height } = noteRect(lyricNote, vp);
    const done = (typed: string | null, then: LyricThen) => onLyricDone(lyricNote, typed, then);
    return <LyricBox key={noteKey(lyricNote)} note={lyricNote} at={{ x: gutter + x, y, width, height }} onDone={done} />;
  }

  function onHover(event: React.MouseEvent<HTMLCanvasElement>) {
    if (vp) setHoveredPitch(pitchUnder(gridPoint(event), vp));
    rememberPointer(event);
    showCursorAt(event);
  }

  function onLeave() {
    setHoveredPitch(null);
    pointer.current = null;
  }

  function showCursorAt(at: ClientPoint) {
    if (drag || !vp || !canvasRef.current) return;
    canvasRef.current.style.cursor = cursorAt(gridPoint(at), project.notes, vp, pads, pencil);
  }

  useEffect(() => {
    if (pointer.current) showCursorAt(pointer.current);
  }, [pencil, project.notes, pads, drag, view, size, gutter, pianoRange.lowPitch, pianoRange.highPitch]);

  function seekWithinReach(tick: number) {
    onSeek(reachableTick(tick, playRange(project)));
  }

  function setCycle({ startTick, endTick }: TickRange) {
    if (!project.cycleOn || !sameTickRange({ startTick, endTick }, project.cycleRange)) onEdit({ type: "setCycle", startTick, endTick });
    else setCycleDrag(null);
  }

  return (
    <div ref={wheelArea} style={{ flex: 1, minWidth: 0, minHeight: "var(--editor-least, 0)", display: "flex", flexDirection: "column" }}>
      <div className="roll-head">
        {onPads && <SoundsInUseSwitch on={onlySoundsInUse} onFlip={onOnlySoundsInUse} />}
        {sectionLane?.(vp, gutter)}
        <Ruler
          viewport={vp}
          gutter={gutter}
          meter={project}
          playheadTick={playheadTick}
          cycle={cycle}
          cycleOn={project.cycleOn}
          lengthTicks={project.lengthTicks}
          grid={grid}
          themeVersion={themeVersion}
          onSeek={seekWithinReach}
          onCycleDrag={setCycleDrag}
          onCycle={setCycle}
        />
        <ClipStrip
          clips={clipsShown}
          peaks={peaks}
          moving={clipHeldBy(clipDrag.moving)}
          resizing={clipHeldBy(clipResize.resizing)}
          looping={clipHeldBy(clipLoop.looping)}
          drawing={clipDraw.drawing}
          proposed={proposedClipsOf(project.proposal)}
          viewport={vp}
          gutter={gutter}
          ticksPerBar={project.ticksPerBar}
          selected={selectedClip}
          onPress={pressClipWith(clipDrag)}
          onPressStart={pressClipWith(clipResize.byTheStart)}
          onPressEnd={pressClipWith(clipResize.byTheEnd)}
          onPressLoop={pressClipWith(clipLoop)}
          onPressRepeats={pressRepeats}
          onPressEmpty={pressEmptyStrip}
          onRename={onRenameClip}
          tracksToSendTo={tracksToSendTo}
          onMoveToTrack={onMoveClipToTrack}
          onCopyToTrack={onCopyClipToTrack}
          onSetFades={onSetClipFades}
        />
      </div>
      <div ref={containerRef} style={{ flex: 1, minHeight: 0, position: "relative" }}>
        {audio ? (
          <AudioLane
            clips={clipsShown}
            peaks={peaks}
            viewport={vp}
            gutter={gutter}
            tempoBpm={project.tempoBpm}
            onPressFade={(clip, end, event) => {
              blurFocusedField();
              clearPageSelection();
              onSelectClip(clip.id);
              clipFade.start(clip, end, event);
            }}
            onPressCrossfade={(clip, event) => {
              blurFocusedField();
              clearPageSelection();
              onSelectClip(clip.id);
              clipCrossfade.start(clip, event);
            }}
          />
        ) : (
          <div ref={rowsScrollerRef} className="roll-rows" style={{ overflowY: rowsOverflowing ? "auto" : "hidden" }} {...(rowsOverflowing ? ROWS_TAKE_FOCUS : null)}>
            <canvas
              ref={canvasRef}
              aria-label={pads ? "Step grid" : "Piano roll"}
              data-notes-behind={behind.length}
              data-marked-notes={marked.length}
              data-live-notes={live.length}
              onMouseDown={onMouseDown}
              onDoubleClick={openLyricUnder}
              onMouseMove={onHover}
              onMouseLeave={onLeave}
              style={{ position: "absolute", left: 0, top: 0, ...(rowsOverflowing ? { width: size.width, height: gridHeight } : FILLS_ITS_FRAME) }}
            />
          </div>
        )}
        {!audio && !pads && vp && <StressMarks marks={stressMarks} viewport={vp} gutter={gutter} onMark={onStressMark} />}
        {!audio && lyricBox()}
        {showsFirstStep({ project, onPads, audio, gestureUnderWay: drag !== null }) && <FirstStepHint left={gutter} />}
      </div>
      <AutomationLanes
        project={project}
        trackId={project.trackId}
        shown={lanesShown}
        onShown={onLanesShown}
        viewport={vp}
        gutter={gutter}
        grid={grid}
        playheadTick={playheadTick}
        onEdit={onEdit}
        noteLane={
          audio
            ? undefined
            : {
                switch: <VelocitySwitch on={velocityShown} onFlip={onVelocityShown} />,
                lane: velocityShown && (
                  <VelocityLane
                    notes={project.notes}
                    selection={selection}
                    viewport={vp}
                    gutter={gutter}
                    strength={velocityAsYouDrag ? velocityAlpha : SOLID}
                    onSet={onSetVelocities}
                    onStroke={velocityAsYouDrag ? setLaneStroke : undefined}
                  />
                ),
              }
        }
      />
    </div>
  );
}
