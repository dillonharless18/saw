import { act, cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import App from "../App";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { createScriptedProvider } from "../testing/scriptedProvider";
import { colourThemeLine } from "../themes/colourTheme";
import { galleryColourTheme } from "../themes/gallery";

afterEach(cleanup);

type Fake = ReturnType<typeof createFakeBridge>;
type User = ReturnType<typeof userEvent.setup>;

const SWUNG = { text: "Likes swung drums", added: "2026-12-14" };
const DUSK = { name: "Dusk", line: colourThemeLine(galleryColourTheme("Sunset")!.theme!) };

function setUp(bridge: Fake) {
  bridge.remembering = true;
  bridge.preferencesKept = [SWUNG];
  bridge.wordStresses = { en: { gonna: "10" } };
  bridge.yourColourThemesKept = [DUSK];
  bridge.keptColourTheme = "Dusk";
}

async function openOn(pane: string) {
  const bridge = createFakeBridge();
  setUp(bridge);
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  act(() => bridge.chooseSettingsFromMenu());
  const window = await screen.findByRole("dialog", { name: "Settings" });
  const user = userEvent.setup();
  await user.click(within(window).getByRole("tab", { name: pane }));
  return { bridge, window, user };
}

const settingsOpen = () => screen.queryByRole("dialog", { name: "Settings" }) !== null;

interface Opened {
  name: string;
  pane: string;
  open(window: HTMLElement, user: User): Promise<void>;
  isOpen(window: HTMLElement): boolean;
  kept(window: HTMLElement): void;
}

const button = async (window: HTMLElement, name: string) => within(window).findByRole("button", { name });

const OPENED: Opened[] = [
  {
    name: "editing a preference, keeping the old words",
    pane: "Claude's Memory",
    open: async (window, user) => {
      await user.click(await button(window, "Edit Likes swung drums"));
      await user.type(within(window).getByRole("textbox", { name: "Preference" }), " a lot");
    },
    isOpen: (window) => within(window).queryByRole("textbox", { name: "Preference" }) !== null,
    kept: (window) => expect(within(window).getByRole("listitem").textContent).toContain("Likes swung drums Added"),
  },
  {
    name: "the question before a preference is deleted",
    pane: "Claude's Memory",
    open: async (window, user) => user.click(await button(window, "Delete Likes swung drums…")),
    isOpen: (window) => within(window).queryByRole("group", { name: "Delete “Likes swung drums”?" }) !== null,
    kept: (window) => expect(within(window).getByRole("listitem").textContent).toContain("Likes swung drums"),
  },
  {
    name: "the question before every preference is deleted",
    pane: "Claude's Memory",
    open: async (window, user) => user.click(await button(window, "Delete All")),
    isOpen: (window) => within(window).queryByRole("group", { name: "Delete all preferences" }) !== null,
    kept: (window) => expect(within(window).getAllByRole("listitem")).toHaveLength(1),
  },
  {
    name: "changing a word's stress, keeping the old stress",
    pane: "Word Stresses",
    open: async (window, user) => {
      await user.click(await button(window, 'Change the stress of "gonna"'));
      await user.type(within(window).getByRole("textbox", { name: 'Stress of "gonna"' }), "1");
    },
    isOpen: (window) => within(window).queryByRole("textbox", { name: 'Stress of "gonna"' }) !== null,
    kept: (window) => expect(within(window).getByRole("listitem").textContent).toBe("gonnaSTRONG · weakChangeRemove…"),
  },
  {
    name: "the question before a word stress is removed",
    pane: "Word Stresses",
    open: async (window, user) => user.click(await button(window, 'Remove "gonna"…')),
    isOpen: (window) => within(window).queryByRole("group", { name: 'Remove "gonna"?' }) !== null,
    kept: (window) => expect(within(window).getAllByRole("listitem")).toHaveLength(1),
  },
  {
    name: "the question before a language's list is cleared",
    pane: "Word Stresses",
    open: async (window, user) => user.click(await button(window, "Clear English List…")),
    isOpen: (window) => within(window).queryByRole("group", { name: "Clear the English list" }) !== null,
    kept: (window) => expect(within(window).getAllByRole("listitem")).toHaveLength(1),
  },
  {
    name: "renaming a colour theme of yours, keeping its name",
    pane: "Appearance",
    open: async (window, user) => {
      await user.click(await button(window, "Rename Dusk"));
      await user.keyboard("Evening");
    },
    isOpen: (window) => within(window).queryByRole("textbox", { name: "New name for Dusk" }) !== null,
    kept: (window) => expect(within(window).getByRole("option", { selected: true }).textContent).toBe("Dusk"),
  },
  {
    name: "the question before a colour theme of yours is deleted",
    pane: "Appearance",
    open: async (window, user) => user.click(await button(window, "Delete Dusk")),
    isOpen: (window) => within(window).queryByRole("group", { name: "Delete Dusk?" }) !== null,
    kept: (window) => expect(within(window).getByRole("option", { selected: true }).textContent).toBe("Dusk"),
  },
  {
    name: "naming a colour theme being made, which goes back to making it",
    pane: "Appearance",
    open: async (window, user) => {
      await user.click(await button(window, "Make your own…"));
      await user.click(await button(window, "Save as…"));
    },
    isOpen: (window) => within(window).queryByRole("textbox", { name: "Name for this colour theme" }) !== null,
    kept: (window) => expect(within(window).getByRole("button", { name: "Save as…" })).toBeTruthy(),
  },
];

describe("Escape in Settings", () => {
  it.each(OPENED)("cancels only $name, and a second Escape closes Settings", async ({ pane, open, isOpen, kept }) => {
    const { window, user } = await openOn(pane);
    await open(window, user);
    expect(isOpen(window)).toBe(true);

    await user.keyboard("{Escape}");

    expect(settingsOpen()).toBe(true);
    expect(isOpen(window)).toBe(false);
    kept(window);

    await user.keyboard("{Escape}");
    expect(settingsOpen()).toBe(false);
  });

  it("empties a word being added and leaves Settings open; with nothing typed it closes Settings", async () => {
    const { window, user } = await openOn("Word Stresses");
    const word = await within(window).findByRole<HTMLInputElement>("textbox", { name: "English word to add" });
    await user.type(word, "yeah");

    await user.keyboard("{Escape}");

    expect(settingsOpen()).toBe(true);
    expect(word.value).toBe("");
    await user.keyboard("{Escape}");
    expect(settingsOpen()).toBe(false);
  });
});
