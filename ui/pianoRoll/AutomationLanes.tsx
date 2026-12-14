import { useEffect, useRef, useState } from "react";

import type { Curve } from "../automation";
import {
  LANES,
  addedAs,
  automatedOf,
  bendDragged,
  bentPreview,
  curveLine,
  dotAt,
  dragDropped,
  dragPreview,
  laneOf,
  laneTick,
  lanesFor,
  lanesToggled,
  lanePoints,
  movedAs,
  pointAtPlayhead,
  pointAdded,
  pointDeleted,
  pointDragged,
  pointNamed,
  pointNudged,
  pointSet,
  playheadPointTick,
  pointWords,
  rampAt,
  rampBend,
  rampBent,
  rampStraightened,
  rampWords,
  settingPointWords,
  typedPointOf,
  valueAtY,
  type DragPreview,
  type Dragging,
  type LaneEdit,
  type LaneKind,
  type LanePoint,
  type LaneProject,
  type LaneSetting,
  type LinePoint,
  type PointId,
  type TypedPoint,
} from "../automationLane";
import type { CurveEdit, CurvePoint, EditCommand, ProjectView, Tick, TrackId } from "../bridge";
import {
  NOTHING_CHOSEN,
  boxAround,
  copiedFrom,
  groupDeleted,
  groupDragged,
  groupKeyed,
  groupMoved,
  isSelected,
  pasted,
  pointsInBox,
  selectionAfter,
  selectionJoined,
  selectionToggled,
  followedTo,
  shifted,
  type Box,
  type Copied,
  type Selection,
  type Shift,
} from "../laneSelection";
import { LANE_TOOLS, SHAPES, SHAPE_WORDS, TOOL_WORDS, draws, drawingSent, drawnOver, drawnTo, strokeStarted, type LaneTool, type ShapeKind, type ChoiceWords } from "../laneDrawing";
import { gridPoint, type TimeAxis } from "./geometry";
import type { Meter } from "./noteText";
import { PointMenu, SetPointValue, type MenuAt } from "./PointMenu";
import { anyWayFrom, usePointerDrag } from "./pointerDrag";

export const LANE_HEIGHT = 48;
const POINT_SIZE = 9;

type LanesProject = LaneProject & Pick<ProjectView, "ticksPerBar" | "ticksPerBeat" | "lengthTicks">;

export interface AutomationLanesProps {
  project: LanesProject;
  trackId: TrackId | null;
  shown: readonly LaneSetting[];
  onShown(shown: readonly LaneSetting[]): void;
  viewport: TimeAxis | null;
  gutter: number;
  grid: number;
  playheadTick: Tick;
  onEdit(command: EditCommand): void;
}

interface PointHeld extends PointId {
  setting: LaneSetting;
}

interface PointDragged extends PointHeld {
  dragging: Dragging;
}

interface GroupDragged extends PointHeld {
  points: Selection;
  by: Shift;
}

interface RampBent extends PointHeld {
  bend: number;
}

interface PointAsked extends PointHeld {
  at: MenuAt;
  asking: "menu" | "value";
}

interface Chosen {
  setting: LaneSetting;
  points: Selection;
}

interface Drawing {
  setting: LaneSetting;
  points: CurvePoint[];
  at: CurvePoint;
}

interface BoxDrawn {
  setting: LaneSetting;
  box: Box;
}

interface Pointer {
  clientX: number;
  clientY: number;
  altKey: boolean;
}

const pointerOf = ({ clientX, clientY, altKey }: Pointer): Pointer => ({ clientX, clientY, altKey });

const opensMenu = (event: React.KeyboardEvent) => event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey);

const withCommand = (event: React.KeyboardEvent, letter: string) => event.metaKey && !event.altKey && !event.ctrlKey && event.key.toLowerCase() === letter;

const FIRST_PRESS_OF_A_SERIES = 1;

const onTheLaneArea = (event: React.MouseEvent<HTMLElement>) => event.target === event.currentTarget.querySelector(".automation-lane-area");

const heldAt = (setting: LaneSetting, { tick, which }: PointId): PointHeld => ({ setting, tick, which });

