import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import App from "./App";
import type { StripKept } from "./strip/stripChoice";
import { createFakeBridge } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { createScriptedProvider } from "./testing/scriptedProvider";

afterEach(cleanup);

type FakeBridge = ReturnType<typeof createFakeBridge>;

async function renderApp(kept: StripKept = []) {
  const bridge = createFakeBridge();
  bridge.apiKey = "test-key";
  bridge.keptStrip = kept;
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  return { bridge, user: userEvent.setup() };
}

const nav = () => screen.getByRole("navigation", { name: "Panels" });
const iconsOnStrip = () => within(nav()).queryAllByRole("button").map((button) => button.getAttribute("aria-label"));
const sheet = () => screen.getByRole("dialog", { name: "Customize Strip" });
const checkbox = (name: string) => within(sheet()).getByRole<HTMLInputElement>("checkbox", { name });
const optionCommand = (digit: number) => `{Meta>}{Alt>}[Digit${digit}]{/Alt}{/Meta}`;
const pressedOnStrip = () =>
  within(nav())
    .queryAllByRole("button")
    .filter((button) => button.getAttribute("aria-pressed") === "true")
    .map((button) => button.getAttribute("aria-label"));

async function openByRightClick(user: ReturnType<typeof userEvent.setup>) {
  fireEvent.contextMenu(nav(), { clientX: 1150, clientY: 300 });
  await user.click(within(screen.getByRole("menu", { name: "Strip" })).getByRole("menuitem", { name: "Customize Strip…" }));
  return sheet();
}

async function openFromTheViewMenu(bridge: FakeBridge) {
  act(() => bridge.chooseCustomizeStripFromMenu());
  return screen.findByRole("dialog", { name: "Customize Strip" });
}

