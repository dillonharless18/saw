import { dotAt, laneLine, lanePoints, pointWords, type LaneKind } from "../automationLane";
import type { Curve } from "../automation";
import type { TimeAxis } from "./geometry";
import type { Meter } from "./noteText";

interface KeptLaneProps {
  kind: LaneKind;
  kept: string;
  curve: Curve;
  viewport: TimeAxis | null;
  gutter: number;
  height: number;
  pointSize: number;
  meter: Meter;
}

export function KeptLane({ kind, kept, curve, viewport, gutter, height, pointSize, meter }: KeptLaneProps) {
  return (
    <div data-lane={kind.setting} data-kept="true" role="group" aria-label={`${kind.name} lane`} aria-disabled="true" title={kept} className="automation-lane is-kept" style={{ position: "relative", height }}>
      <div className="automation-lane-name" style={{ position: "absolute", left: 0, top: 0, width: gutter }}>
        {kind.name}
      </div>
      {viewport && (
        <div className="automation-lane-area" style={{ position: "absolute", top: 0, bottom: 0, left: gutter, width: viewport.width }}>
          <svg width={viewport.width} height={height} style={{ position: "absolute", inset: 0, pointerEvents: "none" }}>
            <polyline
              className="automation-lane-curve"
              fill="none"
              points={laneLine(curve, viewport, kind, height)
                .map(({ x, y }) => `${x},${y}`)
                .join(" ")}
            />
          </svg>
          {lanePoints(curve).map((point) => {
            const dot = dotAt(point, viewport, kind, height);
            return (
              <div
                key={`${point.tick}-${point.which}`}
                role="img"
                aria-label={pointWords(point, kind, meter)}
                className="automation-lane-point"
                style={{ position: "absolute", width: pointSize, height: pointSize, left: dot.x - pointSize / 2, top: dot.y - pointSize / 2, pointerEvents: "none" }}
              />
            );
          })}
        </div>
      )}
      <p role="note" className="automation-lane-kept small" style={{ position: "absolute", left: gutter, top: 0, margin: 0, pointerEvents: "none" }}>
        {kept}
      </p>
    </div>
  );
}
