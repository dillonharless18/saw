export interface PaneWidths {
  trackList: number;
  chat: number;
}

export type Pane = keyof PaneWidths;

export interface WidthLimits {
  least: number;
  most: number;
}

export const PANE_LIMITS: Record<Pane, WidthLimits> = {
  trackList: { least: 200, most: 480 },
  chat: { least: 280, most: 600 },
};

export const DEFAULT_PANE_WIDTHS: PaneWidths = { trackList: 280, chat: 340 };

export const MIDDLE_LEAST_WIDTH = 360;

export const KEY_STEP_PX = 16;

export const PANE_NAMES: Record<Pane, string> = { trackList: "track list", chat: "chat" };

type Edge = "right" | "left";

const EDGE_OF: Record<Pane, Edge> = { trackList: "right", chat: "left" };

export const edgeOf = (pane: Pane): Edge => EDGE_OF[pane];

export const withinLimits = (pane: Pane, width: number): number => {
  const { least, most } = PANE_LIMITS[pane];
  return Math.min(most, Math.max(least, Math.round(width)));
};

const widening = (pane: Pane, movedRight: number) => (edgeOf(pane) === "right" ? movedRight : -movedRight);

export const widthAfterDrag = (pane: Pane, startWidth: number, movedRight: number): number => withinLimits(pane, startWidth + widening(pane, movedRight));

const KEY_MOVES: Record<string, number> = { ArrowRight: KEY_STEP_PX, ArrowLeft: -KEY_STEP_PX };

export function widthAfterKey(pane: Pane, width: number, key: string): number | null {
  if (key === "Home") return PANE_LIMITS[pane].least;
  if (key === "End") return PANE_LIMITS[pane].most;
  const moved = KEY_MOVES[key];
  return moved === undefined ? null : widthAfterDrag(pane, width, moved);
}

export const withPaneWidth = (widths: PaneWidths, pane: Pane, width: number): PaneWidths => ({ ...widths, [pane]: withinLimits(pane, width) });

export interface PaneWidthsAsked {
  trackList: number | null;
  chat: number | null;
}

export const paneWidthsAfter = (now: PaneWidths, { trackList, chat }: PaneWidthsAsked): PaneWidths => ({
  trackList: trackList ?? now.trackList,
  chat: chat ?? now.chat,
});

export function paneWidthsAskedInWords({ trackList, chat }: PaneWidthsAsked): string | null {
  const told = [
    trackList === null ? null : `the track list is ${trackList} pixels wide`,
    chat === null ? null : `the chat is ${chat} pixels wide`,
  ].filter((each) => each !== null);
  if (told.length === 0) return null;
  const words = told.join(" and ");
  return `${words[0].toUpperCase()}${words.slice(1)}, kept with the project's layout and not an undo step`;
}
