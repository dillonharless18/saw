import { useEffect, useRef, useState, type ReactNode } from "react";

import {
  kindOf,
  addedAs,
  automatedOf,
  bendDragged,
  dotAt,
  dragDropped,
  dragPreview,
  laneOf,
  laneRow,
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
  emptyLaneHint,
  grabOffset,
  laneMarks,
  lessOffset,
  nearestPoint,
  nowLineY,
  readoutWords,
  withinThePlot,
  typedPointOf,
  valueAtY,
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
import type { Curve } from "../automation";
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
  type Box,
  type Copied,
  type Selection,
  type Shift,
} from "../laneSelection";
import { LANE_TOOLS, SHAPES, SHAPE_WORDS, TOOL_WORDS, draws, drawingSent, drawnTo, strokeStarted, type LaneTool, type ShapeKind, type ChoiceWords } from "../laneDrawing";
import type { TimeAxis } from "./geometry";
import type { Meter } from "./noteText";
import { PointMenu, SetPointValue, type MenuAt } from "./PointMenu";
import { anyWayFrom, usePointerDrag } from "./pointerDrag";
import type { Drawing, GroupDragged, PointDragged, PointHeld, RampBent } from "./laneGestures";
import { gestureUnderWay, lanePicture, type LanePicture } from "./lanePicture";
import { KeptLane } from "./KeptLane";
import { GRAB_SIZE, LANE_HEIGHT, LaneHead, LaneLine, LanePlot, MarkLabels, MarkLines, PLOT_HEIGHT, POINT_SIZE, PointReadout, SettingNow, dotBox, spotInPlot, type Spot } from "./laneParts";
import { LaneSwitches, type LaneSwitch } from "./LaneSwitches";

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
  noteLaneSwitch?: ReactNode;
  noteLane?: ReactNode;
}

interface PointAsked extends PointHeld {
  at: MenuAt;
  asking: "menu" | "value";
}

