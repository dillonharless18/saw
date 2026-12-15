import type { Quote } from "./quotes";

export interface Offered {
  quote: Quote;
  at: { top: number; left: number };
}

const quotableOf = (node: Node | null, list: HTMLElement): HTMLElement | null => {
  const element = node instanceof Element ? node : (node?.parentElement ?? null);
  const quotable = element?.closest<HTMLElement>("[data-quotable]") ?? null;
  return quotable && list.contains(quotable) ? quotable : null;
};

function placeOf(selection: Selection) {
  const { bottom, left } = selection.getRangeAt(0).getBoundingClientRect();
  return { top: bottom + 4, left };
}

export function quoteInSelection(selection: Selection | null, list: HTMLElement | null): Offered | null {
  if (!selection || !list || selection.isCollapsed || selection.rangeCount === 0) return null;
  const text = selection.toString().trim();
  const from = quotableOf(selection.anchorNode, list);
  if (!text || !from || from !== quotableOf(selection.focusNode, list)) return null;
  return { quote: { text, reply: from.dataset.quotable ?? "" }, at: placeOf(selection) };
}