const isHeld = (held: PointHeld | null, setting: LaneSetting, point: PointId) =>
  held?.setting === setting && held.tick === point.tick && held.which === point.which;

const onlyThePoint = (held: PointHeld): Chosen => ({ setting: held.setting, points: [{ tick: held.tick, which: held.which }] });

const deleteWords = (several: number) => (several > 1 ? `Delete ${several} points` : "Delete point");

function keyed<E>(event: React.KeyboardEvent, edit: E | null, then: (edit: E | null) => void) {
  if (!edit && !event.key.startsWith("Arrow")) return;
  event.preventDefault();
  event.stopPropagation();
  then(edit);
}

export function AutomationLanes({ project, trackId, shown, onShown, viewport, gutter, grid, playheadTick, onEdit }: AutomationLanesProps) {
  const [chosen, setChosen] = useState<Chosen | null>(null);
  const [dragged, setDragged] = useState<PointDragged | null>(null);
  const [groupDrag, setGroupDrag] = useState<GroupDragged | null>(null);
  const [boxDrawn, setBoxDrawn] = useState<BoxDrawn | null>(null);
  const [bending, setBending] = useState<RampBent | null>(null);
  const [tool, setTool] = useState<LaneTool>("pointer");
  const [shape, setShape] = useState<ShapeKind>("square");
  const [drawing, setDrawing] = useState<Drawing | null>(null);
  const [refusal, setRefusal] = useState<string | null>(null);
  const [asked, setAsked] = useState<PointAsked | null>(null);
  const [valueRefusal, setValueRefusal] = useState<string | null>(null);
  const firstPress = useRef<PointHeld | null>(null);
  const focusWanted = useRef<PointHeld | null>(null);
  const togglingWithShift = useRef(false);
  const clipboard = useRef<Copied | null>(null);
  const lanesRef = useRef<HTMLDivElement>(null);
  const followPointer = usePointerDrag();
  const latest = useRef({ viewport, grid, project });
  latest.current = { viewport, grid, project };

  useEffect(() => {
    const wanted = focusWanted.current;
    if (!wanted) return;
    const point = lanesRef.current?.querySelector<HTMLElement>(`[data-setting="${wanted.setting}"][data-tick="${wanted.tick}"][data-which="${wanted.which}"]`);
    if (point) {
      focusWanted.current = null;
      point.focus();
    }
  });

  const settings = lanesFor(trackId);
  const curveOf = (setting: LaneSetting) => laneOf(project, trackId, setting);
  const askedPoint = asked ? pointNamed(curveOf(asked.setting).curve, asked) : undefined;

  useEffect(() => {
    if (asked && !askedPoint) setAsked(null);
  }, [asked, askedPoint]);

  useEffect(() => setChosen(null), [trackId]);

  const chosenIn = (setting: LaneSetting): Selection =>
    chosen?.setting === setting ? chosen.points.filter((point) => pointNamed(curveOf(setting).curve, point) !== undefined) : NOTHING_CHOSEN;

  const severalChosenWith = (setting: LaneSetting, point: PointId): Selection | null => {
    const points = chosenIn(setting);
    return points.length > 1 && isSelected(points, point) ? points : null;
  };

  function send(setting: LaneSetting, edit: LaneEdit | null, then: PointHeld | null = null) {
    const of = automatedOf(setting, trackId);
    if (!edit || !of) return;
    if (edit.type === "refused") return setRefusal(edit.words);
    setRefusal(null);
    onEdit({ type: "editCurve", of, edit });
    if (then) {
      focusWanted.current = then;
      setChosen(onlyThePoint(then));
    }
  }

  function sendForSeveral(setting: LaneSetting, edit: CurveEdit | null) {
    if (!edit) return;
    const after = selectionAfter(curveOf(setting).curve, edit);
    send(setting, edit);
    setChosen({ setting, points: after });
    if (after.length > 0) focusWanted.current = heldAt(setting, after[0]);
  }

  function pressedAt(row: Element, pointer: Pointer, kind: LaneKind): CurvePoint | null {
    const { viewport, grid, project } = latest.current;
    if (!viewport) return null;
    const { x, y } = gridPoint(pointer, row, gutter);
    return { tick: laneTick(x, viewport, grid, pointer.altKey, project.lengthTicks), value: valueAtY(y, kind, LANE_HEIGHT) };
  }

  function pressLane(setting: LaneSetting, event: React.MouseEvent<HTMLDivElement>) {
    if (event.button !== 0 || !onTheLaneArea(event)) return;
    const secondPressAfterAPoint = event.detail > FIRST_PRESS_OF_A_SERIES && firstPress.current !== null;
    firstPress.current = null;
    if (secondPressAfterAPoint) return;
    event.preventDefault();
    const row = event.currentTarget;
    const pressed = pointerOf(event);
    if (draws(tool)) return followDrawing(row, setting, pressed, () => addUnlessOnARamp(row, setting, pressed));
    const ramp = event.altKey ? rampUnder(event.currentTarget, setting, event) : null;
    if (ramp) return followBend(setting, ramp, pointerOf(event));
    followBox(event.currentTarget, setting, pointerOf(event), event.shiftKey);
  }

  function addUnlessOnARamp(row: HTMLElement, setting: LaneSetting, pressed: Pointer) {
    if (!pressed.altKey || !rampUnder(row, setting, pressed)) addPointAt(row, setting, pressed);
  }

  function followDrawing(row: Element, setting: LaneSetting, pressed: Pointer, onStill?: () => void) {
    const kind = LANES[setting];
    const start = pressedAt(row, pressed, kind);
    if (!start) return;
    let stroke = strokeStarted(start);
    const drawnAt = (pointer: MouseEvent): Drawing | null => {
      const at = pressedAt(row, pointer, kind);
      const { viewport, grid } = latest.current;
      if (!at || !viewport) return null;
      const drawn = drawnTo({ tool, shape, cycle: grid }, start, stroke, at, { axis: viewport, kind, height: LANE_HEIGHT });
      stroke = drawn.stroke;
      return { setting, points: drawn.points, at };
    };
    followPointer(anyWayFrom(pressed.clientX, pressed.clientY), {
      onDrag(pointer) {
        const drawn = drawnAt(pointer);
        if (drawn) setDrawing(drawn);
      },
      onDrop(pointer) {
        const drawn = drawnAt(pointer);
        if (!drawn || drawn.points.length === 0) return;
        setChosen(null);
        send(setting, drawingSent(curveOf(setting).curve, drawn.points));
      },
      onStill,
      onEnd: () => setDrawing(null),
    });
  }

  function rampUnder(row: Element, setting: LaneSetting, pointer: Pointer): PointId | null {
    const { viewport } = latest.current;
    return viewport && rampAt(curveOf(setting).curve, gridPoint(pointer, row, gutter), viewport, LANES[setting], LANE_HEIGHT);
  }

  function followBend(setting: LaneSetting, ramp: PointId, pressed: Pointer) {
    const from = rampBend(curveOf(setting).curve, ramp);
    const bendTo = (pointer: MouseEvent) => bendDragged(from, pressed.clientY, pointer.clientY, LANE_HEIGHT);
    followPointer(anyWayFrom(pressed.clientX, pressed.clientY), {
      onDrag: (pointer) => setBending({ ...heldAt(setting, ramp), bend: bendTo(pointer) }),
      onDrop: (pointer) => send(setting, rampBent(curveOf(setting).curve, ramp, bendTo(pointer))),
      onEnd: () => setBending(null),
    });
  }

  function doubleClickLane(setting: LaneSetting, event: React.MouseEvent<HTMLDivElement>) {
    if (!event.altKey || !onTheLaneArea(event)) return;
    const ramp = rampUnder(event.currentTarget, setting, event);
    if (ramp) send(setting, rampStraightened(curveOf(setting).curve, ramp));
  }

  function followBox(row: HTMLElement, setting: LaneSetting, pressed: Pointer, adding: boolean) {
    const boxTo = (pointer: MouseEvent): Box => boxAround(gridPoint(pressed, row, gutter), gridPoint(pointer, row, gutter));
    followPointer(anyWayFrom(pressed.clientX, pressed.clientY), {
      onDrag: (pointer) => setBoxDrawn({ setting, box: boxTo(pointer) }),
      onDrop(pointer) {
        const { viewport } = latest.current;
        if (!viewport) return;
        const inBox = pointsInBox(curveOf(setting).curve, boxTo(pointer), viewport, LANES[setting], LANE_HEIGHT);
        const points = adding ? selectionJoined(chosenIn(setting), inBox) : inBox;
        setChosen({ setting, points });
        focusOnFirstOr(row, setting, points);
      },
      onStill: () => addPointAt(row, setting, pressed),
      onEnd: () => setBoxDrawn(null),
    });
  }

  function addPointAt(row: Element, setting: LaneSetting, pointer: Pointer) {
    const at = pressedAt(row, pointer, LANES[setting]);
    if (at) sendAndFollow(setting, pointAdded(curveOf(setting).curve, at.tick, at.value, project));
  }

  function sendAndFollow(setting: LaneSetting, edit: LaneEdit | null) {
    if (edit?.type === "add") return send(setting, edit, { setting, ...addedAs(curveOf(setting).curve, edit.tick) });
    if (edit?.type !== "move") return send(setting, edit);
    const as = movedAs(curveOf(setting).curve, { tick: edit.fromTick, which: edit.fromWhich }, edit.tick);
    send(setting, edit, { setting, ...as });
  }

  function choose(setting: LaneSetting, point: PointId) {
    if (togglingWithShift.current || isSelected(chosenIn(setting), point)) return;
    setChosen(onlyThePoint(heldAt(setting, point)));
  }

  function pressPoint(setting: LaneSetting, point: LanePoint, event: React.MouseEvent<HTMLDivElement>) {
    if (event.button !== 0 || event.ctrlKey) return;
    event.preventDefault();
    event.stopPropagation();
    if (event.shiftKey) return toggle(setting, point, event.currentTarget);
    event.currentTarget.focus();
    choose(setting, point);
    if (event.detail <= FIRST_PRESS_OF_A_SERIES) firstPress.current = heldAt(setting, point);
    const row = event.currentTarget.closest("[data-lane]");
    if (!row) return;
    const pressed = pointerOf(event);
    if (draws(tool)) return followDrawing(row, setting, pressed, () => {
        if (pressed.altKey) deletePoint(setting, point);
      });
    const several = severalChosenWith(setting, point);
    if (several) followGroupDrag(row, setting, point, several, pressed);
    else followDrag(row, setting, point, pressed);
  }

  function focusOnFirstOr(row: HTMLElement, setting: LaneSetting, points: Selection) {
    if (points.length > 0) focusWanted.current = heldAt(setting, points[0]);
    else row.focus();
  }

  function toggle(setting: LaneSetting, point: LanePoint, target: HTMLElement) {
    const points = selectionToggled(chosenIn(setting), point);
    setChosen({ setting, points });
    const row = target.closest<HTMLElement>("[data-lane]");
    if (!isSelected(points, point)) return row && focusOnFirstOr(row, setting, points);
    togglingWithShift.current = true;
    target.focus();
    togglingWithShift.current = false;
  }

  function deletePoint(setting: LaneSetting, point: PointId) {
    const several = severalChosenWith(setting, point);
    if (several) return sendForSeveral(setting, groupDeleted(several));
    send(setting, pointDeleted(point));
  }

  function doubleClickPoint(setting: LaneSetting, point: LanePoint) {
    if (isHeld(firstPress.current, setting, point)) deletePoint(setting, point);
    firstPress.current = null;
  }

  function openMenu(setting: LaneSetting, point: LanePoint, at: MenuAt) {
    setValueRefusal(null);
    setAsked({ ...heldAt(setting, point), at, asking: "menu" });
  }

  function closeAsked(backToThePoint: boolean) {
    if (asked && backToThePoint) {
      focusWanted.current = heldAt(asked.setting, asked);
      choose(asked.setting, asked);
    }
    setAsked(null);
  }

  function deleteAsked() {
    if (asked) deletePoint(asked.setting, asked);
    setAsked(null);
  }

  function setAskedValue(typed: TypedPoint) {
    if (!asked) return;
    const { curve } = curveOf(asked.setting);
    const edit = pointSet(curve, asked, typed, { kind: LANES[asked.setting], lengthTicks: project.lengthTicks, meter: project });
    if (edit?.type === "refused") return setValueRefusal(edit.words);
    setAsked(null);
    if (!edit) return closeAsked(true);
    sendAndFollow(asked.setting, edit);
  }

  function dragView(setting: LaneSetting, pointer: MouseEvent) {
    const { viewport, grid, project } = latest.current;
    if (!viewport) return null;
    return { axis: viewport, kind: LANES[setting], height: LANE_HEIGHT, grid, free: pointer.altKey, lengthTicks: project.lengthTicks, dotSize: POINT_SIZE };
  }

  function draggedTo(row: Element, setting: LaneSetting, from: PointId, pointer: MouseEvent): Dragging | null {
    const view = dragView(setting, pointer);
    return view && pointDragged(curveOf(setting).curve, from, gridPoint(pointer, row, gutter), view);
  }

  function followDrag(row: Element, setting: LaneSetting, point: LanePoint, pressed: Pointer) {
    const from = { tick: point.tick, which: point.which };
    followPointer(anyWayFrom(pressed.clientX, pressed.clientY), {
      onDrag(pointer) {
        const dragging = draggedTo(row, setting, from, pointer);
        if (dragging) setDragged({ setting, ...from, dragging });
      },
      onDrop(pointer) {
        const dragging = draggedTo(row, setting, from, pointer);
        if (!dragging) return;
        const { curve } = curveOf(setting);
        const { dragged } = dragPreview(curve, from, dragging);
        send(setting, dragDropped(curve, from, dragging, project), { setting, tick: dragged.tick, which: dragged.which });
      },
      onStill() {
        if (pressed.altKey) send(setting, pointDeleted(from));
      },
      onEnd: () => setDragged(null),
    });
  }

  function groupDraggedTo(row: Element, setting: LaneSetting, grabbed: PointId, points: Selection, pointer: MouseEvent): Shift | null {
    const view = dragView(setting, pointer);
    return view && groupDragged(curveOf(setting).curve, points, grabbed, gridPoint(pointer, row, gutter), view);
  }

  function followGroupDrag(row: Element, setting: LaneSetting, point: LanePoint, points: Selection, pressed: Pointer) {
    const grabbed = { tick: point.tick, which: point.which };
    followPointer(anyWayFrom(pressed.clientX, pressed.clientY), {
      onDrag(pointer) {
        const by = groupDraggedTo(row, setting, grabbed, points, pointer);
        if (by) setGroupDrag({ setting, ...grabbed, points, by });
      },
      onDrop(pointer) {
        const by = groupDraggedTo(row, setting, grabbed, points, pointer);
        if (by) sendForSeveral(setting, groupMoved(points, by));
      },
      onStill() {
        if (pressed.altKey) sendForSeveral(setting, groupDeleted(points));
      },
      onEnd: () => setGroupDrag(null),
    });
  }

  function keyOnPoint(setting: LaneSetting, point: LanePoint, event: React.KeyboardEvent<HTMLDivElement>) {
    if (opensMenu(event)) {
      event.preventDefault();
      event.stopPropagation();
      const { right, bottom } = event.currentTarget.getBoundingClientRect();
      return openMenu(setting, point, { x: right, y: bottom });
    }
    const { curve } = curveOf(setting);
    const room = { grid, kind: LANES[setting], lengthTicks: project.lengthTicks, meter: project };
    const pressed = { key: event.key, shift: event.shiftKey };
    const several = severalChosenWith(setting, point);
    if (several) return keyed(event, groupKeyed(curve, several, pressed, room), (edit) => sendForSeveral(setting, edit));
    keyed(event, pointNudged(curve, point, pressed, room), (edit) => sendAndFollow(setting, edit));
  }

  function copy(setting: LaneSetting) {
    const copied = copiedFrom(curveOf(setting).curve, chosenIn(setting), setting);
    if (copied) clipboard.current = copied;
  }

  function paste(setting: LaneSetting) {
    if (!clipboard.current) return;
    const at = playheadPointTick(playheadTick, project.lengthTicks);
    sendForSeveral(setting, pasted(clipboard.current, setting, at, project.lengthTicks));
  }

  function keyInLane(setting: LaneSetting, event: React.KeyboardEvent<HTMLDivElement>) {
    if (event.key === "Escape") return letGo(setting, event);
    const copying = withCommand(event, "c");
    if (!copying && !withCommand(event, "v")) return keyOnLane(setting, event);
    event.preventDefault();
    event.stopPropagation();
    if (copying) copy(setting);
    else paste(setting);
  }

  function letGo(setting: LaneSetting, event: React.KeyboardEvent) {
    if (chosenIn(setting).length === 0) return;
    event.stopPropagation();
    setChosen(null);
  }

  function keyOnLane(setting: LaneSetting, event: React.KeyboardEvent<HTMLDivElement>) {
    if (event.target !== event.currentTarget || event.key !== "Enter") return;
    event.preventDefault();
    event.stopPropagation();
    sendAndFollow(setting, pointAtPlayhead(curveOf(setting), playheadTick, project.lengthTicks, project));
  }

  const previewOf = (setting: LaneSetting, curve: Curve): DragPreview | null =>
    dragged?.setting === setting ? dragPreview(curve, dragged, dragged.dragging) : null;

  const bentOf = (setting: LaneSetting, curve: Curve) => (bending?.setting === setting ? bentPreview(curve, bending, bending.bend) : null);

  const drawingOf = (setting: LaneSetting, curve: Curve) => (drawing?.setting === setting ? drawnOver(curve, drawing.points) : null);

  const groupPreviewOf = (setting: LaneSetting, curve: Curve) => (groupDrag?.setting === setting ? shifted(curve, groupDrag.points, groupDrag.by) : null);

  return (
    <div ref={lanesRef} role="region" aria-label="Automation lanes" className="automation-lanes">
      <div role="toolbar" aria-label="Show automation lanes" className="automation-lane-switches" style={{ paddingLeft: gutter }}>
        {settings.map((setting) => {
          const on = shown.includes(setting);
          const hasCurve = curveOf(setting).curve.length > 0;
          return (
            <button
              key={setting}
              type="button"
              aria-pressed={on}
              className="track-switch lane-switch"
              data-has-curve={hasCurve}
              title={`${on ? "Hide" : "Show"} the ${LANES[setting].name.toLowerCase()} lane${hasCurve ? " (it has a curve)" : ""}`}
              onClick={() => onShown(lanesToggled(shown, setting))}
            >
              {LANES[setting].name}
            </button>
          );
        })}
        {shown.length > 0 && <PressedChoice label="Automation tool" options={LANE_TOOLS} words={TOOL_WORDS} picked={tool} onPick={setTool} />}
        {shown.length > 0 && tool === "shape" && <PressedChoice label="Shape" options={SHAPES} words={SHAPE_WORDS} picked={shape} onPick={setShape} />}
      </div>
      {settings
        .filter((setting) => shown.includes(setting))
        .map((setting) => {
          const kind = LANES[setting];
          const { curve } = curveOf(setting);
          const preview = previewOf(setting, curve);
          const groupPreview = groupPreviewOf(setting, curve);
          const bent = bentOf(setting, curve);
          const drawnNow = drawingOf(setting, curve);
          const drawn = drawnNow ?? groupPreview?.curve ?? preview?.curve ?? bent ?? curve;
          const drawingAt = drawing?.setting === setting ? drawing.at : undefined;
          const bentFrom = bending && bent ? pointNamed(bent, bending) : undefined;
          const shownChosen = groupPreview?.moved ?? (preview ? [preview.dragged] : chosenIn(setting));
          const grabbedTo = groupDrag && groupPreview ? followedTo(curve, groupDrag.points, groupDrag, groupDrag.by) : undefined;
          const grabbed = grabbedTo && pointNamed(drawn, grabbedTo);
          return (
            <div
              key={setting}
              data-lane={setting}
              role="group"
              aria-label={`${kind.name} lane`}
              title={laneTitle(kind, tool)}
              tabIndex={0}
              className="automation-lane"
              onMouseDown={(event) => pressLane(setting, event)}
              onKeyDown={(event) => keyInLane(setting, event)}
              onDoubleClick={(event) => doubleClickLane(setting, event)}
              style={{ position: "relative", height: LANE_HEIGHT }}
            >
              <div className="automation-lane-name" style={{ position: "absolute", left: 0, top: 0, width: gutter }}>
                {kind.name}
              </div>
              {viewport && (
                <div className="automation-lane-area" style={{ position: "absolute", top: 0, bottom: 0, left: gutter, width: viewport.width }}>
                  <svg width={viewport.width} height={LANE_HEIGHT} style={{ position: "absolute", inset: 0, pointerEvents: "none" }}>
                    <polyline
                      className="automation-lane-curve"
                      fill="none"
                      points={curveLine(drawn, viewport, kind, LANE_HEIGHT)
                        .map(({ x, y }) => `${x},${y}`)
                        .join(" ")}
                    />
                  </svg>
                  {lanePoints(drawn).map((point) => {
                    const dot = dotAt(point, viewport, kind, LANE_HEIGHT);
                    return (
                      <div
                        key={`${point.tick}-${point.which}`}
                        role="button"
                        tabIndex={0}
                        aria-label={pointWords(point, kind, project)}
                        data-setting={setting}
                        data-tick={point.tick}
                        data-which={point.which}
                        data-selected={isSelected(shownChosen, point)}
                        className="automation-lane-point"
                        onMouseDown={(event) => pressPoint(setting, point, event)}
                        onKeyDown={(event) => keyOnPoint(setting, point, event)}
                        onDoubleClick={() => doubleClickPoint(setting, point)}
                        onContextMenu={(event) => {
                          event.preventDefault();
                          openMenu(setting, point, { x: event.clientX, y: event.clientY });
                        }}
                        onFocus={() => choose(setting, point)}
                        style={dotBox(dot)}
                      />
                    );
                  })}
                  {preview?.replaced && <ReplacedDot point={preview.replaced} at={dotAt(preview.replaced, viewport, kind, LANE_HEIGHT)} words={pointWords(preview.replaced, kind, project)} />}
                  {preview && <DragReadout at={dotAt(preview.dragged, viewport, kind, LANE_HEIGHT)} words={pointWords(preview.dragged, kind, project)} />}
                  {grabbed && <DragReadout at={dotAt(grabbed, viewport, kind, LANE_HEIGHT)} words={pointWords(grabbed, kind, project)} />}
                  {bending && bentFrom && (
                    <DragReadout label="Bent ramp" at={dotAt(bentFrom, viewport, kind, LANE_HEIGHT)} words={rampWords(bentFrom, bending.bend, kind, project)} />
                  )}
                  {drawnNow && drawingAt && <DragReadout label="Drawn point" at={dotAt(drawingAt, viewport, kind, LANE_HEIGHT)} words={pointWords(drawingAt, kind, project)} />}
                  {boxDrawn?.setting === setting && <ChoosingBox box={boxDrawn.box} />}
                </div>
              )}
              {curve.length > 0 && (
                <button
                  type="button"
                  className="automation-lane-clear"
                  aria-label={`Clear the ${kind.name.toLowerCase()} curve`}
                  onMouseDown={(event) => event.stopPropagation()}
                  onClick={() => send(setting, { type: "clear" })}
                  style={{ position: "absolute", right: 0, top: 0 }}
                >
                  Clear
                </button>
              )}
            </div>
          );
        })}
      {asked && askedPoint && (
        <AskedAboutPoint
          asked={asked}
          point={askedPoint}
          meter={project}
          deleting={deleteWords(severalChosenWith(asked.setting, asked)?.length ?? 1)}
          refusal={valueRefusal}
          onDelete={deleteAsked}
          onAskValue={() => setAsked({ ...asked, asking: "value" })}
          onSet={setAskedValue}
          onClose={() => closeAsked(true)}
        />
      )}
      {refusal && (
        <p role="status" aria-label="Automation lane refused" className="automation-lane-refusal small" style={{ margin: 0, paddingLeft: gutter }}>
          {refusal}
        </p>
      )}
    </div>
  );
}

