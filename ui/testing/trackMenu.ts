import { fireEvent, screen, within } from "@testing-library/react";

import { ON_OTHERS_WORDS, OTHERS_HERE_WORDS } from "../notesBehindWords";

type ExportItem = "Export Track as MIDI…" | "Export for Synthesizer V…" | "Export for Vocaloid…";

export type TrackMenuItem = "Duplicate" | "Delete" | ExportItem | "Bounce to Audio" | "On others" | "Others here";

const WORDS: Record<TrackMenuItem, string> = {
  Duplicate: "Duplicate",
  Delete: "Delete",
  "Export Track as MIDI…": "Export Track as MIDI…",
  "Export for Synthesizer V…": "Export for Synthesizer V…",
  "Export for Vocaloid…": "Export for Vocaloid…",
  "Bounce to Audio": "Bounce to Audio",
  "On others": ON_OTHERS_WORDS,
  "Others here": OTHERS_HERE_WORDS,
};

const tracksNav = () => screen.queryByRole("navigation", { name: "Tracks" }) ?? document.body;

const nameButton = (track: string) => within(tracksNav()).getByRole("button", { name: track });

export function openTrackMenu(track: string): HTMLElement {
  fireEvent.contextMenu(nameButton(track));
  return screen.getByRole("menu", { name: track });
}

export const trackMenuOf = (track: string) => screen.queryByRole("menu", { name: track });

const roleOf = (item: TrackMenuItem) => (item === "On others" || item === "Others here" ? "menuitemcheckbox" : "menuitem");

const openMenu = (track: string) => within(trackMenuOf(track) ?? openTrackMenu(track));

export const trackMenuItem = (track: string, item: TrackMenuItem) =>
  openMenu(track).getByRole(roleOf(item), { name: WORDS[item] }) as HTMLButtonElement;

export const queryTrackMenuItem = (track: string, item: TrackMenuItem) =>
  openMenu(track).queryByRole(roleOf(item), { name: WORDS[item] }) as HTMLButtonElement | null;

export function chooseFromTrackMenu(track: string, item: TrackMenuItem) {
  fireEvent.click(trackMenuItem(track, item));
}

export type HeadSwitch = "On others" | "Others here";

const rowOf = (track: string) => nameButton(track).closest("li") as HTMLElement;

export const queryTrackHeadSwitch = (track: string, which: HeadSwitch) =>
  within(rowOf(track)).queryByRole("button", { name: WORDS[which] }) as HTMLButtonElement | null;

export const trackHeadSwitch = (track: string, which: HeadSwitch) =>
  within(rowOf(track)).getByRole("button", { name: WORDS[which] }) as HTMLButtonElement;
