export interface Scrolled {
  scrollTop: number;
  scrollHeight: number;
  clientHeight: number;
}

export function scrollTopShowingARowThatGainedAHit(rows: readonly string[], hadHits: readonly string[], haveHits: readonly string[], { scrollTop, scrollHeight, clientHeight }: Scrolled): number {
  const gained = rows.findIndex((row) => haveHits.includes(row) && !hadHits.includes(row));
  const from = Math.min(scrollTop, scrollHeight - clientHeight);
  if (gained < 0) return from;
  const rowHeight = scrollHeight / rows.length;
  const top = gained * rowHeight;
  if (top < from) return top;
  return Math.max(from, top + rowHeight - clientHeight);
}
