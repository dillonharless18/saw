import { readFileSync } from "node:fs";
import { join } from "node:path";
import { cleanup, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { KeyView, ProjectView } from "./bridge";
import { createFakeBridge } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const cMajor: KeyView = { root: 0, scale: "major", pitchClasses: [0, 2, 4, 5, 7, 9, 11] };

const theme = readFileSync(join(__dirname, "theme.css"), "utf8");

const rule = (selector: string) => {
  const at = theme.search(new RegExp(`\\n${selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}(,| \\{)`));
  expect(at).toBeGreaterThan(-1);
  return theme.slice(at, theme.indexOf("}", at));
};

const declares = (body: string, property: string, value: string) => new RegExp(`\\s${property}:\\s*${value.replace(/[()]/g, "\\$&")};`).test(body);

async function toolbar(start: ProjectView = project) {
  await renderLoaded(<App bridge={createFakeBridge(start)} />);
  return screen.getByRole("button", { name: "Metronome" }).closest("header")!;
}

describe("the toolbar's switches", () => {
  it("are every pressable button in the toolbar, each drawn as a toolbar switch", async () => {
    const buttons = within(await toolbar()).getAllByRole("button");
    const switches = buttons.filter((b) => b.hasAttribute("aria-pressed"));

    expect(switches.map((b) => b.firstChild?.textContent)).toEqual(expect.arrayContaining(["Metronome", "Snap", "Keyboard", "Voice", "Pencil"]));
    for (const each of switches) expect(each.classList.contains("toolbar-switch")).toBe(true);
    for (const each of buttons.filter((b) => !b.hasAttribute("aria-pressed"))) expect(each.classList.contains("toolbar-switch")).toBe(false);
  });

  it("include Snap to key while recording from Voice, with a key and without one", async () => {
    for (const key of [cMajor, null]) {
      const bar = within(await toolbar({ ...project, recordInput: "voice", key }));
      expect(bar.getByRole("button", { name: "Snap to key" }).classList.contains("toolbar-switch")).toBe(true);
      cleanup();
    }
  });

  it("have an edge when off, and keep the accent edge and fill when on", () => {
    const off = rule('.toolbar-switch[aria-pressed="false"]');
    expect(declares(off, "border-color", "var(--switch-off-border)")).toBe(true);
    expect(declares(off, "color", "var(--text)")).toBe(true);

    const on = rule('.toolbar-switch[aria-pressed="true"]');
    expect(declares(on, "border-color", "var(--accent)")).toBe(true);
    expect(declares(on, "background", "var(--lit-fill)")).toBe(true);
  });
});

describe("the toolbar's actions", () => {
  it("draws Record and Fit as tool buttons, keeping the ordinary button's fill and border, not as quiet words or switches", async () => {
    const bar = within(await toolbar());

    for (const name of ["Record", "Fit"]) {
      const action = bar.getByRole("button", { name });
      expect(action.classList.contains("tool")).toBe(true);
      expect(action.classList.contains("quiet")).toBe(false);
      expect(action.hasAttribute("aria-pressed")).toBe(false);
    }
    expect(rule("button.tool")).not.toContain("background");
    expect(rule("button.tool")).not.toContain("border");
  });
});

describe("Keyboard and Voice", () => {
  it("are one joined control with one lit side", async () => {
    const group = within(await toolbar()).getByRole("group", { name: "Record from" });

    expect(group.classList.contains("segmented")).toBe(true);
    const lit = within(group)
      .getAllByRole("button")
      .filter((b) => b.getAttribute("aria-pressed") === "true");
    expect(lit.map((b) => b.textContent)).toEqual(["Keyboard"]);
  });

  it("share their inner edge and square their inner corners", () => {
    expect(declares(rule(".segmented > button"), "border-radius", "0")).toBe(true);
    expect(declares(rule(".segmented > button + button"), "margin-left", "-1px")).toBe(true);
    expect(declares(rule(".segmented > button:first-child"), "border-radius", "6px 0 0 6px")).toBe(true);
    expect(declares(rule(".segmented > button:last-child"), "border-radius", "0 6px 6px 0")).toBe(true);
    expect(declares(rule('.segmented > button[aria-pressed="true"]'), "z-index", "1")).toBe(true);
    expect(declares(rule(".segmented > button:focus-visible"), "z-index", "2")).toBe(true);
  });
});
