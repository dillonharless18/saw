import { clamp } from "./extent";
import { barLineAtOrBefore, type TickRange } from "./geometry";

export interface View {
  startTick: number;
  endTick: number;
}

export interface ViewLimits {
  lengthTicks: number;
  minSpanTicks: number;
}

export const START_TICK = 0;

const spanOf = (view: View) => view.endTick - view.startTick;
const shows = (view: View, tick: number) => tick >= view.startTick && tick < view.endTick;
const narrowestSpan = (limits: ViewLimits) => Math.min(limits.minSpanTicks, limits.lengthTicks);

export function viewFromBarLineBefore(tick: number, inView: View | null, ticksPerBar: number): View | null {
  if (!inView) return null;
  const startTick = barLineAtOrBefore(tick, ticksPerBar);
  return { startTick, endTick: startTick + spanOf(inView) };
}

export function viewBringing(tick: number, inView: View | null, ticksPerBar: number): View | null {
  const shows = inView !== null && tick >= inView.startTick && tick < inView.endTick;
  return shows ? null : viewFromBarLineBefore(tick, inView, ticksPerBar);
}

export function fitted(limits: ViewLimits): View {
  return { startTick: 0, endTick: limits.lengthTicks };
}

export function showing(asked: View, limits: ViewLimits): View {
  const span = clamp(spanOf(asked), narrowestSpan(limits), limits.lengthTicks);
  return placedNear(asked.startTick, span, limits);
}

function placedNear(startTick: number, span: number, limits: ViewLimits): View {
  const start = Math.round(clamp(startTick, 0, limits.lengthTicks - span));
  return { startTick: start, endTick: start + span };
}

export function zoomAt(view: View, tickUnderPointer: number, spanFactor: number, limits: ViewLimits): View {
  if (spanOf(view) <= 0) return fitted(limits);
  const span = Math.round(clamp(spanOf(view) * spanFactor, narrowestSpan(limits), limits.lengthTicks));
  const pointerAlong = (tickUnderPointer - view.startTick) / spanOf(view);
  return placedNear(tickUnderPointer - pointerAlong * span, span, limits);
}

export function scrollBy(view: View, deltaTicks: number, limits: ViewLimits): View {
  return placedNear(view.startTick + deltaTicks, spanOf(view), limits);
}

export function follow(view: View, playheadTick: number, limits: ViewLimits): View {
  if (shows(view, playheadTick)) return view;
  return placedNear(playheadTick, spanOf(view), limits);
}

export function bringIntoView(view: View, range: TickRange, limits: ViewLimits): View {
  if (range.startTick >= view.startTick && range.endTick <= view.endTick) return view;
  const span = spanOf(view);
  if (spanOf(range) > span) return showing(range, limits);
  const startTick = range.startTick < view.startTick ? range.startTick : range.endTick - span;
  return placedNear(startTick, span, limits);
}

export function ranOffView(view: View, before: number, now: number): boolean {
  return shows(view, before) && !shows(view, now);
}

export function isFitted(view: View, limits: ViewLimits): boolean {
  return view.startTick === 0 && view.endTick === limits.lengthTicks;
}

export function keepInside(view: View, wasFitted: boolean, limitsNow: ViewLimits): View {
  if (wasFitted) return fitted(limitsNow);
  return placedNear(view.startTick, Math.min(spanOf(view), limitsNow.lengthTicks), limitsNow);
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
  const x = clamp(wheel.x, 0, width);
  const ticksPerPx = spanOf(now) / width;
  if (wheel.zooming) {
    const step = clamp(wheel.deltaY * pxPerDelta, -MAX_WHEEL_ZOOM_STEP, MAX_WHEEL_ZOOM_STEP);
    return zoomAt(now, now.startTick + x * ticksPerPx, Math.exp(step * WHEEL_ZOOM_RATE), limits);
  }
  const mostlyMoved = (Math.abs(wheel.deltaX) > Math.abs(wheel.deltaY) ? wheel.deltaX : wheel.deltaY) * pxPerDelta;
  return scrollBy(now, mostlyMoved * ticksPerPx, limits);
}