interface Chosen {
  setting: LaneSetting;
  points: Selection;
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
const GRAB_REACH = GRAB_SIZE / 2;
const PLOT_EDGE_REACH = POINT_SIZE / 2;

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

export function AutomationLanes({ project, trackId, shown, onShown, viewport, gutter, grid, playheadTick, onEdit, noteLaneSwitch, noteLane }: AutomationLanesProps) {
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
  const [rested, setRested] = useState<PointHeld | null>(null);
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
    const point = dotOf(wanted);
    if (point) {
      focusWanted.current = null;
      point.focus();
    }
  });

  const dotOf = (held: PointHeld) =>
    lanesRef.current?.querySelector<HTMLElement>(`[data-setting="${held.setting}"][data-tick="${held.tick}"][data-which="${held.which}"]`) ?? null;

  const settings = lanesFor(project, trackId);
  const kindIn = (setting: LaneSetting) => kindOf(setting, project);
  const curveOf = (setting: LaneSetting) => laneOf(project, trackId, setting);
  const switchOf = (setting: LaneSetting): LaneSwitch => {
    const { name, inWords } = kindIn(setting);
    return { type: "switch", setting, name, inWords, on: shown.includes(setting), hasCurve: curveOf(setting).curve.length > 0 };
  };
  const askedPoint = asked ? pointNamed(curveOf(asked.setting).curve, asked) : undefined;

  useEffect(() => {
    if (asked && !askedPoint) setAsked(null);
  }, [asked, askedPoint]);

  useEffect(() => setChosen(null), [trackId]);

  const restedPoint = rested ? pointNamed(curveOf(rested.setting).curve, rested) : undefined;

  useEffect(() => {
    if (rested && !restedPoint) setRested(null);
  }, [rested, restedPoint]);

  const restedIn = (setting: LaneSetting, drawn: Curve): LanePoint | null => (rested?.setting === setting ? (pointNamed(drawn, rested) ?? null) : null);

  const restOn = (setting: LaneSetting, point: PointId) => setRested((was) => (isHeld(was, setting, point) ? was : heldAt(setting, point)));

  const chosenIn = (setting: LaneSetting): Selection =>
    chosen?.setting === setting ? chosen.points.filter((point) => pointNamed(curveOf(setting).curve, point) !== undefined) : NOTHING_CHOSEN;

  const severalChosenWith = (setting: LaneSetting, point: PointId): Selection | null => {
    const points = chosenIn(setting);
    return points.length > 1 && isSelected(points, point) ? points : null;
  };

  function send(setting: LaneSetting, edit: LaneEdit | null, then: PointHeld | null = null) {
    const of = automatedOf(setting, trackId, project);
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

  const spotIn = (row: Element, pointer: Spot) => spotInPlot(row, pointer, gutter);

  function pressedAt(row: Element, pointer: Pointer, kind: LaneKind): CurvePoint | null {
    const { viewport, grid, project } = latest.current;
    if (!viewport) return null;
    const { x, y } = spotIn(row, pointer);
    return { tick: laneTick(x, viewport, grid, pointer.altKey, project.lengthTicks), value: valueAtY(y, kind, PLOT_HEIGHT) };
  }

  function pressLane(setting: LaneSetting, event: React.MouseEvent<HTMLDivElement>) {
    if (event.button !== 0 || !onTheLaneArea(event)) return;
    if (!withinThePlot(spotIn(event.currentTarget, event).y, PLOT_HEIGHT, PLOT_EDGE_REACH)) return;
    const secondPressAfterAPoint = event.detail > FIRST_PRESS_OF_A_SERIES && firstPress.current !== null;
    firstPress.current = null;
    if (secondPressAfterAPoint) return;
    event.preventDefault();
    followLanePress(event.currentTarget, setting, pointerOf(event), event.shiftKey);
  }

  function followLanePress(row: HTMLElement, setting: LaneSetting, pressed: Pointer, adding: boolean) {
    if (draws(tool)) return followDrawing(row, setting, pressed, () => addUnlessOnARamp(row, setting, pressed));
    const ramp = pressed.altKey ? rampUnder(row, setting, pressed) : null;
    if (ramp) return followBend(setting, ramp, pressed);
    followBox(row, setting, pressed, adding);
  }

  function addUnlessOnARamp(row: HTMLElement, setting: LaneSetting, pressed: Pointer) {
    if (!pressed.altKey || !rampUnder(row, setting, pressed)) addPointAt(row, setting, pressed);
  }

  function followDrawing(row: Element, setting: LaneSetting, pressed: Pointer, onStill?: () => void) {
    const kind = kindIn(setting);
    const start = pressedAt(row, pressed, kind);
    if (!start) return;
    let stroke = strokeStarted(start);
    const drawnAt = (pointer: MouseEvent): Drawing | null => {
      const at = pressedAt(row, pointer, kind);
      const { viewport, grid } = latest.current;
      if (!at || !viewport) return null;
      const drawn = drawnTo({ tool, shape, cycle: grid }, start, stroke, at, { axis: viewport, kind, height: PLOT_HEIGHT });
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
    return viewport && rampAt(curveOf(setting).curve, spotIn(row, pointer), viewport, kindIn(setting), PLOT_HEIGHT);
  }

  function followBend(setting: LaneSetting, ramp: PointId, pressed: Pointer) {
    const from = rampBend(curveOf(setting).curve, ramp);
    const bendTo = (pointer: MouseEvent) => bendDragged(from, pressed.clientY, pointer.clientY, PLOT_HEIGHT);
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
    const boxTo = (pointer: MouseEvent): Box => boxAround(spotIn(row, pressed), spotIn(row, pointer));
    followPointer(anyWayFrom(pressed.clientX, pressed.clientY), {
      onDrag: (pointer) => setBoxDrawn({ setting, box: boxTo(pointer) }),
      onDrop(pointer) {
        const { viewport } = latest.current;
        if (!viewport) return;
        const inBox = pointsInBox(curveOf(setting).curve, boxTo(pointer), viewport, kindIn(setting), PLOT_HEIGHT);
        const points = adding ? selectionJoined(chosenIn(setting), inBox) : inBox;
        setChosen({ setting, points });
        focusOnFirstOr(row, setting, points);
      },
      onStill: () => addPointAt(row, setting, pressed),
      onEnd: () => setBoxDrawn(null),
    });
  }

  function addPointAt(row: Element, setting: LaneSetting, pointer: Pointer) {
    const at = pressedAt(row, pointer, kindIn(setting));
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

  function aimedAt(setting: LaneSetting, under: LanePoint, event: React.MouseEvent<HTMLElement>): LanePoint {
    const { viewport } = latest.current;
    const row = event.currentTarget.closest("[data-lane]");
    if (!viewport || !row) return under;
    return nearestPoint(lanePoints(curveOf(setting).curve), spotIn(row, event), viewport, kindIn(setting), PLOT_HEIGHT, GRAB_REACH) ?? under;
  }

  function pressPoint(setting: LaneSetting, under: LanePoint, event: React.MouseEvent<HTMLDivElement>) {
    if (event.button !== 0 || event.ctrlKey) return;
    event.preventDefault();
    event.stopPropagation();
    const point = aimedAt(setting, under, event);
    const dot = dotOf(heldAt(setting, point)) ?? event.currentTarget;
    if (event.shiftKey) return toggle(setting, point, dot);
    dot.focus();
    choose(setting, point);
    if (event.detail <= FIRST_PRESS_OF_A_SERIES) firstPress.current = heldAt(setting, point);
    const row = event.currentTarget.closest("[data-lane]");
    if (row) followPointPress(row, setting, point, pointerOf(event));
  }

  function followPointPress(row: Element, setting: LaneSetting, point: LanePoint, pressed: Pointer) {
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
    const edit = pointSet(curve, asked, typed, { kind: kindIn(asked.setting), lengthTicks: project.lengthTicks, meter: project });
    if (edit?.type === "refused") return setValueRefusal(edit.words);
    setAsked(null);
    if (!edit) return closeAsked(true);
    sendAndFollow(asked.setting, edit);
  }

  function dragView(setting: LaneSetting, pointer: MouseEvent) {
    const { viewport, grid, project } = latest.current;
    if (!viewport) return null;
    return { axis: viewport, kind: kindIn(setting), height: PLOT_HEIGHT, grid, free: pointer.altKey, lengthTicks: project.lengthTicks, dotSize: POINT_SIZE };
  }

  function spotHeldFrom(row: Element, setting: LaneSetting, point: CurvePoint, pressed: Spot): (pointer: Spot) => LinePoint {
    const { viewport } = latest.current;
    if (!viewport) return (pointer) => spotIn(row, pointer);
    const offset = grabOffset(dotAt(point, viewport, kindIn(setting), PLOT_HEIGHT), spotIn(row, pressed), GRAB_REACH);
    return (pointer) => lessOffset(spotIn(row, pointer), offset);
  }

  function draggedTo(setting: LaneSetting, from: PointId, held: LinePoint, pointer: MouseEvent): Dragging | null {
    const view = dragView(setting, pointer);
    return view && pointDragged(curveOf(setting).curve, from, held, view);
  }

  function followDrag(row: Element, setting: LaneSetting, point: LanePoint, pressed: Pointer) {
    const from = { tick: point.tick, which: point.which };
    const heldAtSpot = spotHeldFrom(row, setting, point, pressed);
    followPointer(anyWayFrom(pressed.clientX, pressed.clientY), {
      onDrag(pointer) {
        const dragging = draggedTo(setting, from, heldAtSpot(pointer), pointer);
        if (dragging) setDragged({ setting, ...from, dragging });
      },
      onDrop(pointer) {
        const dragging = draggedTo(setting, from, heldAtSpot(pointer), pointer);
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

  function groupDraggedTo(setting: LaneSetting, grabbed: PointId, points: Selection, held: LinePoint, pointer: MouseEvent): Shift | null {
    const view = dragView(setting, pointer);
    return view && groupDragged(curveOf(setting).curve, points, grabbed, held, view);
  }

  function followGroupDrag(row: Element, setting: LaneSetting, point: LanePoint, points: Selection, pressed: Pointer) {
    const grabbed = { tick: point.tick, which: point.which };
    const heldAtSpot = spotHeldFrom(row, setting, point, pressed);
    followPointer(anyWayFrom(pressed.clientX, pressed.clientY), {
      onDrag(pointer) {
        const by = groupDraggedTo(setting, grabbed, points, heldAtSpot(pointer), pointer);
        if (by) setGroupDrag({ setting, ...grabbed, points, by });
      },
      onDrop(pointer) {
        const by = groupDraggedTo(setting, grabbed, points, heldAtSpot(pointer), pointer);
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
    const room = { grid, kind: kindIn(setting), lengthTicks: project.lengthTicks, meter: project };
    const pressed = { key: event.key, shift: event.shiftKey };
    const several = severalChosenWith(setting, point);
    if (several) return keyed(event, groupKeyed(curve, several, pressed, room), (edit) => sendForSeveral(setting, edit));
    keyed(event, pointNudged(curve, point, pressed, room), (edit) => sendAndFollow(setting, edit));
  }

  function copy(setting: LaneSetting) {
    const copied = copiedFrom(curveOf(setting).curve, chosenIn(setting), kindIn(setting));
    if (copied) clipboard.current = copied;
  }

  function paste(setting: LaneSetting) {
    if (!clipboard.current) return;
    const at = playheadPointTick(playheadTick, project.lengthTicks);
    sendForSeveral(setting, pasted(clipboard.current, kindIn(setting), at, project.lengthTicks));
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

  return (
    <div ref={lanesRef} role="region" aria-label="Automation lanes" className="automation-lanes">
      <div role="toolbar" aria-label="Show lanes" className="automation-lane-switches" style={{ paddingLeft: gutter }}>
        {noteLaneSwitch}
        <LaneSwitches
          row={laneRow(project, trackId, shown).map((each) => (each.type === "switch" ? switchOf(each.setting) : each))}
          onToggle={(setting) => onShown(lanesToggled(shown, setting, settings))}
        />
        {shown.length > 0 && <PressedChoice label="Automation tool" options={LANE_TOOLS} words={TOOL_WORDS} picked={tool} onPick={setTool} />}
        {shown.length > 0 && tool === "shape" && <PressedChoice label="Shape" options={SHAPES} words={SHAPE_WORDS} picked={shape} onPick={setShape} />}
      </div>
      {noteLane}
      {settings
        .filter((setting) => shown.includes(setting))
        .map((setting) => {
          const kind = kindIn(setting);
          const { curve } = curveOf(setting);
          if (kind.keptBecause !== null) return <KeptLane key={setting} kind={kind} because={kind.keptBecause} curve={curve} viewport={viewport} gutter={gutter} meter={project} />;
          const picture = lanePicture(setting, curve, { dragged, groupDrag, bending, drawing }, chosenIn(setting));
          const marks = laneMarks(kind, PLOT_HEIGHT);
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
              <MarkLabels marks={marks} gutter={gutter} />
              {viewport && (
                <LanePlot viewport={viewport} gutter={gutter}>
                  <MarkLines marks={marks} width={viewport.width} />
                  {picture.curve.length === 0 && <SettingNow y={nowLineY(kind, curveOf(setting).own, PLOT_HEIGHT)} width={viewport.width} hint={emptyLaneHint(kind, curveOf(setting).own)} />}
                  <LaneLine curve={picture.curve} viewport={viewport} kind={kind} />
                  {lanePoints(picture.curve).map((point) => {
                    const dot = dotAt(point, viewport, kind, PLOT_HEIGHT);
                    return (
                      <div
                        key={`${point.tick}-${point.which}`}
                        role="button"
                        tabIndex={0}
                        aria-label={pointWords(point, kind, project)}
                        data-setting={setting}
                        data-tick={point.tick}
                        data-which={point.which}
                        data-selected={isSelected(picture.chosen, point)}
                        className="automation-lane-point"
                        onMouseDown={(event) => pressPoint(setting, point, event)}
                        onKeyDown={(event) => keyOnPoint(setting, point, event)}
                        onDoubleClick={(event) => doubleClickPoint(setting, aimedAt(setting, point, event))}
                        onContextMenu={(event) => {
                          event.preventDefault();
                          openMenu(setting, aimedAt(setting, point, event), { x: event.clientX, y: event.clientY });
                        }}
                        onFocus={() => {
                          choose(setting, point);
                          restOn(setting, point);
                        }}
                        onBlur={() => setRested(null)}
                        onMouseEnter={(event) => restOn(setting, aimedAt(setting, point, event))}
                        onMouseMove={(event) => restOn(setting, aimedAt(setting, point, event))}
                        onMouseLeave={() => setRested(null)}
                        style={dotBox(dot)}
                      />
                    );
                  })}
                  <LaneReadouts picture={picture} rested={restedIn(setting, picture.curve)} viewport={viewport} kind={kind} meter={project} />
                  {boxDrawn?.setting === setting && <ChoosingBox box={boxDrawn.box} />}
                </LanePlot>
              )}
              <LaneHead kind={kind} gutter={gutter}>
                {curve.length > 0 && (
                  <button
                    type="button"
                    className="automation-lane-clear"
                    aria-label={`Clear the ${kind.inWords} curve`}
                    onMouseDown={(event) => event.stopPropagation()}
                    onClick={() => send(setting, { type: "clear" })}
                  >
                    Clear
                  </button>
                )}
              </LaneHead>
            </div>
          );
        })}
      {asked && askedPoint && (
        <AskedAboutPoint
          asked={asked}
          kind={kindIn(asked.setting)}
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

interface LaneReadoutsProps {
  picture: LanePicture;
  rested: LanePoint | null;
  viewport: TimeAxis;
  kind: LaneKind;
  meter: Meter;
}

function LaneReadouts({ picture, rested, viewport, kind, meter }: LaneReadoutsProps) {
  const { replaced, dragged, grabbed, bent, drawnAt } = picture;
  const at = (point: CurvePoint) => dotAt(point, viewport, kind, PLOT_HEIGHT);
  const words = (point: CurvePoint) => readoutWords(point, kind, meter);
  const beside = (point: CurvePoint) => ({ at: at(point), width: viewport.width });
  return (
    <>
      {replaced && <ReplacedDot point={replaced} at={at(replaced)} words={pointWords(replaced, kind, meter)} />}
      {dragged && <PointReadout label="Dragged point" {...beside(dragged)} words={words(dragged)} />}
      {grabbed && <PointReadout label="Dragged point" {...beside(grabbed)} words={words(grabbed)} />}
      {bent && <PointReadout label="Bent ramp" {...beside(bent.ramp)} words={rampWords(bent.ramp, bent.bend, kind, meter)} />}
      {drawnAt && <PointReadout label="Drawn point" {...beside(drawnAt)} words={words(drawnAt)} />}
      {rested && !gestureUnderWay(picture) && <PointReadout {...beside(rested)} words={words(rested)} />}
    </>
  );
}

interface AskedAboutPointProps {
  asked: PointAsked;
  kind: LaneKind;
  point: LanePoint;
  meter: Meter;
  deleting: string;
  refusal: string | null;
  onDelete(): void;
  onAskValue(): void;
  onSet(typed: TypedPoint): void;
  onClose(): void;
}

function AskedAboutPoint({ asked, kind, point, meter, deleting, refusal, onDelete, onAskValue, onSet, onClose }: AskedAboutPointProps) {
  if (asked.asking === "menu") return <PointMenu at={asked.at} words={pointWords(point, kind, meter)} deleting={deleting} onDelete={onDelete} onSetValue={onAskValue} onClose={onClose} />;
  return <SetPointValue at={asked.at} name={settingPointWords(point, kind, meter)} start={typedPointOf(point, kind, meter)} refusal={refusal} onSet={onSet} onClose={onClose} />;
}
