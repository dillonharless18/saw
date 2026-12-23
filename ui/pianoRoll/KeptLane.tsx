import { dotAt, lanePoints, pointWords, type LaneKind } from "../automationLane";
import type { Curve } from "../automation";
import type { TimeAxis } from "./geometry";
import { LANE_HEIGHT, LaneHead, LaneLine, LanePlot, PLOT_HEIGHT, dotBox } from "./laneParts";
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
      {viewport && (
        <LanePlot viewport={viewport} gutter={gutter}>
          <LaneLine curve={curve} viewport={viewport} kind={kind} />
          {lanePoints(curve).map((point) => (
            <div
              key={`${point.tick}-${point.which}`}
              role="img"
              aria-label={pointWords(point, kind, meter)}
              className="automation-lane-point"
              style={{ ...dotBox(dotAt(point, viewport, kind, PLOT_HEIGHT)), pointerEvents: "none" }}
            />
          ))}
        </LanePlot>
      )}
      <LaneHead kind={kind} gutter={gutter}>
        <p role="note" className="automation-lane-kept" title={because}>
          {because}
        </p>
      </LaneHead>
    </div>
  );
}
