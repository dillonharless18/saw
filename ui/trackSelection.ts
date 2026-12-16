import type { TrackId, TrackView } from "./bridge";

export type SelectHow = "only" | "range" | "toggle";

export interface TrackSelection {
  readonly chosen: readonly TrackId[];
  readonly anchor: TrackId | null;
}

export interface AfterClick {
  readonly selection: TrackSelection;
  readonly show: TrackId;
}

export interface ClickKeys {
  readonly shiftKey: boolean;
  readonly metaKey: boolean;
}

export const SELECT_HINT = "\u21e7-click to select every track from the last one clicked to it, \u2318-click to add it to the selection or take it out.";

export const NO_TRACKS_CHOSEN: TrackSelection = { chosen: [], anchor: null };

export const howClicked = ({ shiftKey, metaKey }: ClickKeys): SelectHow => (metaKey ? "toggle" : shiftKey ? "range" : "only");

export function selectedTracks(selection: TrackSelection, order: readonly TrackId[], shown: TrackId | null): TrackId[] {
  if (shown === null) return [];
  if (!selection.chosen.includes(shown)) return [shown];
  return order.filter((trackId) => selection.chosen.includes(trackId));
}

const between = (order: readonly TrackId[], one: TrackId, other: TrackId) => {
  const [from, to] = [order.indexOf(one), order.indexOf(other)].sort((a, b) => a - b);
  return order.slice(from, to + 1);
};

const showingAmong = (chosen: readonly TrackId[], shown: TrackId | null, otherwise: TrackId) =>
  shown !== null && chosen.includes(shown) ? shown : otherwise;

function rangeTo(clicked: TrackId, current: readonly TrackId[], anchor: TrackId | null, order: readonly TrackId[], shown: TrackId | null): AfterClick {
  const from = anchor !== null && current.includes(anchor) ? anchor : (shown ?? clicked);
  const chosen = between(order, from, clicked);
  return { selection: { chosen, anchor: from }, show: showingAmong(chosen, shown, clicked) };
}

function toggled(clicked: TrackId, current: readonly TrackId[], order: readonly TrackId[], shown: TrackId | null): AfterClick {
  if (!current.includes(clicked)) {
    const added = order.filter((id) => id === clicked || current.includes(id));
    return { selection: { chosen: added, anchor: clicked }, show: shown ?? clicked };
  }
  const chosen = current.filter((id) => id !== clicked);
  if (chosen.length === 0) return { selection: { chosen: current, anchor: clicked }, show: clicked };
  return { selection: { chosen, anchor: clicked }, show: showingAmong(chosen, shown, chosen[0]) };
}

export function afterClick(selection: TrackSelection, order: readonly TrackId[], shown: TrackId | null, clicked: TrackId, how: SelectHow): AfterClick {
  const current = selectedTracks(selection, order, shown);
  if (how === "range") return rangeTo(clicked, current, selection.anchor, order, shown);
  if (how === "toggle") return toggled(clicked, current, order, shown);
  return { selection: { chosen: [clicked], anchor: clicked }, show: clicked };
}

export const namesOfTracks = (tracks: readonly TrackView[], selected: readonly TrackId[]): string[] =>
  tracks.filter((track) => selected.includes(track.id)).map((track) => track.name);
