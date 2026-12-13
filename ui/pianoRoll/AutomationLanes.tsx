import { useEffect, useRef, useState } from "react";

import type { Curve } from "../automation";
import {
  LANES,
  addedAs,
  automatedOf,
  curveLine,
  laneOf,
  laneTick,
  lanesFor,
  lanesToggled,
  lanePoints,
  movedAs,
  playheadPointTick,
  pointAtPlayhead,
  pointAdded,
  pointMoved,
  pointNudged,
  pointWords,
  twoAtOnceWords,
  valueAtY,
  withPointAt,
  yOfValue,
  type LaneKind,
  type LanePoint,
  type LaneProject,
  type LaneSetting,
  type PointId,
} from "../automationLane";
import type { CurveEdit, CurvePoint, EditCommand, ProjectView, Tick, TrackId } from "../bridge";
import { gridPoint, tickToX, type TimeAxis } from "./geometry";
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
  to: CurvePoint;
}

const isHeld = (held: PointHeld | null, setting: LaneSetting, point: PointId) =>
  held?.setting === setting && held.tick === point.tick && held.which === point.which;

export function AutomationLanes({ project, trackId, shown, onShown, viewport, gutter, grid, playheadTick, onEdit }: AutomationLanesProps) {
  const [selected, setSelected] = useState<PointHeld | null>(null);
  const [dragged, setDragged] = useState<PointDragged | null>(null);
  const [refusal, setRefusal] = useState<string | null>(null);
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

  function send(setting: LaneSetting, edit: CurveEdit | null, then: PointHeld | null = null) {
    const of = automatedOf(setting, trackId);
    if (!edit || !of) return;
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
    event.preventDefault();
    const at = pressedAt(event.currentTarget, event, LANES[setting]);
    if (at) add(setting, pointAdded(curveOf(setting).curve, at.tick, at.value), at.tick);
  }

  function add(setting: LaneSetting, edit: CurveEdit | null, tick: Tick) {
    const { curve } = curveOf(setting);
    if (!edit) return setRefusal(twoAtOnceWords(tick, project));
    send(setting, edit, { setting, ...addedAs(curve, tick) });
  }

  function moved(setting: LaneSetting, edit: CurveEdit | null) {
    if (edit?.type !== "move") return send(setting, edit);
    const as = movedAs(curveOf(setting).curve, { tick: edit.fromTick, which: edit.fromWhich }, edit.tick);
    send(setting, edit, { setting, ...as });
  }

  function pressPoint(setting: LaneSetting, point: LanePoint, event: React.MouseEvent<HTMLDivElement>) {
    if (event.button !== 0) return;
    event.preventDefault();
    event.stopPropagation();
    event.currentTarget.focus();
    setSelected({ setting, tick: point.tick, which: point.which });
    const row = event.currentTarget.closest("[data-lane]");
    if (row) followDrag(row, setting, point, event.clientX, event.clientY);
  }

  function followDrag(row: Element, setting: LaneSetting, point: LanePoint, originX: number, originY: number) {
    const from = { tick: point.tick, which: point.which };
    followPointer(anyWayFrom(originX, originY), {
      onDrag(pointer) {
        const to = pressedAt(row, pointer, LANES[setting]);
        if (to) setDragged({ setting, ...from, to });
      },
      onDrop(pointer) {
        const to = pressedAt(row, pointer, LANES[setting]);
        if (to) moved(setting, pointMoved(curveOf(setting).curve, from, to.tick, to.value));
      },
      onEnd: () => setDragged(null),
    });
  }

  function keyOnPoint(setting: LaneSetting, point: LanePoint, event: React.KeyboardEvent<HTMLDivElement>) {
    const { curve } = curveOf(setting);
    const edit = pointNudged(curve, point, { key: event.key, shift: event.shiftKey }, { grid, kind: LANES[setting], lengthTicks: project.lengthTicks });
    if (!edit && !event.key.startsWith("Arrow")) return;
    event.preventDefault();
    event.stopPropagation();
    moved(setting, edit);
  }

  function keyOnLane(setting: LaneSetting, event: React.KeyboardEvent<HTMLDivElement>) {
    if (event.target !== event.currentTarget || event.key !== "Enter") return;
    event.preventDefault();
    event.stopPropagation();
    add(setting, pointAtPlayhead(curveOf(setting), playheadTick, project.lengthTicks), playheadPointTick(playheadTick, project.lengthTicks));
  }

  const shownCurve = (setting: LaneSetting, curve: Curve) =>
    dragged?.setting === setting ? withPointAt(curve, dragged, dragged.to) : curve;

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
          const drawn = shownCurve(setting, curve);
          return (
            <div
              key={setting}
              data-lane={setting}
              role="group"
              aria-label={`${kind.name} lane`}
              title={`${kind.name} lane: click to add a point, drag one to move it (hold Option not to snap), Delete removes the chosen one. Enter adds one at the playhead.`}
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
                  {lanePoints(drawn).map((point) => (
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
                      onFocus={() => setSelected({ setting, tick: point.tick, which: point.which })}
                      style={{
                        position: "absolute",
                        width: POINT_SIZE,
                        height: POINT_SIZE,
                        left: tickToX(point.tick, viewport) - POINT_SIZE / 2,
                        top: yOfValue(point.value, kind, LANE_HEIGHT) - POINT_SIZE / 2,
                      }}
                    />
                  ))}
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
      {refusal && (
        <p role="status" aria-label="Automation lane refused" className="automation-lane-refusal small" style={{ margin: 0, paddingLeft: gutter }}>
          {refusal}
        </p>
      )}
    </div>
  );
}
