import { memo, useRef, useState } from "react";

import { noteKeys, type NoteRef, type NoteView, type VelocityNote } from "../bridge";
import { withinThePlot, type LaneMark } from "../automationLane";
import type { Point, TimeAxis } from "./geometry";
import { LANE_HEAD, LANE_HEIGHT, LanePlot, MarkLabels, MarkLines, PLOT_HEIGHT, POINT_SIZE, PointReadout, spotInPlot } from "./laneParts";
import { anyWayFrom, usePointerDrag } from "./pointerDrag";
import { NO_STROKE, barTop, lanePaths, spotsOf, stroked, strokeSent, velocityAtY, velocityBars, type BarPaths, type Stroke } from "./velocityStrokes";
import { MAX_VELOCITY, MIN_VELOCITY } from "./editing";

const MIDDLE_VELOCITY = 64;
const PLOT_EDGE_REACH = POINT_SIZE / 2;

const VELOCITY_MARKS: readonly LaneMark[] = [MAX_VELOCITY, MIDDLE_VELOCITY, MIN_VELOCITY].map((velocity) => ({ y: barTop(velocity, PLOT_HEIGHT), words: String(velocity), wraps: false }));

const LANE_TITLE =
  "Velocity lane: a bar for each note, as tall as its velocity. Drag a bar up or down to set its velocity, or drag across several to set each one you pass. Where notes start together, a drag sets the chosen ones of them, or all of them when none is chosen. Escape lets go without a change.";

interface Stroking {
  stroke: Stroke;
  at: Point;
}

export interface VelocityLaneProps {
  notes: readonly NoteView[];
  selection: readonly NoteRef[];
  viewport: TimeAxis | null;
  gutter: number;
  onSet(notes: VelocityNote[]): void;
}

export function VelocityLane({ notes, selection, viewport, gutter, onSet }: VelocityLaneProps) {
  const [stroking, setStroking] = useState<Stroking | null>(null);
  const followPointer = usePointerDrag();
  const latest = useRef({ notes, selection, viewport, onSet });
  latest.current = { notes, selection, viewport, onSet };

  function press(event: React.MouseEvent<HTMLDivElement>) {
    const row = event.currentTarget;
    const { notes, selection, viewport } = latest.current;
    if (event.button !== 0 || !viewport) return;
    const pressed = spotInPlot(row, event, gutter);
    if (pressed.x < 0 || !withinThePlot(pressed.y, PLOT_HEIGHT, PLOT_EDGE_REACH)) return;
    event.preventDefault();
    const spots = spotsOf(notes);
    const chosenKeys = noteKeys(selection);
    let last = pressed;
    let stroke = stroked(NO_STROKE, spots, chosenKeys, pressed, pressed, viewport, PLOT_HEIGHT);
    const strokeTo = (pointer: MouseEvent) => {
      const at = spotInPlot(row, pointer, gutter);
      stroke = stroked(stroke, spots, chosenKeys, last, at, latest.current.viewport ?? viewport, PLOT_HEIGHT);
      last = at;
    };
    const send = () => {
      const changed = strokeSent(notes, stroke);
      if (changed) latest.current.onSet(changed);
    };
    setStroking({ stroke, at: pressed });
    followPointer(anyWayFrom(event.clientX, event.clientY), {
      onDrag(pointer) {
        strokeTo(pointer);
        setStroking({ stroke, at: last });
      },
      onDrop(pointer) {
        strokeTo(pointer);
        send();
      },
      onStill: send,
      onEnd: () => setStroking(null),
    });
  }

  return (
    <div role="group" aria-label="Velocity lane" title={LANE_TITLE} className="automation-lane velocity-lane" onMouseDown={press} style={{ position: "relative", height: LANE_HEIGHT }}>
      <MarkLabels marks={VELOCITY_MARKS} gutter={gutter} />
      {viewport && (
        <LanePlot viewport={viewport} gutter={gutter}>
          <MarkLines marks={VELOCITY_MARKS} width={viewport.width} />
          <VelocityBars notes={notes} selection={selection} stroke={stroking?.stroke ?? NO_STROKE} startTick={viewport.startTick} endTick={viewport.endTick} width={viewport.width} />
          {stroking && <PointReadout label="Velocity being set" at={readoutSpot(stroking.at)} width={viewport.width} words={`Velocity ${velocityAtY(stroking.at.y, PLOT_HEIGHT)}`} />}
        </LanePlot>
      )}
      <div className="automation-lane-head" style={{ position: "absolute", left: gutter, right: 0, top: 0, height: LANE_HEAD }}>
        <span className="automation-lane-name">
          <span className="automation-lane-label">Velocity</span>
        </span>
      </div>
    </div>
  );
}

interface VelocityBarsProps extends TimeAxis {
  notes: readonly NoteView[];
  selection: readonly NoteRef[];
  stroke: Stroke;
}

const VelocityBars = memo(function VelocityBars({ notes, selection, stroke, ...axis }: VelocityBarsProps) {
  const { plain, chosen } = lanePaths(velocityBars(notes, selection, stroke, axis, PLOT_HEIGHT), PLOT_HEIGHT);
  return (
    <svg width={axis.width} height={PLOT_HEIGHT} aria-hidden="true" style={{ position: "absolute", inset: 0, pointerEvents: "none" }}>
      <Bars paths={plain} chosen={false} />
      <Bars paths={chosen} chosen />
    </svg>
  );
});

function Bars({ paths, chosen }: { paths: BarPaths; chosen: boolean }) {
  return (
    <>
      <path className="velocity-lane-stem" data-chosen={chosen} d={paths.stems} />
      <path className="velocity-lane-cap" data-chosen={chosen} d={paths.caps} />
    </>
  );
}

const readoutSpot = ({ x, y }: Point): Point => ({ x, y: Math.min(PLOT_HEIGHT, Math.max(0, y)) });

export function VelocitySwitch({ on, onFlip }: { on: boolean; onFlip(): void }) {
  return (
    <button type="button" aria-pressed={on} className="track-switch lane-switch" title={`${on ? "Hide" : "Show"} the velocity lane`} onClick={onFlip}>
      Velocity
    </button>
  );
}
