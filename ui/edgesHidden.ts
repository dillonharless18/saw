export interface ScrollSpan {
  start: number;
  size: number;
  whole: number;
}

export interface EdgesHidden {
  before: boolean;
  after: boolean;
}

export type ScrollAxis = "x" | "y";

export const NOTHING_HIDDEN: EdgesHidden = { before: false, after: false };
const PART_PIXEL = 1;

export function edgesHidden({ start, size, whole }: ScrollSpan): EdgesHidden {
  return { before: start > PART_PIXEL, after: whole - size - start > PART_PIXEL };
}

export const sameEdges = (one: EdgesHidden, other: EdgesHidden) => one.before === other.before && one.after === other.after;

export function spanOf(element: HTMLElement, axis: ScrollAxis): ScrollSpan {
  return axis === "x"
    ? { start: element.scrollLeft, size: element.clientWidth, whole: element.scrollWidth }
    : { start: element.scrollTop, size: element.clientHeight, whole: element.scrollHeight };
}

export const edgesClass = (base: string, hidden: EdgesHidden) =>
  [base, hidden.before && "is-more-before", hidden.after && "is-more-after"].filter(Boolean).join(" ");
