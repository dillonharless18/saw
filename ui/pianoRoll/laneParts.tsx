import { laneLine, type LaneKind, type LinePoint } from "../automationLane";
import type { Curve } from "../automation";
import type { TimeAxis } from "./geometry";

export const LANE_HEIGHT = 48;
export const POINT_SIZE = 9;

export const dotBox = (at: LinePoint) => ({ position: "absolute" as const, width: POINT_SIZE, height: POINT_SIZE, left: at.x - POINT_SIZE / 2, top: at.y - POINT_SIZE / 2 });

interface LaneLineProps {
  curve: Curve;
  viewport: TimeAxis;
  kind: LaneKind;
}

export function LaneLine({ curve, viewport, kind }: LaneLineProps) {
  return (
    <svg width={viewport.width} height={LANE_HEIGHT} style={{ position: "absolute", inset: 0, pointerEvents: "none" }}>
      <polyline
        className="automation-lane-curve"
        fill="none"
        points={laneLine(curve, viewport, kind, LANE_HEIGHT)
          .map(({ x, y }) => `${x},${y}`)
          .join(" ")}
      />
    </svg>
  );
}

interface LaneNameProps {
  kind: LaneKind;
  gutter: number;
}

export function LaneName({ kind, gutter }: LaneNameProps) {
  return (
    <div className="automation-lane-name" style={{ position: "absolute", left: 0, top: 0, width: gutter }}>
      {kind.name}
    </div>
  );
}
