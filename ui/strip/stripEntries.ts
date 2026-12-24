import type { ProjectLens } from "../bridge";
import type { RightPane } from "../chat/rightPane";
import { lensNamed, lensOf, NO_LENS } from "../model/lenses";

export type StripEntryId = RightPane | "teachSounds" | "settings";

export const STRIP_PLACES = ["top", "foot"] as const;

export type StripKey = { readonly code: string; readonly name: string } | { readonly byMenu: string };

export interface StripEntry {
  readonly id: StripEntryId;
  readonly name: string;
  readonly label: string;
  readonly does: string;
  readonly key: StripKey;
  readonly at: (typeof STRIP_PLACES)[number];
  readonly alsoFrom: string | null;
}

const optionCommand = (digit: number): StripKey => ({ code: `Digit${digit}`, name: `⌥⌘${digit}` });

export const STRIP_ENTRIES: readonly StripEntry[] = [
  { id: "chat", name: "Chat", label: "Chat", does: "Show the chat with Claude", key: optionCommand(1), at: "top", alsoFrom: null },
  { id: "lyrics", name: "Lyrics", label: "Lyrics", does: "Show every lyrics card in the project, with its saved versions, and your stress marks", key: optionCommand(2), at: "top", alsoFrom: null },
  { id: "lens", name: "Lens", label: "Lens", does: "Show the genre lens Claude reads, and what each lens tells Claude", key: optionCommand(3), at: "top", alsoFrom: null },
  { id: "teachSounds", name: "Teach Your Sounds", label: "Teach", does: "Open Teach Your Sounds, where you teach SAW your beatbox sounds", key: optionCommand(4), at: "top", alsoFrom: "View ▸ Teach Your Sounds…" },
  { id: "settings", name: "Settings", label: "Settings", does: "Open Settings", key: { byMenu: "⌘," }, at: "foot", alsoFrom: "SAW ▸ Settings…" },
];

export const keyNameOf = (key: StripKey): string => ("byMenu" in key ? key.byMenu : key.name);

export const otherWayIn = (entry: StripEntry): string => [keyNameOf(entry.key), entry.alsoFrom].filter((way) => way !== null).join(" or ");

export const hoverWords = (entry: StripEntry, spoken: string = entry.name): string =>
  `${spoken === entry.name ? "" : `${spoken}. `}${entry.does} (${keyNameOf(entry.key)})`;

export const entryForCode = (code: string, entries: readonly StripEntry[] = STRIP_ENTRIES): StripEntry | null =>
  entries.find((entry) => "code" in entry.key && entry.key.code === code) ?? null;

export interface StripNow {
  readonly pane: RightPane;
  readonly teachSoundsOpen: boolean;
  readonly settingsOpen: boolean;
}

const CHOSEN: Record<StripEntryId, (now: StripNow) => boolean> = {
  chat: (now) => now.pane === "chat",
  lyrics: (now) => now.pane === "lyrics",
  lens: (now) => now.pane === "lens",
  teachSounds: (now) => now.teachSoundsOpen,
  settings: (now) => now.settingsOpen,
};

export const isChosen = (id: StripEntryId, now: StripNow): boolean => CHOSEN[id](now);

export const isPane = (id: StripEntryId): id is RightPane => id === "chat" || id === "lyrics" || id === "lens";

export const lensEntryName = (lens: ProjectLens): string => (lensOf(lens) === NO_LENS ? "Lens" : `Lens: ${lensNamed(lens)}`);
