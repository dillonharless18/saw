import type { Dragging, LaneSetting, PointId } from "../automationLane";
import type { CurvePoint } from "../bridge";
import type { Selection, Shift } from "../laneSelection";

export interface PointHeld extends PointId {
  setting: LaneSetting;
}

export interface PointDragged extends PointHeld {
  dragging: Dragging;
}

export interface GroupDragged extends PointHeld {
  points: Selection;
  by: Shift;
}

export interface RampBent extends PointHeld {
  bend: number;
}

export interface Drawing {
  setting: LaneSetting;
  points: CurvePoint[];
  at: CurvePoint;
}
