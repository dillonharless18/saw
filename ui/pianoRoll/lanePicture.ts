import type { Curve } from "../automation";
import { bentPreview, dragPreview, pointNamed, type Dragging, type LanePoint, type LaneSetting, type PointId } from "../automationLane";
import type { CurvePoint } from "../bridge";
import { drawnOver } from "../laneDrawing";
import { followedTo, shifted, type Selection, type Shift } from "../laneSelection";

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

export interface Gestures {
  dragged: PointDragged | null;
  groupDrag: GroupDragged | null;
  bending: RampBent | null;
  drawing: Drawing | null;
}

export interface BentFrom {
  ramp: LanePoint;
  bend: number;
}

export interface LanePicture {
  curve: Curve;
  chosen: Selection;
  replaced: LanePoint | null;
  dragged: LanePoint | null;
  grabbed: LanePoint | null;
  bent: BentFrom | null;
  drawnAt: CurvePoint | null;
}

const inLane = <G extends { setting: LaneSetting }>(gesture: G | null, setting: LaneSetting): G | null =>
  gesture?.setting === setting ? gesture : null;

function grabbedIn(curve: Curve, drawn: Curve, groupDrag: GroupDragged): LanePoint | null {
  const to = followedTo(curve, groupDrag.points, groupDrag, groupDrag.by);
  return (to && pointNamed(drawn, to)) ?? null;
}

function bentFrom(bent: Curve, bending: RampBent): BentFrom | null {
  const ramp = pointNamed(bent, bending);
  return ramp ? { ramp, bend: bending.bend } : null;
}

export function lanePicture(setting: LaneSetting, curve: Curve, gestures: Gestures, chosen: Selection): LanePicture {
  const dragged = inLane(gestures.dragged, setting);
  const groupDrag = inLane(gestures.groupDrag, setting);
  const bending = inLane(gestures.bending, setting);
  const drawing = inLane(gestures.drawing, setting);
  const preview = dragged && dragPreview(curve, dragged, dragged.dragging);
  const group = groupDrag && shifted(curve, groupDrag.points, groupDrag.by);
  const bent = bending && bentPreview(curve, bending, bending.bend);
  const drawn = (drawing && drawnOver(curve, drawing.points)) ?? group?.curve ?? preview?.curve ?? bent ?? curve;
  return {
    curve: drawn,
    chosen: group?.moved ?? (preview ? [preview.dragged] : chosen),
    replaced: preview?.replaced ?? null,
    dragged: preview?.dragged ?? null,
    grabbed: groupDrag && grabbedIn(curve, drawn, groupDrag),
    bent: bending && bent && bentFrom(bent, bending),
    drawnAt: drawing?.at ?? null,
  };
}
