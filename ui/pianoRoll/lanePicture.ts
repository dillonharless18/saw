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

type GesturesPart = Partial<Omit<LanePicture, "grabbed">>;

const NOTHING_UNDER_WAY: GesturesPart = {};

const inLane = <G extends { setting: LaneSetting }>(gesture: G | null, setting: LaneSetting): G | null =>
  gesture?.setting === setting ? gesture : null;

const stillPicture = (curve: Curve, chosen: Selection): LanePicture => ({
  curve,
  chosen,
  replaced: null,
  dragged: null,
  grabbed: null,
  bent: null,
  drawnAt: null,
});

function bendPart(curve: Curve, bending: RampBent | null): GesturesPart {
  if (!bending) return NOTHING_UNDER_WAY;
  const bent = bentPreview(curve, bending, bending.bend);
  const ramp = pointNamed(bent, bending);
  return { curve: bent, bent: ramp ? { ramp, bend: bending.bend } : null };
}

function dragPart(curve: Curve, dragged: PointDragged | null): GesturesPart {
  if (!dragged) return NOTHING_UNDER_WAY;
  const preview = dragPreview(curve, dragged, dragged.dragging);
  return { curve: preview.curve, chosen: [preview.dragged], dragged: preview.dragged, replaced: preview.replaced };
}

function groupPart(curve: Curve, groupDrag: GroupDragged | null): GesturesPart {
  if (!groupDrag) return NOTHING_UNDER_WAY;
  const { curve: moved, moved: chosen } = shifted(curve, groupDrag.points, groupDrag.by);
  return { curve: moved, chosen };
}

const drawPart = (curve: Curve, drawing: Drawing | null): GesturesPart =>
  drawing ? { curve: drawnOver(curve, drawing.points), drawnAt: drawing.at } : NOTHING_UNDER_WAY;

function grabbedIn(curve: Curve, drawn: Curve, groupDrag: GroupDragged | null): LanePoint | null {
  const to = groupDrag && followedTo(curve, groupDrag.points, groupDrag, groupDrag.by);
  return (to && pointNamed(drawn, to)) ?? null;
}

export function lanePicture(setting: LaneSetting, curve: Curve, gestures: Gestures, chosen: Selection): LanePicture {
  const groupDrag = inLane(gestures.groupDrag, setting);
  const drawnOverEachOther: LanePicture = {
    ...stillPicture(curve, chosen),
    ...bendPart(curve, inLane(gestures.bending, setting)),
    ...dragPart(curve, inLane(gestures.dragged, setting)),
    ...groupPart(curve, groupDrag),
    ...drawPart(curve, inLane(gestures.drawing, setting)),
  };
  return { ...drawnOverEachOther, grabbed: grabbedIn(curve, drawnOverEachOther.curve, groupDrag) };
}
