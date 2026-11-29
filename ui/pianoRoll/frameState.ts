import { fitted, follow, isFitted, keepInside, ranOffView, showing, wheelView, type View, type ViewLimits, type Wheel } from "./view";

export interface FrameState {
  view: View;
  fitted: boolean;
}

export type FrameChange =
  | { kind: "wheel"; wheel: Wheel; width: number }
  | { kind: "show"; show: "all" | View }
  | { kind: "playheadMoved"; fromTick: number; toTick: number }
  | { kind: "playing"; playheadTick: number }
  | { kind: "limits" };

export function fittedFrame(limits: ViewLimits): FrameState {
  return { view: fitted(limits), fitted: true };
}

function framed(view: View, limits: ViewLimits): FrameState {
  return { view, fitted: isFitted(view, limits) };
}

function withView(frame: FrameState, view: View): FrameState {
  return view === frame.view ? frame : { ...frame, view };
}

function noLongerFitted(frame: FrameState): FrameState {
  return frame.fitted ? { ...frame, fitted: false } : frame;
}

export function frameAfter(frame: FrameState, change: FrameChange, limits: ViewLimits): FrameState {
  switch (change.kind) {
    case "wheel":
      return framed(wheelView(frame.view, change.wheel, change.width, limits), limits);
    case "show":
      return framed(change.show === "all" ? fitted(limits) : showing(change.show, limits), limits);
    case "playheadMoved":
      if (!ranOffView(frame.view, change.fromTick, change.toTick)) return frame;
      return withView(noLongerFitted(frame), follow(frame.view, change.toTick, limits));
    case "playing":
      return withView(frame, follow(frame.view, change.playheadTick, limits));
    case "limits":
      return withView(frame, keepInside(frame.view, frame.fitted, limits));
  }
}
