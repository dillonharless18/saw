import type { ReactNode } from "react";

import { hintTop, laneLine, readoutSide, wholeLabel, yOfValue, type LaneKind, type LaneMark, type LinePoint } from "../automationLane";
import type { Curve } from "../automation";
import { clamp } from "./extent";
import { gridPoint, type TimeAxis } from "./geometry";

export const LANE_HEAD = 20;
export const PLOT_HEIGHT = 48;
export const LANE_FOOT = 10;
export const LANE_HEIGHT = LANE_HEAD + PLOT_HEIGHT + LANE_FOOT;
export const POINT_SIZE = 9;
export const GRAB_SIZE = 24;

const HINT_HEIGHT = 14;
const HINT_INSET = 8;

export const dotBox = (at: LinePoint) => ({ position: "absolute" as const, width: GRAB_SIZE, height: GRAB_SIZE, left: at.x - GRAB_SIZE / 2, top: at.y - GRAB_SIZE / 2 });

export interface Spot {
  clientX: number;
  clientY: number;
}

export function spotInPlot(row: Element, pointer: Spot, gutter: number): LinePoint {
  const plot = row.querySelector(".automation-lane-plot") ?? row;
  return { x: gridPoint(pointer, row, gutter).x, y: pointer.clientY - plot.getBoundingClientRect().top };
}

interface LaneRowBoxProps {
  viewport: TimeAxis;
  gutter: number;
  children: ReactNode;
}

export function LanePlot({ viewport, gutter, children }: LaneRowBoxProps) {
  return (
    <div className="automation-lane-area" style={{ position: "absolute", top: 0, bottom: 0, left: gutter, width: viewport.width }}>
      <div className="automation-lane-plot" style={{ position: "absolute", top: LANE_HEAD, left: 0, width: viewport.width, height: PLOT_HEIGHT }}>
        {children}
      </div>
    </div>
  );
}

interface LaneLineProps {
  curve: Curve;
  viewport: TimeAxis;
  kind: LaneKind;
}

export function LaneLine({ curve, viewport, kind }: LaneLineProps) {
  return (
    <svg width={viewport.width} height={PLOT_HEIGHT} style={{ position: "absolute", inset: 0, pointerEvents: "none" }}>
      <polyline
        className="automation-lane-curve"
        fill="none"
        points={laneLine(curve, viewport, kind, PLOT_HEIGHT)
          .map(({ x, y }) => `${x},${y}`)
          .join(" ")}
      />
    </svg>
  );
}

interface MarkLinesProps {
  marks: readonly LaneMark[];
  width: number;
}

export function MarkLines({ marks, width }: MarkLinesProps) {
  return (
    <svg width={width} height={PLOT_HEIGHT} aria-hidden="true" style={{ position: "absolute", inset: 0, pointerEvents: "none" }}>
      {marks.map((mark) => (
        <line key={mark.y} className="automation-lane-mark" x1={0} x2={width} y1={mark.y} y2={mark.y} />
      ))}
    </svg>
  );
}

interface MarkLabelsProps {
  marks: readonly LaneMark[];
  gutter: number;
}

export function MarkLabels({ marks, gutter }: MarkLabelsProps) {
  return (
    <>
      {marks.map(
        (mark) =>
          mark.words !== null && (
            <span
              key={mark.y}
              className="automation-lane-mark-label"
              data-wraps={mark.wraps}
              title={mark.words}
              style={{ position: "absolute", left: 0, width: gutter, top: LANE_HEAD + mark.y }}
            >
              {mark.words}
            </span>
          ),
      )}
    </>
  );
}

interface SettingNowProps {
  kind: LaneKind;
  own: number;
  width: number;
  hint: string;
}

export function SettingNow({ kind, own, width, hint }: SettingNowProps) {
  const y = clamp(yOfValue(own, kind, PLOT_HEIGHT), 0, PLOT_HEIGHT);
  return (
    <>
      <svg width={width} height={PLOT_HEIGHT} aria-hidden="true" style={{ position: "absolute", inset: 0, pointerEvents: "none" }}>
        <line className="automation-lane-now" x1={0} x2={width} y1={y} y2={y} />
      </svg>
      <p className="automation-lane-hint" style={{ position: "absolute", left: HINT_INSET, top: hintTop(y, HINT_HEIGHT), height: HINT_HEIGHT, lineHeight: `${HINT_HEIGHT}px`, margin: 0 }}>
        {hint}
      </p>
    </>
  );
}

interface LaneHeadProps {
  kind: LaneKind;
  gutter: number;
  children?: ReactNode;
}

export function LaneHead({ kind, gutter, children }: LaneHeadProps) {
  return (
    <div className="automation-lane-head" style={{ position: "absolute", left: gutter, right: 0, top: 0, height: LANE_HEAD }}>
      <span className="automation-lane-name" title={wholeLabel(kind)}>
        <span className="automation-lane-label">{kind.label}</span>
        {kind.of !== "" && <span className="automation-lane-of">{kind.of}</span>}
      </span>
      {children}
    </div>
  );
}

interface PointReadoutProps {
  at: LinePoint;
  width: number;
  words: string;
  label?: string;
}

const besidePoint = (at: LinePoint, width: number) => (readoutSide(at.x, width) === "right" ? { left: at.x + POINT_SIZE } : { right: width - at.x + POINT_SIZE });

export function PointReadout({ at, width, words, label }: PointReadoutProps) {
  return (
    <div
      role={label === undefined ? undefined : "status"}
      aria-label={label}
      aria-hidden={label === undefined ? true : undefined}
      className="automation-lane-readout small"
      style={{ position: "absolute", ...besidePoint(at, width), top: Math.max(0, at.y - POINT_SIZE), pointerEvents: "none", whiteSpace: "nowrap" }}
    >
      {words}
    </div>
  );
}