const laneTitle = (kind: LaneKind, tool: LaneTool) =>
  draws(tool)
    ? `${kind.name} lane. ${TOOL_WORDS[tool].title}. A click on empty lane adds a point; double-click or Option-click a point to delete it; Option-double-click a ramp to straighten it.`
    : `${kind.name} lane: click to add a point, drag one to move it up to its neighbours (hold Option not to snap; dropped onto a neighbour, it replaces it). Drag across empty lane to choose the points in a box, Shift-click to add or take away one; the chosen points move, nudge, delete and copy together, and Command-V pastes them at the playhead. Escape lets them go. Option-drag a ramp up or down to bend it; Option-double-click it to straighten it. To delete a point, double-click it, Option-click it, right-click it for Delete point (or Set value… to type it), or press Delete on the chosen one. Enter adds one at the playhead.`;

interface PressedChoiceProps<T extends string> {
  label: string;
  options: readonly T[];
  words: Readonly<Record<T, ChoiceWords>>;
  picked: T;
  onPick(picked: T): void;
}

function PressedChoice<T extends string>({ label, options, words, picked, onPick }: PressedChoiceProps<T>) {
  return (
    <div role="group" aria-label={label} className="automation-lane-tools">
      {options.map((each) => (
        <button key={each} type="button" aria-pressed={each === picked} className="track-switch lane-switch" title={words[each].title} onClick={() => onPick(each)}>
          {words[each].name}
        </button>
      ))}
    </div>
  );
}

