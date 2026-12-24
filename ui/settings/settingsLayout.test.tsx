import { readFileSync } from "node:fs";
import { join } from "node:path";

import { act, cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import App from "../App";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { createScriptedProvider } from "../testing/scriptedProvider";
import { declares, rule } from "../testing/themeRules";
import { SETTINGS_PANES } from "./settingsPanes";

const theme = readFileSync(join(__dirname, "..", "theme.css"), "utf8");

afterEach(cleanup);

async function openSettings() {
  const bridge = createFakeBridge();
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  act(() => bridge.chooseSettingsFromMenu());
  const window = await screen.findByRole("dialog", { name: "Settings" });
  return { window, user: userEvent.setup() };
}

const shownPane = (window: HTMLElement) => within(window).getAllByRole("tabpanel")[0];

const px = (selector: string, token: string) => {
  const found = new RegExp(`\\s${token}:\\s*(\\d+)px;`).exec(rule(selector));
  if (!found) throw new Error(`${selector} sets no ${token} in px`);
  return Number(found[1]);
};

describe("the Settings window's frame", () => {
  it("keeps Done in a footer below the pane, outside what scrolls", async () => {
    const { window } = await openSettings();

    const done = within(window).getByRole("button", { name: "Done" });
    const panel = within(window).getByRole("tabpanel");
    expect(panel.contains(done)).toBe(false);
    expect(panel.compareDocumentPosition(done) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(done.parentElement?.classList.contains("settings-footer")).toBe(true);
  });

  it("scrolls only the pane, which may shrink below its content, so a tall pane never runs under Done", () => {
    expect(declares(".settings-window", "overflow", "hidden")).toBe(true);
    expect(declares(".settings-pane", "overflow-y", "scroll")).toBe(true);
    expect(declares(".settings-pane", "min-height", "0")).toBe(true);
    expect(declares(".settings-footer", "justify-content", "flex-end")).toBe(true);
    expect(declares(".settings-footer", "border-top", "1px solid var\\(--divider\\)")).toBe(true);
  });

  it("mounts a fresh pane on each switch, so the new pane starts scrolled to its top", async () => {
    const { window, user } = await openSettings();
    const general = within(window).getByRole("tabpanel");

    await user.click(within(window).getByRole("tab", { name: "Claude" }));

    expect(within(window).getAllByRole("tabpanel")[0]).not.toBe(general);
  });
});

describe("the window behind Settings", () => {
  it("keeps its true colours: the cover over it paints nothing, while every other dialog's cover still dims", async () => {
    const { window } = await openSettings();

    const cover = window.parentElement!;
    expect(cover.classList.contains("dialog-backdrop")).toBe(true);
    expect(cover.classList.contains("leaves-the-window-true")).toBe(true);
    expect(declares(".dialog-backdrop.leaves-the-window-true", "background", "none")).toBe(true);
    expect(declares(".dialog-backdrop", "background", "rgb\\(0 0 0 / 0\\.4\\)")).toBe(true);
  });

  it("still takes clicks outside the box, which leave Settings open", async () => {
    const { window, user } = await openSettings();

    await user.click(window.parentElement!);

    expect(screen.getByRole("dialog", { name: "Settings" })).toBe(window);
  });

  it("is told from the box by an edge in the control-edge colour and a shadow, both tokens, as the dim no longer does it", () => {
    expect(declares(".settings-window", "border-color", "var\\(--border\\)")).toBe(true);
    expect(declares(".settings-window", "box-shadow", "0 12px 32px var\\(--raised-shadow\\)")).toBe(true);
    expect(rule(".settings-window")).not.toMatch(/#[0-9a-f]{3,8}\b|rgb\(/i);
  });
});

describe("one box on every pane", () => {
  it("is one size, shrinking only to fit a smaller window, and no pane widens it", async () => {
    const { window, user } = await openSettings();
    const onGeneral = window.className;

    for (const pane of SETTINGS_PANES) {
      await user.click(within(window).getByRole("tab", { name: pane }));
      expect(window.className).toBe(onGeneral);
    }
    expect(declares(".settings-window", "width", "min\\(860px, calc\\(100vw - 32px\\)\\)")).toBe(true);
    expect(declares(".settings-window", "height", "min\\(680px, calc\\(100vh - 32px\\)\\)")).toBe(true);
  });

  it("lists the panes down its left, beside the pane, at a width that does not give", async () => {
    const { window } = await openSettings();

    const list = within(window).getByRole("tablist", { name: "Panes" });
    const panel = within(window).getByRole("tabpanel");
    expect(list.getAttribute("aria-orientation")).toBe("vertical");
    expect(list.compareDocumentPosition(panel) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(declares(".settings-window", "flex-direction", "row")).toBe(true);
    expect(declares(".settings-list", "flex", "none")).toBe(true);
    expect(declares(".settings-list", "width", "200px")).toBe(true);
    expect(declares(".settings-panes", "flex-direction", "column")).toBe(true);
    expect(declares(".settings-main", "min-width", "0")).toBe(true);
  });

  it("keeps the list, the title and Done in place: the same three on every pane, none of them inside what changes", async () => {
    const { window, user } = await openSettings();
    const fixed = () => [within(window).getByRole("tablist", { name: "Panes" }), within(window).getByRole("heading", { level: 2 }), within(window).getByRole("button", { name: "Done" })];
    const onGeneral = fixed();

    for (const pane of SETTINGS_PANES) {
      await user.click(within(window).getByRole("tab", { name: pane }));
      const now = fixed();
      expect(now.map((each, at) => each === onGeneral[at])).toEqual([true, true, true]);
      expect(now.filter((each) => shownPane(window).contains(each))).toEqual([]);
    }
  });

  it("titles the box with the pane's name, and still answers to Settings", async () => {
    const { window, user } = await openSettings();

    for (const pane of SETTINGS_PANES) {
      await user.click(within(window).getByRole("tab", { name: pane }));
      expect(within(window).getByRole("heading", { level: 2 }).textContent).toBe(pane);
      expect(within(window).getByRole("tabpanel", { name: pane })).toBeTruthy();
    }
    expect(screen.getByRole("dialog", { name: "Settings" })).toBe(window);
  });

  it.each(SETTINGS_PANES)("has no second row of tabs on %s", async (pane) => {
    const { window, user } = await openSettings();
    await user.click(within(window).getByRole("tab", { name: pane }));

    expect(within(window).getAllByRole("tablist")).toHaveLength(1);
    expect(within(window).getAllByRole("tabpanel")).toHaveLength(1);
  });
});

describe("the chosen entry in the list", () => {
  it("is told by heavier words and an edge the others lack, not by its tint alone", () => {
    expect(declares(".settings-panes > button", "border", "1px solid transparent")).toBe(true);
    expect(declares(".settings-panes > button", "background", "transparent")).toBe(true);
    expect(declares('.settings-panes > button[aria-selected="true"]', "font-weight", "600")).toBe(true);
    expect(declares('.settings-panes > button[aria-selected="true"]', "border-color", "var\\(--accent\\)")).toBe(true);
    expect(declares('.settings-panes > button[aria-selected="true"]', "background", "var\\(--lit-fill\\)")).toBe(true);
  });
});

describe("the kept colour theme in the gallery", () => {
  it("is on: filled with the on fill, in its words' colour and heavier, as a switch that is on is", () => {
    expect(declares(".colour-tile", "border", "1px solid transparent")).toBe(true);
    expect(declares('.colour-tile[aria-selected="true"]', "border-color", "var\\(--on-fill\\)")).toBe(true);
    expect(declares('.colour-tile[aria-selected="true"]', "background", "var\\(--on-fill\\)")).toBe(true);
    expect(declares('.colour-tile[aria-selected="true"]', "color", "var\\(--on-text\\)")).toBe(true);
    expect(declares('.colour-tile[aria-selected="true"]', "font-weight", "600")).toBe(true);
  });

  it("is drawn with no colour written in: the picture's ground and edge are tokens", () => {
    expect(rule(".colour-theme-picture")).not.toMatch(/#[0-9a-f]{3,8}\b|rgb\(/i);
    expect(declares(".colour-theme-picture", "background", "var\\(--surface-raised\\)")).toBe(true);
  });
});

describe("SAW's own colours", () => {
  it("are also given to anything marked as showing them, so the SAW picture stays SAW's while another colour theme is on the page", () => {
    expect(theme.startsWith(".saws-own-colours,\n:root {\n")).toBe(true);
    expect(theme).toContain('\n:root[data-theme="light"] .saws-own-colours,\n:root[data-theme="light"] {\n');
  });
});

describe("Brightness", () => {
  it("fills the kept choice with the on fill, in heavier words, as the toolbar's switches that are on are", () => {
    expect(declares('.settings-choice .segmented > button[aria-pressed="true"]', "border-color", "var\\(--on-fill\\)")).toBe(true);
    expect(declares('.settings-choice .segmented > button[aria-pressed="true"]', "background", "var\\(--on-fill\\)")).toBe(true);
    expect(declares('.settings-choice .segmented > button[aria-pressed="true"]', "color", "var\\(--on-text\\)")).toBe(true);
    expect(declares('.settings-choice .segmented > button[aria-pressed="true"]', "font-weight", "600")).toBe(true);
  });
});

describe("a pane longer than the box", () => {
  it("shows that it scrolls: a thumb drawn in the control-edge colour, in a bar whose room is kept on every pane", () => {
    expect(declares(".settings-pane::-webkit-scrollbar", "width", "var\\(--settings-scroll-bar\\)")).toBe(true);
    expect(declares(".settings-pane::-webkit-scrollbar-thumb", "background-color", "var\\(--border\\)")).toBe(true);
    expect(declares(".settings-pane::-webkit-scrollbar-thumb", "background-clip", "content-box")).toBe(true);
    expect(declares(".settings-pane::-webkit-scrollbar-track", "background", "transparent")).toBe(true);
  });
});

describe("the panes' spacing", () => {
  it("has three spacing values, a control's own line closest, a setting's parts next, and settings furthest apart", () => {
    const tight = px(".settings-window", "--settings-gap-tight");
    const inner = px(".settings-window", "--settings-gap-inner");
    const between = px(".settings-window", "--settings-gap-between");
    expect(tight).toBeLessThan(inner);
    expect(inner * 2).toBeLessThanOrEqual(between);
    expect(declares(".settings-pane", "gap", "var\\(--settings-gap-between\\)")).toBe(true);
    expect(declares(".settings-group", "gap", "var\\(--settings-gap-inner\\)")).toBe(true);
    expect(declares(".settings-option", "gap", "var\\(--settings-gap-tight\\)")).toBe(true);
    expect(declares(".settings-choice", "gap", "var\\(--settings-gap-inner\\)")).toBe(true);
    expect(declares(".click-sliders", "gap", "var\\(--settings-gap-inner\\)")).toBe(true);
    expect(declares(".settings-choice + .settings-choice", "margin-top", "calc\\(var\\(--settings-gap-between\\) - var\\(--settings-gap-inner\\)\\)")).toBe(true);
  });

  it.each(SETTINGS_PANES)("makes each setting on %s one group", async (pane) => {
    const { window, user } = await openSettings();
    await user.click(within(window).getByRole("tab", { name: pane }));
    await within(window).findAllByRole(pane === "Sound" ? "slider" : pane === "Appearance" ? "option" : "checkbox");

    const children = [...shownPane(window).children];
    expect(children.length).toBeGreaterThan(0);
    expect(children.filter((child) => !child.classList.contains("settings-group")).map((child) => child.outerHTML.slice(0, 80))).toEqual([]);
  });

  it.each(["General", "Claude"])("keeps each switch and choice on %s with its own line, and the line under the label's words", async (pane) => {
    const { window, user } = await openSettings();
    await user.click(within(window).getByRole("tab", { name: pane }));
    const controls = [...(await within(window).findAllByRole("checkbox")), ...within(window).queryAllByRole("radio")];

    for (const control of controls) {
      const line = document.getElementById(control.getAttribute("aria-describedby")!)!;
      expect(control.closest(".settings-option")?.contains(line)).toBe(true);
    }
    expect(rule(".settings-option > .settings-hint")).toContain("calc(var(--settings-mark) + var(--settings-mark-gap))");
    expect(declares(".settings-window .dialog-check", "gap", "var\\(--settings-mark-gap\\)")).toBe(true);
  });
});

describe("Claude and Claude's Memory", () => {
  const named = (panel: HTMLElement) =>
    [...panel.querySelectorAll("legend, label, h3")].map((each) => (each.tagName === "LABEL" && each.querySelector("input[type=radio]") ? null : each.textContent)).filter(Boolean);

  it("puts What Claude Has Cost at the top of Claude, then Model, Effort and Cheaper Model for Small Jobs, each its own group", async () => {
    const { window, user } = await openSettings();
    await user.click(within(window).getByRole("tab", { name: "Claude" }));
    await within(window).findByRole("checkbox", { name: "Cheaper Model for Small Jobs" });

    const panel = within(window).getByRole("tabpanel", { name: "Claude" });
    expect(named(panel)).toEqual(["What Claude Has Cost", "Model", "Effort", "Cheaper Model for Small Jobs"]);
    expect([...panel.children].every((child) => child.classList.contains("settings-group"))).toBe(true);
  });

  it("holds When a Project Reopens, Remember My Preferences and What Claude Remembers on Claude's Memory, each its own group", async () => {
    const { window, user } = await openSettings();
    await user.click(within(window).getByRole("tab", { name: "Claude's Memory" }));
    await within(window).findByRole("region", { name: "What Claude remembers" });

    const panel = within(window).getByRole("tabpanel", { name: "Claude's Memory" });
    expect(named(panel)).toEqual(["When a Project Reopens", "Remember My Preferences", "What Claude Remembers"]);
    expect([...panel.children].every((child) => child.classList.contains("settings-group"))).toBe(true);
  });

  it("puts Undo Claude's Mix Changes on General, after Ask Before Discarding a Proposal", async () => {
    const { window } = await openSettings();
    const asking = await within(window).findByRole("checkbox", { name: "Ask Before Discarding a Proposal" });
    const mixUndo = await within(window).findByRole("checkbox", { name: "Undo Claude's Mix Changes" });

    expect(asking.compareDocumentPosition(mixUndo) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });
});

describe("Remember My Preferences", () => {
  it("reads as one setting with the list it speaks of", async () => {
    const { window, user } = await openSettings();
    await user.click(within(window).getByRole("tab", { name: "Claude's Memory" }));
    const remember = await within(window).findByRole("checkbox", { name: "Remember My Preferences" });
    const list = await within(window).findByRole("region", { name: "What Claude remembers" });

    const group = [...shownPane(window).children].find((child) => child.contains(remember));
    expect(group?.contains(list)).toBe(true);
  });
});

describe("headings and hints", () => {
  it("puts a choice's heading on its own full line, its choices stacked below", () => {
    expect(rule(".settings-choice > legend")).not.toContain("float");
    expect(theme).not.toMatch(/legend[^{]*\{[^}]*float/);
    expect(declares(".settings-choice", "flex-direction", "column")).toBe(true);
  });

  it("lines every hint up on the left, so Nothing yet. is not centred", () => {
    expect(rule(".settings-hint")).not.toContain("align-self");
  });
});
