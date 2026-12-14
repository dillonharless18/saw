import type { KindCount, KindOfChangeView, SetAsideView } from "../bridge";
import { kindsChanged, type AcceptedCard } from "./entries";

export const plural = (count: number) =>
  `${count} ${count === 1 ? "note" : "notes"}`;

export function tabText(index: number, label: string): string {
  const key = String(index + 1);
  return label === key ? key : `${key} ${label}`;
}

export const onTracks = (parts: number) =>
  parts > 1 ? `, on ${parts} tracks` : "";

export const wordingOf = (kinds: readonly KindOfChangeView[], kind: string) =>
  kinds.find((each) => each.kind === kind)?.wording ?? kind;

export const kindsInWords = (
  kinds: readonly KindOfChangeView[],
  counts: readonly KindCount[],
) =>
  counts
    .map((count) => `${count.notes} ${wordingOf(kinds, count.kind)}`)
    .join(", ");

export function chosenInWords(kept: SetAsideView): string {
  if (kept.variations.length < 2) return "";
  const chosen =
    kept.pickedForAll === null ? undefined : kept.variations[kept.pickedForAll];
  if (!chosen)
    return `variations picked by track from ${kept.variations.length}, `;
  return `variation “${chosen.label}” of ${kept.variations.length}, `;
}

export function writtenInWords(
  kinds: readonly KindOfChangeView[],
  accepted: AcceptedCard,
): string {
  const changed = kindsChanged(accepted.tracks ?? []);
  return changed.length > 0
    ? kindsInWords(kinds, changed)
    : `${plural(accepted.added)} written`;
}
