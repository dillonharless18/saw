import type { TickRange } from "./geometry";
import { bringIntoView, fitted, follow, isFitted, keepInside, ranOffView, showing, START_TICK, wheelView, type View, type ViewLimits, type Wheel } from "./view";

export interface FrameState {
  view: View;
  fitted: boolean;
}

export type Shown = "all" | "start" | View;

export type FrameChange =
  | { kind: "wheel"; wheel: Wheel; width: number }
  | { kind: "show"; show: Shown }
  | { kind: "bring"; range: TickRange }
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

function viewShown(view: View, show: Shown, limits: ViewLimits): View {
  if (show === "all") return fitted(limits);
  if (show === "start") return follow(view, START_TICK, limits);
  return showing(show, limits);
}

function reframed(frame: FrameState, view: View, limits: ViewLimits): FrameState {
  return view === frame.view ? frame : framed(view, limits);
}

function pagedToPlayhead(frame: FrameState, fromTick: number, toTick: number, limits: ViewLimits): FrameState {
  if (!ranOffView(frame.view, fromTick, toTick)) return frame;
  return withView(noLongerFitted(frame), follow(frame.view, toTick, limits));
}

export function frameAfter(frame: FrameState, change: FrameChange, limits: ViewLimits): FrameState {
  switch (change.kind) {
    case "wheel":
      return framed(wheelView(frame.view, change.wheel, change.width, limits), limits);
    case "show":
      return reframed(frame, viewShown(frame.view, change.show, limits), limits);
    case "bring":
      return reframed(frame, bringIntoView(frame.view, change.range, limits), limits);
    case "playheadMoved":
      return pagedToPlayhead(frame, change.fromTick, change.toTick, limits);
    case "playing":
      return withView(frame, follow(frame.view, change.playheadTick, limits));
    case "limits":
      return withView(frame, keepInside(frame.view, frame.fitted, limits));
  }
}
