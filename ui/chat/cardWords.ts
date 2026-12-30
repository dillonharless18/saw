import type { KindCount, KindOfChangeView, ProposalView, SetAsideView, TrackRow } from "../bridge";
import { keptOutOfProposal } from "../keepAiOutWords";
import { kindsChanged, takesNothing, undoneWords, whySetAsideInWords, type AcceptedCard, type ProposalCardState } from "./entries";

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

function writtenInWords(
  kinds: readonly KindOfChangeView[],
  accepted: AcceptedCard,
): string {
  const changed = kindsChanged(accepted.tracks ?? []);
  return changed.length > 0
    ? kindsInWords(kinds, changed)
    : `${plural(accepted.added)} written`;
}

export interface Headline {
  mark: "✓" | "✕" | "";
  words: string;
}

const placeInWords = (tracks: readonly TrackRow[] | undefined): string => {
  const changed = (tracks ?? []).filter((row) => row.notes > 0);
  if (changed.length === 1) return changed[0].name;
  return changed.length > 1 ? `${changed.length} tracks` : "";
};

export function namesInWords(names: readonly string[]): string {
  if (names.length < 2) return names.join("");
  return `${names.slice(0, -1).join(", ")} and ${names.at(-1)}`;
}

const leftOutInWords = (leftOut: readonly string[] = []) => (leftOut.length === 0 ? "" : ` · ${namesInWords(leftOut)} left out`);

function acceptedInWords(kinds: readonly KindOfChangeView[], accepted: AcceptedCard): string {
  const what = [accepted.variation ?? "", placeInWords(accepted.tracks)].filter((part) => part !== "").join(" · ");
  const written = writtenInWords(kinds, accepted);
  return `Accepted: ${what === "" ? written : `${what}, ${written}`}${leftOutInWords(accepted.leftOut)}`;
}

const SET_ASIDE = "Set aside";

function setAsideInWords(kept: SetAsideView | undefined): string {
  if (!kept) return SET_ASIDE;
  const why = whySetAsideInWords(kept.why);
  return why.startsWith(SET_ASIDE) ? why : `${SET_ASIDE} · ${why}`;
}

export function decidedHeadline(
  kinds: readonly KindOfChangeView[],
  state: ProposalCardState,
  accepted: AcceptedCard | undefined,
  kept: SetAsideView | undefined,
): Headline | null {
  if (state === "accepted" && accepted) return { mark: "✓", words: acceptedInWords(kinds, accepted) };
  if (state === "undone" && accepted) return { mark: "", words: undoneWords(accepted.standing) ?? "Undone" };
  if (state === "broughtBack") return { mark: "", words: "Brought back below" };
  if (state === "setAside") return { mark: "", words: setAsideInWords(kept) };
  if (state === "discarded") return { mark: "✕", words: "Discarded" };
  return null;
}

const writingInWords = (variations: number) => `Writing…${variations > 1 ? ` ${variations} variations so far` : ""}`;

export const EVERY_TRACK_LEFT_OUT = "Every track is left out";

export function openHeadline(stillWriting: boolean, variations: number, applied: boolean, takesNothing = false): string {
  if (stillWriting) return writingInWords(variations);
  if (takesNothing) return EVERY_TRACK_LEFT_OUT;
  return applied ? "Ready for you" : "Not applied: still open";
}

const keptOutNames = (open: ProposalView) => open.tracks.filter((row) => row.keptOut).map((row) => row.name);

export function openHeadlineOf(open: ProposalView, stillWriting: boolean): string {
  const keptOut = keptOutNames(open);
  return !stillWriting && takesNothing(open) && keptOut.length > 0 ? keptOutOfProposal(keptOut) : openHeadline(stillWriting, open.variations.length, open.notApplied === null, takesNothing(open));
}