function ChoosingBox({ box }: { box: Box }) {
  return (
    <div
      aria-hidden="true"
      className="automation-lane-box"
      style={{ position: "absolute", left: box.left, top: box.top, width: box.right - box.left, height: box.bottom - box.top, pointerEvents: "none" }}
    />
  );
}

const dotBox = (at: LinePoint) => ({ position: "absolute" as const, width: POINT_SIZE, height: POINT_SIZE, left: at.x - POINT_SIZE / 2, top: at.y - POINT_SIZE / 2 });

function ReplacedDot({ point, at, words }: { point: LanePoint; at: LinePoint; words: string }) {
  return (
    <div
      role="img"
      aria-label={`${words}, replaced if dropped here`}
      data-tick={point.tick}
      data-which={point.which}
      data-replaced="true"
      className="automation-lane-point automation-lane-point-replaced"
      style={{ ...dotBox(at), pointerEvents: "none" }}
    />
  );
}

function DragReadout({ at, words, label = "Dragged point" }: { at: LinePoint; words: string; label?: string }) {
  return (
    <div
      role="status"
      aria-label={label}
      className="automation-lane-readout small"
      style={{ position: "absolute", left: at.x + POINT_SIZE, top: Math.max(0, at.y - POINT_SIZE), pointerEvents: "none", whiteSpace: "nowrap" }}
    >
      {words}
    </div>
  );
}

interface AskedAboutPointProps {
  asked: PointAsked;
  point: LanePoint;
  meter: Meter;
  deleting: string;
  refusal: string | null;
  onDelete(): void;
  onAskValue(): void;
  onSet(typed: TypedPoint): void;
  onClose(): void;
}

function AskedAboutPoint({ asked, point, meter, deleting, refusal, onDelete, onAskValue, onSet, onClose }: AskedAboutPointProps) {
  const kind = LANES[asked.setting];
  if (asked.asking === "menu") return <PointMenu at={asked.at} words={pointWords(point, kind, meter)} deleting={deleting} onDelete={onDelete} onSetValue={onAskValue} onClose={onClose} />;
  return <SetPointValue at={asked.at} name={settingPointWords(point, kind, meter)} start={typedPointOf(point, kind, meter)} refusal={refusal} onSet={onSet} onClose={onClose} />;
}
