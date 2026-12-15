export interface PaneWidths {
  trackList: number;
  chat: number;
}

export type SidePane = keyof PaneWidths;

export type PaneSizes = PaneWidths & { songMap: number };

export type Pane = keyof PaneSizes;

export interface SizeLimits {
  least: number;
  most: number;
}

export const PANE_LIMITS: Record<Pane, SizeLimits> = {
  trackList: { least: 200, most: 480 },
  chat: { least: 280, most: 600 },
  songMap: { least: 56, most: 360 },
};

export const DEFAULT_PANE_WIDTHS: PaneWidths = { trackList: 280, chat: 340 };

export const SONG_MAP_HEIGHT_AS_BUILT = 132;

export const DEFAULT_PANE_SIZES: PaneSizes = { ...DEFAULT_PANE_WIDTHS, songMap: SONG_MAP_HEIGHT_AS_BUILT };

export const MIDDLE_LEAST_WIDTH = 360;

export const EDITOR_LEAST_HEIGHT = 240;

export const KEY_STEP_PX = 16;

export const PANE_NAMES: Record<Pane, string> = { trackList: "track list", chat: "chat", songMap: "song map" };

export type Axis = "across" | "down";

interface Edge {
  axis: Axis;
  grows: 1 | -1;
  paneComesFirst: boolean;
}

const EDGE_OF: Record<Pane, Edge> = {
  trackList: { axis: "across", grows: 1, paneComesFirst: true },
  chat: { axis: "across", grows: -1, paneComesFirst: false },
  songMap: { axis: "down", grows: 1, paneComesFirst: true },
};

export const edgeOf = (pane: Pane): Edge => EDGE_OF[pane];

export const axisOf = (pane: Pane): Axis => edgeOf(pane).axis;

export const withinLimits = (pane: Pane, size: number): number => {
  const { least, most } = PANE_LIMITS[pane];
  return Math.min(most, Math.max(least, Math.round(size)));
};

const growing = (pane: Pane, moved: number) => edgeOf(pane).grows * moved;

export const sizeAfterDrag = (pane: Pane, startSize: number, moved: number): number => withinLimits(pane, startSize + growing(pane, moved));

const KEY_MOVES: Record<Axis, Record<string, number>> = {
  across: { ArrowRight: KEY_STEP_PX, ArrowLeft: -KEY_STEP_PX },
  down: { ArrowDown: KEY_STEP_PX, ArrowUp: -KEY_STEP_PX },
};

export function sizeAfterKey(pane: Pane, size: number, key: string): number | null {
  if (key === "Home") return PANE_LIMITS[pane].least;
  if (key === "End") return PANE_LIMITS[pane].most;
  const moved = KEY_MOVES[axisOf(pane)][key];
  return moved === undefined ? null : sizeAfterDrag(pane, size, moved);
}

export const withPaneWidth = (widths: PaneWidths, pane: SidePane, width: number): PaneWidths => ({ ...widths, [pane]: withinLimits(pane, width) });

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

export const songMapHeightInWords = (height: number): string => `The song map is at most ${height} pixels tall, kept with the project's layout and not an undo step`;
