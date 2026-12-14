import { cleanup, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { KeyView, ProjectView } from "./bridge";
import { createFakeBridge } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { openProposal, pressKey, project, useFixedRollSize } from "./testing/rollFixture";
import { declares, declaresWhen, token } from "./testing/themeRules";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const cMinor: KeyView = { root: 0, scale: "minor", pitchClasses: [0, 2, 3, 5, 7, 8, 10] };

const WIDE = "(min-width: 2400px)";
const TRANSPORT_WORD = '.toolbar-zone[aria-label="Transport"] > p';

const ZONES = ["Transport", "Recording", "Input", "Editing", "Project", "MIDI keyboard"] as const;

const nameOf = (element: Element) =>
  element.tagName === "BUTTON" ? element.firstChild?.textContent : (element.getAttribute("aria-label") ?? element.textContent);

const controlsIn = (zone: HTMLElement) =>
  [...zone.querySelectorAll("button, select, input, p, [role=status]")].map(nameOf);

const zone = (name: string) => screen.getByRole("group", { name });

const toolbar = () => zone("Transport").closest("header")!;

const zonesNow = () => Object.fromEntries(ZONES.map((name) => [name, controlsIn(zone(name))]));

async function renderToolbar(start: ProjectView) {
  await renderLoaded(<App bridge={createFakeBridge(start)} />);
}

describe("the toolbar's zones", () => {
  it("hold transport · recording · input · editing · project · MIDI keyboard, each in the decided order", async () => {
    await renderToolbar({ ...project, key: cMinor });

    expect(zonesNow()).toEqual({
      Transport: ["Play", "Record", "Stopped"],
      Recording: ["Cycle", "Metronome", "Count-in"],
      Input: ["Keyboard", "Voice", "Snap"],
      Editing: ["Pencil", "Fit", "Grid"],
      Project: ["Key", "Scale", "Time signature", "Bars", "Tempo"],
      "MIDI keyboard": ["MIDI keyboard"],
    });
  });

  it("are in that order in the header", async () => {
    await renderToolbar(project);
    const zones = ZONES.map(zone);

    for (const each of zones) expect(each.closest("header")).toBe(toolbar());
    for (const [earlier, later] of zones.slice(1).map((each, at) => [zones[at], each])) {
      expect(earlier.compareDocumentPosition(later) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    }
  });

  it("keep the same controls when a proposal is open as when none is", async () => {
    await renderToolbar(project);
    const without = zonesNow();
    cleanup();

    await renderToolbar({ ...project, proposal: openProposal });

    expect(zonesNow()).toEqual(without);
  });
});

describe("the toolbar's reserved slots", () => {
  it("hold the proposal's pill in the status slot, out of every zone", async () => {
    await renderToolbar({ ...project, proposal: openProposal });
    const pill = screen.getByRole("status", { name: "Now hearing" });

    expect(pill.closest(".toolbar-slot")).toBe(screen.getByRole("group", { name: "Status" }));
    for (const name of ZONES) expect(zone(name).contains(pill)).toBe(false);
  });

  it("hold the selected notes' count, readout and velocity in the selection slot", async () => {
    await renderToolbar(project);
    await pressKey("a", { metaKey: true });
    const slot = screen.getByRole("group", { name: "Selection" });

    expect(slot.classList.contains("toolbar-slot")).toBe(true);
    expect(within(slot).getByText("2 notes selected")).toBeTruthy();
    expect(within(slot).getByRole("status", { name: "Selected notes" })).toBeTruthy();
    expect(within(slot).getByLabelText("Velocity")).toBeTruthy();
  });

  it("take the free space of their row, and their content never widens them", () => {
    expect(declares(".toolbar-slot", "flex", "1 1 0")).toBe(true);
    expect(declares(".toolbar-slot", "min-width", "0")).toBe(true);
    expect(declares(".toolbar-slot", "overflow", "hidden")).toBe(true);
  });

  it("sit between zones that keep their own size and never split", () => {
    expect(declares(".toolbar-zone", "flex", "none")).toBe(true);
    expect(declares(".toolbar-zone", "flex-wrap", "nowrap")).toBe(true);
  });
});

describe("the toolbar's rows", () => {
  it("are two planned rows, the second starting at Editing", async () => {
    await renderToolbar(project);
    const rows = [...toolbar().querySelectorAll(":scope > .toolbar-row")];

    expect(rows).toHaveLength(2);
    expect(rows[0].contains(zone("Transport"))).toBe(true);
    expect(rows[1].firstElementChild).toBe(zone("Editing"));
    expect(declares(".toolbar", "flex-direction", "column")).toBe(true);
  });

  it("join into one row in a window wide enough for every zone and the pill", () => {
    expect(declaresWhen(WIDE, ".toolbar", "flex-direction", "row")).toBe(true);
    expect(declaresWhen(WIDE, ".toolbar-row", "display", "contents")).toBe(true);
  });

  it("keep their height when a taller control appears", () => {
    expect(token(".toolbar-row", "min-height")).toBe("--toolbar-row-height");
  });
});

describe("the transport word", () => {
  it("keeps the width of its longest word, so Playing or Count-in moves no switch", () => {
    expect(declares(TRANSPORT_WORD, "min-width", "10ch")).toBe(true);
  });
});
