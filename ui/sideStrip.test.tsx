import { act, cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import App from "./App";
import { STRIP_ENTRIES } from "./strip/stripEntries";
import { chatMoreButton, chooseFromChatMenu } from "./testing/chatMenu";
import { createFakeBridge } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { project } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";
import { rule } from "./testing/themeRules";

afterEach(cleanup);

async function renderApp(apiKey: string | null = "test-key") {
  const bridge = createFakeBridge();
  bridge.apiKey = apiKey;
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  return { bridge, user: userEvent.setup() };
}

const strip = () => within(screen.getByRole("navigation", { name: "Panels" }));
const icon = (name: string | RegExp) => strip().getByRole("button", { name });
const pressed = () =>
  strip()
    .getAllByRole("button")
    .filter((button) => button.getAttribute("aria-pressed") === "true")
    .map((button) => button.getAttribute("aria-label"));
const chat = () => screen.getByRole("complementary", { name: "Chat" });
const optionCommand = (digit: number) => `{Meta>}{Alt>}[Digit${digit}]{/Alt}{/Meta}`;

describe("the strip on the right edge", () => {
  it("lies outside the chat and the mixer, last in the workspace, at the window's edge", async () => {
    await renderApp();

    const nav = screen.getByRole("navigation", { name: "Panels" });
    expect(chat().contains(nav)).toBe(false);
    expect(nav.parentElement?.classList.contains("workspace")).toBe(true);
    expect(nav.parentElement?.lastElementChild).toBe(nav);
  });

  it("has Chat, Lyrics, Lens, Teach Your Sounds and the gear, each with a hover name that gives its key, Chat chosen at first", async () => {
    await renderApp();

    expect(strip().getAllByRole("button").map((button) => [button.getAttribute("aria-label"), button.title])).toEqual(
      STRIP_ENTRIES.map((entry): unknown[] => [entry.name, expect.stringMatching(/\((⌥⌘\d|⌘,)\)$/)]),
    );
    expect(pressed()).toEqual(["Chat"]);
  });

  it("shows the Lyrics list and the Lenses from their icons, one at a time, and Chat brings the chat back", async () => {
    const { user } = await renderApp();

    await user.click(icon("Lyrics"));
    expect(screen.getByRole("region", { name: "Lyrics list" })).toBeTruthy();
    expect(pressed()).toEqual(["Lyrics"]);

    await user.click(icon("Lens"));
    expect(screen.getByRole("region", { name: "Lenses" })).toBeTruthy();
    expect(screen.queryByRole("region", { name: "Lyrics list" })).toBeNull();
    expect(pressed()).toEqual(["Lens"]);

    await user.click(icon("Lens"));
    expect(pressed()).toEqual(["Lens"]);

    await user.click(icon("Chat"));
    expect(screen.queryByRole("region", { name: "Lenses" })).toBeNull();
    expect(screen.getByLabelText("Ask Claude")).toBeTruthy();
    expect(pressed()).toEqual(["Chat"]);
  });

  it("is reached by ⌥⌘1 to ⌥⌘4, from the chat's box too", async () => {
    const { user } = await renderApp();

    await user.click(screen.getByLabelText("Ask Claude"));
    await user.keyboard(optionCommand(2));
    expect(pressed()).toEqual(["Lyrics"]);
    await user.keyboard(optionCommand(3));
    expect(pressed()).toEqual(["Lens"]);
    await user.keyboard(optionCommand(1));
    expect(pressed()).toEqual(["Chat"]);
    await user.keyboard(optionCommand(4));
    expect(await screen.findByRole("dialog", { name: "Teach Your Sounds" })).toBeTruthy();
    expect(pressed()).toEqual(["Chat", "Teach Your Sounds"]);
  });

  it("opens Teach Your Sounds' window from its icon, and Settings from the gear, which shows chosen while it is open", async () => {
    const { user } = await renderApp();

    await user.click(icon("Teach Your Sounds"));
    expect(await screen.findByRole("dialog", { name: "Teach Your Sounds" })).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Close Teach Your Sounds" }));

    await user.click(icon("Settings"));
    expect(await screen.findByRole("dialog", { name: "Settings" })).toBeTruthy();
    expect(pressed()).toEqual(["Chat", "Settings"]);
  });

  it("still opens Settings from the menu, the way ⌘, does", async () => {
    const { bridge } = await renderApp();

    act(() => bridge.chooseSettingsFromMenu());
    expect(await screen.findByRole("dialog", { name: "Settings" })).toBeTruthy();
  });

  it("names the lens picked to a screen reader, and keeps the word under the icon Lens", async () => {
    await renderLoaded(<App bridge={createFakeBridge({ ...project, lens: "jazz" })} createProvider={() => createScriptedProvider()} />);

    expect(icon("Lens: Jazz").textContent).toBe("Lens");
  });
});

describe("the chat's header", () => {
  const headerParts = () => [...chat().querySelector("header")!.children].map((part) => part.getAttribute("aria-label") ?? part.textContent);

  it("holds only Claude and its More button, with or without a key, so nothing moves when the key is set", async () => {
    await renderApp(null);
    const before = headerParts();
    cleanup();
    await renderApp();

    expect(before).toEqual(["Claude", "More"]);
    expect(headerParts()).toEqual(["Claude", "More"]);
  });

  it("keeps Clear chat and API key… in the More menu, named in its hover words", async () => {
    const { user } = await renderApp();

    expect(chatMoreButton().title).toBe("Clear chat, API key…");
    await user.click(chatMoreButton());
    expect(screen.getAllByRole("menuitem").map((item) => item.textContent)).toEqual(["Clear chat", "API key…"]);
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("menu")).toBeNull();
    expect(document.activeElement).toBe(chatMoreButton());

    await chooseFromChatMenu(user, "API key…");
    expect(screen.getByRole("button", { name: "Keep the current API key" })).toBeTruthy();
  });

  it("closes its menu on a second press of More", async () => {
    const { user } = await renderApp();

    await user.click(chatMoreButton());
    await user.click(chatMoreButton());
    expect(screen.queryByRole("menu")).toBeNull();
  });
});

describe("the strip's look", () => {
  it("is 60 pixels wide, and tells the chosen icon by its edge and its bold name as well as its colour", () => {
    expect(rule(".side-strip")).toMatch(/\swidth: 60px;/);
    const chosen = rule('.side-strip button[aria-pressed="true"]');
    expect(chosen).toMatch(/border-color: var\(--accent\);/);
    expect(chosen).toMatch(/font-weight: 600;/);
    expect(rule(".side-strip button")).toMatch(/border: 1px solid transparent;/);
  });
});
