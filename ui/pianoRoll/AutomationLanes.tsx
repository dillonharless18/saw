import { useEffect, useRef, useState } from "react";

import { curveValueAt, type Curve } from "../automation";
import {
  LANES,
  LANE_SETTINGS,
  automatedOf,
  curveLine,
  laneOf,
  laneTick,
  lanesToggled,
  pointAdded,
  pointMoved,
  pointNudged,
  pointWords,
  valueAtY,
  withPointAt,
  yOfValue,
  type LaneKind,
  type LaneSetting,
} from "../automationLane";
import type { CurveEdit, CurvePoint, EditCommand, ProjectView, Tick, TrackId } from "../bridge";
import { gridPoint, tickToX, type TimeAxis } from "./geometry";
import { DRAG_START_PX } from "./pointerDrag";

export const LANE_HEIGHT = 48;
const POINT_SIZE = 9;

type LaneProject = Pick<ProjectView, "tracks" | "masterVolume" | "masterVolumeCurve" | "ticksPerBar" | "ticksPerBeat" | "lengthTicks">;

export interface AutomationLanesProps {
  project: LaneProject;
  trackId: TrackId | null;
  shown: readonly LaneSetting[];
  onShown(shown: readonly LaneSetting[]): void;
  viewport: TimeAxis | null;
  gutter: number;
  grid: number;
  playheadTick: Tick;
  onEdit(command: EditCommand): void;
}

interface PointHeld {
  setting: LaneSetting;
  tick: Tick;
}

interface PointDragged extends PointHeld {
  to: CurvePoint;
}

const settingsFor = (trackId: TrackId | null) => (trackId === null ? LANE_SETTINGS.filter((setting) => setting === "masterVolume") : LANE_SETTINGS);

export function AutomationLanes({ project, trackId, shown, onShown, viewport, gutter, grid, playheadTick, onEdit }: AutomationLanesProps) {
  const [selected, setSelected] = useState<PointHeld | null>(null);
  const [dragged, setDragged] = useState<PointDragged | null>(null);
  const focusWanted = useRef(false);
  const lanesRef = useRef<HTMLDivElement>(null);
  const stopDrag = useRef<() => void>(() => {});
  useEffect(() => () => stopDrag.current(), []);
  const latest = useRef({ viewport, grid, project });
  latest.current = { viewport, grid, project };

  useEffect(() => {
    if (!focusWanted.current || !selected) return;
    const point = lanesRef.current?.querySelector<HTMLElement>(`[data-setting="${selected.setting}"][data-tick="${selected.tick}"]`);
    if (point) {
      focusWanted.current = false;
      point.focus();
    }
  });

  const settings = settingsFor(trackId);
  const curveOf = (setting: LaneSetting) => laneOf(project, trackId ?? -1, setting);

  function send(setting: LaneSetting, edit: CurveEdit | null, then: PointHeld | null = null) {
    if (!edit) return;
    onEdit({ type: "editCurve", of: automatedOf(setting, trackId ?? -1), edit });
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
    if (at) send(setting, pointAdded(curveOf(setting).curve, at.tick, at.value), { setting, tick: at.tick });
  }

  function pressPoint(setting: LaneSetting, point: CurvePoint, event: React.MouseEvent<HTMLDivElement>) {
    if (event.button !== 0) return;
    event.preventDefault();
    event.stopPropagation();
    event.currentTarget.focus();
    setSelected({ setting, tick: point.tick });
    const row = event.currentTarget.closest("[data-lane]");
    if (row) followDrag(row, setting, point, event.clientX, event.clientY);
  }

  function followDrag(row: Element, setting: LaneSetting, point: CurvePoint, originX: number, originY: number) {
    stopDrag.current();
    let moving = false;
    const movedFar = (pointer: MouseEvent) => (moving ||= Math.hypot(pointer.clientX - originX, pointer.clientY - originY) >= DRAG_START_PX);
    function onMove(pointer: MouseEvent) {
      const to = movedFar(pointer) && pressedAt(row, pointer, LANES[setting]);
      if (to) setDragged({ setting, tick: point.tick, to });
    }
    function onUp(pointer: MouseEvent) {
      if (pointer.button !== 0) return;
      stopDrag.current();
      const to = movedFar(pointer) && pressedAt(row, pointer, LANES[setting]);
      if (to) send(setting, pointMoved(curveOf(setting).curve, point.tick, to.tick, to.value), { setting, tick: to.tick });
    }
    function onKey(event: KeyboardEvent) {
      if (event.key !== "Escape") return;
      event.stopPropagation();
      stopDrag.current();
    }
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    window.addEventListener("keydown", onKey, true);
    stopDrag.current = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
      window.removeEventListener("keydown", onKey, true);
      setDragged(null);
      stopDrag.current = () => {};
    };
  }

  function keyOnPoint(setting: LaneSetting, point: CurvePoint, event: React.KeyboardEvent<HTMLDivElement>) {
    const { curve } = curveOf(setting);
    const edit = pointNudged(curve, point, { key: event.key, shift: event.shiftKey }, { grid, kind: LANES[setting], lengthTicks: project.lengthTicks });
    if (!edit && !event.key.startsWith("Arrow")) return;
    event.preventDefault();
    event.stopPropagation();
    send(setting, edit, edit?.type === "move" ? { setting, tick: edit.tick } : null);
  }

  function keyOnLane(setting: LaneSetting, event: React.KeyboardEvent<HTMLDivElement>) {
    if (event.target !== event.currentTarget || event.key !== "Enter") return;
    event.preventDefault();
    event.stopPropagation();
    const { curve, own } = curveOf(setting);
    const tick = Math.round(Math.min(playheadTick, project.lengthTicks));
    send(setting, pointAdded(curve, tick, curveValueAt(curve, tick) ?? own), { setting, tick });
  }

  const shownCurve = (setting: LaneSetting, curve: Curve) =>
    dragged?.setting === setting ? withPointAt(curve, dragged.tick, dragged.to) : curve;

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
                  {drawn.map((point) => (
                    <div
                      key={point.tick}
                      role="button"
                      tabIndex={0}
                      aria-label={pointWords(point, kind, project)}
                      data-setting={setting}
                      data-tick={point.tick}
                      data-selected={selected?.setting === setting && selected.tick === point.tick}
                      className="automation-lane-point"
                      onMouseDown={(event) => pressPoint(setting, point, event)}
                      onKeyDown={(event) => keyOnPoint(setting, point, event)}
                      onFocus={() => setSelected({ setting, tick: point.tick })}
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
    </div>
  );
}
