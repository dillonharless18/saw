import { cleanup, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import { createFakeBridge } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { declares, rule } from "./testing/themeRules";
import { project, useFixedRollSize } from "./testing/rollFixture";

beforeEach(useFixedRollSize);
beforeEach(() => localStorage.clear());
afterEach(cleanup);

const button = (name: string) => screen.getByRole("button", { name });

describe("the toolbar's keys", () => {
  it.each([
    ["Play", "Space"],
    ["Record", "R"],
    ["Cycle", "C"],
    ["Metronome", "K"],
    ["Pencil", "P"],
    ["Fit", "F"],
  ])("%s shows its key, %s, quietly, and its tooltip names it", async (name, key) => {
    await renderLoaded(<App bridge={createFakeBridge(project)} />);
    const shown = button(name);
    expect(shown.textContent).toBe(`${name}${key}`);
    expect(shown.querySelector(".toolbar-key")?.textContent).toBe(key);
    expect(shown.getAttribute("aria-keyshortcuts")).toBe(key);
    expect(shown.title).toMatch(new RegExp(`\\(${key}\\)$`));
  });

  it.each(["Count-in", "Snap"])("%s has no key, so shows none", async (name) => {
    await renderLoaded(<App bridge={createFakeBridge(project)} />);
    expect(button(name).querySelector(".toolbar-key")).toBeNull();
    expect(button(name).hasAttribute("aria-keyshortcuts")).toBe(false);
  });

  it("are in muted text, but in the words' own colour on the main action and on a switch that is on", () => {
    expect(declares(".toolbar-key", "color", "var\\(--text-muted\\)")).toBe(true);
    expect(declares("button.primary .toolbar-key", "color", "inherit")).toBe(true);
    expect(declares('.toolbar-switch[aria-pressed="true"] .toolbar-key', "color", "inherit")).toBe(true);
    expect(rule("button.primary .toolbar-key")).not.toMatch(/opacity/);
  });
});
