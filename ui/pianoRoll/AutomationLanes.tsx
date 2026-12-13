import { useEffect, useRef, useState } from "react";

import type { Curve } from "../automation";
import {
  LANES,
  addedAs,
  automatedOf,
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
  pointWords,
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
import type { CurvePoint, EditCommand, ProjectView, Tick, TrackId } from "../bridge";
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

interface PointAsked extends PointHeld {
  at: MenuAt;
  asking: "menu" | "value";
}

const opensMenu = (event: React.KeyboardEvent) => event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey);

const FIRST_PRESS_OF_A_SERIES = 1;

const heldAt = (setting: LaneSetting, { tick, which }: PointId): PointHeld => ({ setting, tick, which });

const isHeld = (held: PointHeld | null, setting: LaneSetting, point: PointId) =>
  held?.setting === setting && held.tick === point.tick && held.which === point.which;

export function AutomationLanes({ project, trackId, shown, onShown, viewport, gutter, grid, playheadTick, onEdit }: AutomationLanesProps) {
  const [selected, setSelected] = useState<PointHeld | null>(null);
  const [dragged, setDragged] = useState<PointDragged | null>(null);
  const [refusal, setRefusal] = useState<string | null>(null);
  const [asked, setAsked] = useState<PointAsked | null>(null);
  const [valueRefusal, setValueRefusal] = useState<string | null>(null);
  const firstPress = useRef<PointHeld | null>(null);
  const focusWanted = useRef(false);
  const lanesRef = useRef<HTMLDivElement>(null);
  const followPointer = usePointerDrag();
  const latest = useRef({ viewport, grid, project });
  latest.current = { viewport, grid, project };

  useEffect(() => {
    if (!focusWanted.current || !selected) return;
    const point = lanesRef.current?.querySelector<HTMLElement>(`[data-setting="${selected.setting}"][data-tick="${selected.tick}"][data-which="${selected.which}"]`);
    if (point) {
      focusWanted.current = false;
      point.focus();
    }
  });

  const settings = lanesFor(trackId);
  const curveOf = (setting: LaneSetting) => laneOf(project, trackId, setting);
  const askedPoint = asked ? pointNamed(curveOf(asked.setting).curve, asked) : undefined;

  useEffect(() => {
    if (asked && !askedPoint) setAsked(null);
  }, [asked, askedPoint]);

  function send(setting: LaneSetting, edit: LaneEdit | null, then: PointHeld | null = null) {
    const of = automatedOf(setting, trackId);
    if (!edit || !of) return;
    if (edit.type === "refused") return setRefusal(edit.words);
    setRefusal(null);
    onEdit({ type: "editCurve", of, edit });
    if (then) {
      focusWanted.current = true;
      setSelected(then);
    }
  }

  function pressedAt(row: Element, pointer: { clientX: number; clientY: number; altKey: boolean }, kind: LaneKind): CurvePoint | null {
    const { viewport, grid, project } = latest.current;
    if (!viewport) return null;
    const { x, y } = gridPoint(pointer, row, gutter);
    return { tick: laneTick(x, viewport, grid, pointer.altKey, project.lengthTicks), value: valueAtY(y, kind, LANE_HEIGHT) };
  }

  function pressLane(setting: LaneSetting, event: React.MouseEvent<HTMLDivElement>) {
    if (event.button !== 0 || event.target !== event.currentTarget.querySelector(".automation-lane-area")) return;
    const secondPressAfterAPoint = event.detail > FIRST_PRESS_OF_A_SERIES && firstPress.current !== null;
    firstPress.current = null;
    if (secondPressAfterAPoint) return;
    event.preventDefault();
    addPointAt(event.currentTarget, setting, event);
  }

  function addPointAt(row: Element, setting: LaneSetting, pointer: { clientX: number; clientY: number; altKey: boolean }) {
    const at = pressedAt(row, pointer, LANES[setting]);
    if (at) sendAndFollow(setting, pointAdded(curveOf(setting).curve, at.tick, at.value, project));
  }

  function sendAndFollow(setting: LaneSetting, edit: LaneEdit | null) {
    if (edit?.type === "add") return send(setting, edit, { setting, ...addedAs(curveOf(setting).curve, edit.tick) });
    if (edit?.type !== "move") return send(setting, edit);
    const as = movedAs(curveOf(setting).curve, { tick: edit.fromTick, which: edit.fromWhich }, edit.tick);
    send(setting, edit, { setting, ...as });
  }

  const choose = (setting: LaneSetting, point: LanePoint) => setSelected(heldAt(setting, point));

  function pressPoint(setting: LaneSetting, point: LanePoint, event: React.MouseEvent<HTMLDivElement>) {
    if (event.button !== 0 || event.ctrlKey) return;
    event.preventDefault();
    event.stopPropagation();
    event.currentTarget.focus();
    choose(setting, point);
    if (event.detail <= FIRST_PRESS_OF_A_SERIES) firstPress.current = heldAt(setting, point);
    const row = event.currentTarget.closest("[data-lane]");
    if (row) followDrag(row, setting, point, event.clientX, event.clientY, event.altKey);
  }

  function doubleClickPoint(setting: LaneSetting, point: LanePoint) {
    if (isHeld(firstPress.current, setting, point)) send(setting, pointDeleted(point));
    firstPress.current = null;
  }

  function openMenu(setting: LaneSetting, point: LanePoint, at: MenuAt) {
    setValueRefusal(null);
    setAsked({ ...heldAt(setting, point), at, asking: "menu" });
  }

  function closeAsked(backToThePoint: boolean) {
    if (asked && backToThePoint) {
      focusWanted.current = true;
      setSelected(heldAt(asked.setting, asked));
    }
    setAsked(null);
  }

  function deleteAsked() {
    if (asked) send(asked.setting, pointDeleted(asked));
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

  function draggedTo(row: Element, setting: LaneSetting, from: PointId, pointer: MouseEvent): Dragging | null {
    const { viewport, grid, project } = latest.current;
    if (!viewport) return null;
    const view = { axis: viewport, kind: LANES[setting], height: LANE_HEIGHT, grid, free: pointer.altKey, lengthTicks: project.lengthTicks, dotSize: POINT_SIZE };
    return pointDragged(curveOf(setting).curve, from, gridPoint(pointer, row, gutter), view);
  }

  function followDrag(row: Element, setting: LaneSetting, point: LanePoint, originX: number, originY: number, optionHeld: boolean) {
    const from = { tick: point.tick, which: point.which };
    followPointer(anyWayFrom(originX, originY), {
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
        if (optionHeld) send(setting, pointDeleted(from));
      },
      onEnd: () => setDragged(null),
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
    const edit = pointNudged(curve, point, { key: event.key, shift: event.shiftKey }, { grid, kind: LANES[setting], lengthTicks: project.lengthTicks, meter: project });
    if (!edit && !event.key.startsWith("Arrow")) return;
    event.preventDefault();
    event.stopPropagation();
    sendAndFollow(setting, edit);
  }

  function keyOnLane(setting: LaneSetting, event: React.KeyboardEvent<HTMLDivElement>) {
    if (event.target !== event.currentTarget || event.key !== "Enter") return;
    event.preventDefault();
    event.stopPropagation();
    sendAndFollow(setting, pointAtPlayhead(curveOf(setting), playheadTick, project.lengthTicks, project));
  }

  const previewOf = (setting: LaneSetting, curve: Curve): DragPreview | null =>
    dragged?.setting === setting ? dragPreview(curve, dragged, dragged.dragging) : null;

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
      </div>
      {settings
        .filter((setting) => shown.includes(setting))
        .map((setting) => {
          const kind = LANES[setting];
          const { curve } = curveOf(setting);
          const preview = previewOf(setting, curve);
          const drawn = preview?.curve ?? curve;
          return (
            <div
              key={setting}
              data-lane={setting}
              role="group"
              aria-label={`${kind.name} lane`}
              title={`${kind.name} lane: click to add a point, drag one to move it up to its neighbours (hold Option not to snap; dropped onto a neighbour, it replaces it). To delete a point, double-click it, Option-click it, right-click it for Delete point (or Set value… to type it), or press Delete on the chosen one. Enter adds one at the playhead.`}
              tabIndex={0}
              className="automation-lane"
              onMouseDown={(event) => pressLane(setting, event)}
              onKeyDown={(event) => keyOnLane(setting, event)}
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
                        data-selected={isHeld(selected, setting, point)}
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
      {asked && askedPoint && <AskedAboutPoint asked={asked} point={askedPoint} meter={project} refusal={valueRefusal} onDelete={deleteAsked} onAskValue={() => setAsked({ ...asked, asking: "value" })} onSet={setAskedValue} onClose={() => closeAsked(true)} />}
      {refusal && (
        <p role="status" aria-label="Automation lane refused" className="automation-lane-refusal small" style={{ margin: 0, paddingLeft: gutter }}>
          {refusal}
        </p>
      )}
    </div>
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

function DragReadout({ at, words }: { at: LinePoint; words: string }) {
  return (
    <div
      role="status"
      aria-label="Dragged point"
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
  refusal: string | null;
  onDelete(): void;
  onAskValue(): void;
  onSet(typed: TypedPoint): void;
  onClose(): void;
}

function AskedAboutPoint({ asked, point, meter, refusal, onDelete, onAskValue, onSet, onClose }: AskedAboutPointProps) {
  const kind = LANES[asked.setting];
  if (asked.asking === "menu") return <PointMenu at={asked.at} words={pointWords(point, kind, meter)} onDelete={onDelete} onSetValue={onAskValue} onClose={onClose} />;
  return <SetPointValue at={asked.at} name={settingPointWords(point, kind, meter)} start={typedPointOf(point, kind, meter)} refusal={refusal} onSet={onSet} onClose={onClose} />;
}