describe("Customize Strip", () => {
  it("opens from the strip's right-click menu, as the toolbar's does, and from View ▸ Customize Strip…", async () => {
    const { bridge, user } = await renderApp();

    await openByRightClick(user);
    await user.click(within(sheet()).getByRole("button", { name: "Done" }));
    expect(screen.queryByRole("dialog", { name: "Customize Strip" })).toBeNull();

    await openFromTheViewMenu(bridge);
  });

  it("lists every icon, ticked, at the top and the foot, each saying its other way in", async () => {
    const { bridge } = await renderApp();
    await openFromTheViewMenu(bridge);

    const places = within(sheet()).getAllByRole("group");
    expect(places.map((place) => place.querySelector("legend")?.textContent)).toEqual(["Top", "Foot"]);
    const boxes = within(sheet()).getAllByRole<HTMLInputElement>("checkbox");
    expect(boxes.map((box) => box.labels?.[0]?.textContent?.trim())).toEqual(["Chat", "Lyrics", "Lens", "Teach Your Sounds", "Settings"]);
    expect(boxes.every((box) => box.checked)).toBe(true);
    expect(within(sheet()).getByText("⌥⌘4 or View ▸ Teach Your Sounds…")).toBeTruthy();
    expect(within(sheet()).getByRole<HTMLButtonElement>("button", { name: "Restore Defaults" }).disabled).toBe(true);
  });

  it("takes an icon off the strip, keeps the choice for SAW, says how the icon's pane still opens, and its key still opens it", async () => {
    const { bridge, user } = await renderApp();
    await openFromTheViewMenu(bridge);

    await user.click(checkbox("Lyrics"));

    expect(bridge.settingStripCalls.at(-1)).toEqual([
      { id: "chat", shown: true },
      { id: "lyrics", shown: false },
      { id: "lens", shown: true },
      { id: "teachSounds", shown: true },
      { id: "settings", shown: true },
    ]);
    expect(iconsOnStrip()).toEqual(["Chat", "Lens", "Teach Your Sounds", "Settings"]);
    expect(within(sheet()).getByText("Off the strip: ⌥⌘2")).toBeTruthy();

    await user.click(within(sheet()).getByRole("button", { name: "Done" }));
    await user.keyboard(optionCommand(2));
    expect(screen.getByRole("region", { name: "Lyrics list" })).toBeTruthy();
    expect(pressedOnStrip()).toEqual([]);
  });

  it("puts an icon back where it was", async () => {
    const { bridge, user } = await renderApp([{ id: "lens", shown: false }]);
    expect(iconsOnStrip()).toEqual(["Chat", "Lyrics", "Teach Your Sounds", "Settings"]);
    await openFromTheViewMenu(bridge);

    await user.click(checkbox("Lens"));

    expect(iconsOnStrip()).toEqual(["Chat", "Lyrics", "Lens", "Teach Your Sounds", "Settings"]);
  });

  it("moves an icon with its Move buttons by pointer, and by keyboard with the focus staying on the button pressed", async () => {
    const { bridge, user } = await renderApp();
    await openFromTheViewMenu(bridge);

    await user.click(within(sheet()).getByRole("button", { name: "Move Lens up" }));
    expect(iconsOnStrip()).toEqual(["Chat", "Lens", "Lyrics", "Teach Your Sounds", "Settings"]);

    within(sheet()).getByRole("button", { name: "Move Chat down" }).focus();
    await user.keyboard("{Enter}");
    expect(iconsOnStrip()).toEqual(["Lens", "Chat", "Lyrics", "Teach Your Sounds", "Settings"]);
    expect(document.activeElement).toBe(within(sheet()).getByRole("button", { name: "Move Chat down" }));
    await user.keyboard("{Enter}{Enter}");
    expect(iconsOnStrip()).toEqual(["Lens", "Lyrics", "Teach Your Sounds", "Chat", "Settings"]);
    expect(within(sheet()).getByRole<HTMLButtonElement>("button", { name: "Move Chat down" }).disabled).toBe(true);
    expect(document.activeElement).toBe(within(sheet()).getByRole("button", { name: "Move Chat up" }));
  });

  it("leaves each icon's key with its own pane wherever the icon sits", async () => {
    const { bridge, user } = await renderApp([
      { id: "lens", shown: true },
      { id: "lyrics", shown: true },
      { id: "chat", shown: true },
      { id: "teachSounds", shown: true },
      { id: "settings", shown: true },
    ]);
    expect(iconsOnStrip()).toEqual(["Lens", "Lyrics", "Chat", "Teach Your Sounds", "Settings"]);

    await user.keyboard(optionCommand(2));
    expect(pressedOnStrip()).toEqual(["Lyrics"]);
    await user.keyboard(optionCommand(3));
    expect(pressedOnStrip()).toEqual(["Lens"]);
    expect(bridge.settingStripCalls).toEqual([]);
  });

  it("leaves the pane that shows as it is when its icon comes off, with no icon chosen, and its Back to chat still works", async () => {
    const { bridge, user } = await renderApp();
    await user.click(within(nav()).getByRole("button", { name: "Lens" }));
    await openFromTheViewMenu(bridge);

    await user.click(checkbox("Lens"));
    await user.click(within(sheet()).getByRole("button", { name: "Done" }));

    expect(screen.getByRole("region", { name: "Lenses" })).toBeTruthy();
    expect(pressedOnStrip()).toEqual([]);

    await user.click(screen.getByRole("button", { name: /Back to chat/ }));
    expect(pressedOnStrip()).toEqual(["Chat"]);
  });

  it("puts the starting set back in one step", async () => {
    const { bridge, user } = await renderApp([
      { id: "settings", shown: false },
      { id: "lens", shown: true },
      { id: "chat", shown: false },
    ]);
    await openFromTheViewMenu(bridge);

    await user.click(within(sheet()).getByRole("button", { name: "Restore Defaults" }));

    expect(iconsOnStrip()).toEqual(["Chat", "Lyrics", "Lens", "Teach Your Sounds", "Settings"]);
    expect(within(sheet()).getByRole<HTMLButtonElement>("button", { name: "Restore Defaults" }).disabled).toBe(true);
  });

  it("keeps the strip's width and its right-click menu with every icon taken off", async () => {
    const { bridge, user } = await renderApp();
    await openFromTheViewMenu(bridge);
    for (const name of ["Chat", "Lyrics", "Lens", "Teach Your Sounds", "Settings"]) await user.click(checkbox(name));
    await user.click(within(sheet()).getByRole("button", { name: "Done" }));

    expect(iconsOnStrip()).toEqual([]);
    await openByRightClick(user);
  });

  it("survives a restart: a SAW opened afresh shows the strip as it was left", async () => {
    const first = await renderApp();
    await openFromTheViewMenu(first.bridge);
    await first.user.click(checkbox("Teach Your Sounds"));
    await first.user.click(within(sheet()).getByRole("button", { name: "Move Lens up" }));
    const kept = first.bridge.keptStrip;
    cleanup();

    await renderApp(kept);

    await waitFor(() => expect(iconsOnStrip()).toEqual(["Chat", "Lens", "Lyrics", "Settings"]));
  });

  it("does not open while another dialog is up", async () => {
    const { bridge } = await renderApp();
    act(() => bridge.chooseSettingsFromMenu());
    await screen.findByRole("dialog", { name: /Settings/ });

    act(() => bridge.chooseCustomizeStripFromMenu());

    expect(screen.queryByRole("dialog", { name: "Customize Strip" })).toBeNull();
  });
});
