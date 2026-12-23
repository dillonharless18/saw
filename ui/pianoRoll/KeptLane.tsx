import { dotAt, lanePoints, pointWords, type LaneKind } from "../automationLane";
import type { Curve } from "../automation";
import type { TimeAxis } from "./geometry";
import { LANE_HEIGHT, LaneLine, LaneName, dotBox } from "./laneParts";
import type { Meter } from "./noteText";

interface KeptLaneProps {
  kind: LaneKind;
  because: string;
  curve: Curve;
  viewport: TimeAxis | null;
  gutter: number;
  meter: Meter;
}

export function KeptLane({ kind, because, curve, viewport, gutter, meter }: KeptLaneProps) {
  return (
    <div data-lane={kind.setting} data-kept="true" role="group" aria-label={`${kind.name} lane`} aria-disabled="true" title={because} className="automation-lane is-kept" style={{ position: "relative", height: LANE_HEIGHT }}>
      <LaneName kind={kind} gutter={gutter} />
      {viewport && (
        <div className="automation-lane-area" style={{ position: "absolute", top: 0, bottom: 0, left: gutter, width: viewport.width }}>
          <LaneLine curve={curve} viewport={viewport} kind={kind} />
          {lanePoints(curve).map((point) => (
            <div
              key={`${point.tick}-${point.which}`}
              role="img"
              aria-label={pointWords(point, kind, meter)}
              className="automation-lane-point"
              style={{ ...dotBox(dotAt(point, viewport, kind, LANE_HEIGHT)), pointerEvents: "none" }}
            />
          ))}
        </div>
      )}
      <p role="note" className="automation-lane-kept small" style={{ position: "absolute", left: gutter, top: 0, margin: 0, pointerEvents: "none" }}>
        {because}
      </p>
    </div>
  );
}
