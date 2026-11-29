// Which stretch of the project the piano roll shows. Pure maths; the roll
// holds the state and turns pointer gestures into these calls.

/** The visible stretch of the timeline, in ticks. */
export interface View {
  startTick: number;
  endTick: number;
}

export interface ViewLimits {
  /** The tick the project ends at: the view never reaches beyond it. */
  lengthTicks: number;
  /** The narrowest the view may get. */
  minSpanTicks: number;
}

const spanOf = (view: View) => view.endTick - view.startTick;
const shows = (view: View, tick: number) => tick >= view.startTick && tick < view.endTick;

/** The whole project. */
export function fitted(limits: ViewLimits): View {
  return { startTick: 0, endTick: limits.lengthTicks };
}

/**
 * The stretch `asked` for, as near as the project allows: inside it, and no
 * narrower than the view may get.
 */
export function showing(asked: View, limits: ViewLimits): View {
  const narrowest = Math.min(limits.minSpanTicks, limits.lengthTicks);
  const span = Math.min(Math.max(spanOf(asked), narrowest), limits.lengthTicks);
  return placed(asked.startTick, span, limits);
}

/** A view `span` ticks wide starting as near `startTick` as the project allows. */
function placed(startTick: number, span: number, limits: ViewLimits): View {
  const start = Math.round(Math.min(Math.max(startTick, 0), limits.lengthTicks - span));
  return { startTick: start, endTick: start + span };
}

/**
 * Scale the view's span by `factor` (below 1 zooms in), keeping `anchorTick`
 * (the tick under the pointer) at the same place on screen.
 */
export function zoomAt(view: View, anchorTick: number, factor: number, limits: ViewLimits): View {
  if (spanOf(view) <= 0) return fitted(limits);
  const narrowest = Math.min(limits.minSpanTicks, limits.lengthTicks);
  const span = Math.round(Math.min(Math.max(spanOf(view) * factor, narrowest), limits.lengthTicks));
  const along = (anchorTick - view.startTick) / spanOf(view);
  return placed(anchorTick - along * span, span, limits);
}

/** Slide the view by `deltaTicks`, stopping at the project's ends. */
export function scrollBy(view: View, deltaTicks: number, limits: ViewLimits): View {
  return placed(view.startTick + deltaTicks, spanOf(view), limits);
}

/**
 * Keep the playhead in sight: if it has left the view, page so it sits at the
 * left edge. Returns the same view when nothing needs to move.
 */
export function follow(view: View, playheadTick: number, limits: ViewLimits): View {
  if (shows(view, playheadTick)) return view;
  return placed(playheadTick, spanOf(view), limits);
}

export function ranOffView(view: View, before: number, now: number): boolean {
  return shows(view, before) && !shows(view, now);
}

/** Whether the view shows the whole project. */
export function isFitted(view: View, limits: ViewLimits): boolean {
  return view.startTick === 0 && view.endTick === limits.lengthTicks;
}

/**
 * The view after the project's length changed to `after`: a view the user
 * left fitted (`wasFitted`) still shows the whole project; any other is kept,
 * pulled back inside (and narrowed, if it must be) when the project got shorter.
 */
export function keepInside(view: View, wasFitted: boolean, after: ViewLimits): View {
  if (wasFitted) return fitted(after);
  return placed(view.startTick, Math.min(spanOf(view), after.lengthTicks), after);
}

export const WHEEL_ZOOM_RATE = 0.01;
const MAX_WHEEL_ZOOM_STEP = 70;
const PX_PER_WHEEL_LINE = 16;

export interface Wheel {
  deltaX: number;
  deltaY: number;
  inLines: boolean;
  zooming: boolean;
  x: number;
}

export function wheelView(now: View, wheel: Wheel, width: number, limits: ViewLimits): View {
  const pxPerDelta = wheel.inLines ? PX_PER_WHEEL_LINE : 1;
  const x = Math.min(Math.max(wheel.x, 0), width);
  const ticksPerPx = (now.endTick - now.startTick) / width;
  if (wheel.zooming) {
    const step = Math.min(Math.max(wheel.deltaY * pxPerDelta, -MAX_WHEEL_ZOOM_STEP), MAX_WHEEL_ZOOM_STEP);
    return zoomAt(now, now.startTick + x * ticksPerPx, Math.exp(step * WHEEL_ZOOM_RATE), limits);
  }
  const mostlyMoved = (Math.abs(wheel.deltaX) > Math.abs(wheel.deltaY) ? wheel.deltaX : wheel.deltaY) * pxPerDelta;
  return scrollBy(now, mostlyMoved * ticksPerPx, limits);
}

export interface Frame {
  view: View;
  fitted: boolean;
}

export type FrameChange =
  | { kind: "wheel"; wheel: Wheel; width: number }
  | { kind: "show"; show: "all" | View }
  | { kind: "ranOff"; playheadTick: number }
  | { kind: "playing"; playheadTick: number }
  | { kind: "limits" };

export function fittedFrame(limits: ViewLimits): Frame {
  return { view: fitted(limits), fitted: true };
}

function framed(view: View, limits: ViewLimits): Frame {
  return { view, fitted: isFitted(view, limits) };
}

export function frameAfter(frame: Frame, change: FrameChange, limits: ViewLimits): Frame {
  switch (change.kind) {
    case "wheel":
      return framed(wheelView(frame.view, change.wheel, change.width, limits), limits);
    case "show":
      return framed(change.show === "all" ? fitted(limits) : showing(change.show, limits), limits);
    case "ranOff":
      return { view: follow(frame.view, change.playheadTick, limits), fitted: false };
    case "playing": {
      const view = follow(frame.view, change.playheadTick, limits);
      return view === frame.view ? frame : { ...frame, view };
    }
    case "limits":
      return { ...frame, view: keepInside(frame.view, frame.fitted, limits) };
  }
}
