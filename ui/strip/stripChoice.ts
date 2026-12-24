import { STRIP_ENTRIES, type StripEntry, type StripEntryId } from "./stripEntries";

export interface StripPlace {
  readonly id: string;
  readonly shown: boolean;
}

export type StripKept = readonly StripPlace[];

export interface ArrangedEntry {
  readonly entry: StripEntry;
  readonly shown: boolean;
}

export type StripArranged = readonly ArrangedEntry[];

const known = (id: string, entries: readonly StripEntry[]) => entries.find((entry) => entry.id === id);

function keptAndKnown(kept: StripKept, entries: readonly StripEntry[]): ArrangedEntry[] {
  return kept.reduce<ArrangedEntry[]>((arranged, { id, shown }) => {
    const entry = known(id, entries);
    return entry === undefined || arranged.some((each) => each.entry.id === id) ? arranged : [...arranged, { entry, shown }];
  }, []);
}

function withNewcomer(arranged: ArrangedEntry[], entry: StripEntry, entries: readonly StripEntry[]): ArrangedEntry[] {
  const before = entries.slice(0, entries.indexOf(entry)).reverse();
  const follows = before.map((earlier) => arranged.findIndex((each) => each.entry.id === earlier.id)).find((at) => at >= 0) ?? -1;
  return [...arranged.slice(0, follows + 1), { entry, shown: true }, ...arranged.slice(follows + 1)];
}

const PLACES: readonly StripEntry["at"][] = ["top", "foot"];

const byPlace = (arranged: ArrangedEntry[]): ArrangedEntry[] => PLACES.flatMap((place) => arranged.filter(({ entry }) => entry.at === place));

export function stripArranged(kept: StripKept, entries: readonly StripEntry[] = STRIP_ENTRIES): StripArranged {
  const named = keptAndKnown(kept, entries);
  const missing = entries.filter((entry) => !named.some((each) => each.entry.id === entry.id));
  return byPlace(missing.reduce((arranged, entry) => withNewcomer(arranged, entry, entries), named));
}

export const STARTING_STRIP: StripArranged = stripArranged([]);

export const stripKept = (arranged: StripArranged): StripKept => arranged.map(({ entry, shown }) => ({ id: entry.id, shown }));

export const sameKept = (one: StripKept, other: StripKept): boolean =>
  one.length === other.length && one.every(({ id, shown }, at) => id === other[at].id && shown === other[at].shown);

export const isStarting = (arranged: StripArranged): boolean =>
  arranged.length === STARTING_STRIP.length && arranged.every(({ entry, shown }, at) => shown && entry.id === STARTING_STRIP[at].entry.id);

export const onStrip = (arranged: StripArranged): StripEntry[] => arranged.filter(({ shown }) => shown).map(({ entry }) => entry);

export const withShown = (arranged: StripArranged, id: StripEntryId, shown: boolean): StripArranged =>
  arranged.map((each) => (each.entry.id === id ? { ...each, shown } : each));

export function movedBy(arranged: StripArranged, id: StripEntryId, by: -1 | 1): StripArranged {
  const from = arranged.findIndex(({ entry }) => entry.id === id);
  const to = from + by;
  if (from < 0 || to < 0 || to >= arranged.length || arranged[to].entry.at !== arranged[from].entry.at) return arranged;
  const moved = [...arranged];
  [moved[from], moved[to]] = [moved[to], moved[from]];
  return moved;
}

export const stripShowing = (ids: readonly StripEntryId[], entries: readonly StripEntry[] = STRIP_ENTRIES): StripArranged =>
  stripArranged(
    ids.map((id) => ({ id, shown: true })),
    entries,
  ).map((each) => ({ ...each, shown: ids.includes(each.entry.id) }));

const listed = (names: readonly string[]) => (names.length < 2 ? names.join("") : `${names.slice(0, -1).join(", ")} and ${names.at(-1)}`);

export function stripInWords(ids: readonly StripEntryId[]): string {
  const shown = onStrip(stripShowing(ids)).map((entry) => entry.name);
  const what = shown.length === 0 ? "The strip shows no icons" : `The strip shows ${listed(shown)}`;
  return `${what}, kept for SAW as a whole and not an undo step; an icon off it still opens by its key`;
}

export function stripInContext(arranged: StripArranged): string {
  if (isStarting(arranged)) return "";
  const names = (shown: boolean) => listed(arranged.filter((each) => each.shown === shown).map(({ entry }) => entry.id));
  const on = names(true);
  return `The strip shows ${on === "" ? "no icons" : on}; off it: ${names(false) || "none"}.`;
}
