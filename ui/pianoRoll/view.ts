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
