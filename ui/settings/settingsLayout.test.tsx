import { act, cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import App from "../App";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { createScriptedProvider } from "../testing/scriptedProvider";
import { declares, rule } from "../testing/themeRules";
import { SETTINGS_PANES, TEACHING_PANE } from "./settingsPanes";

afterEach(cleanup);

async function openSettings() {
  const bridge = createFakeBridge();
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  act(() => bridge.chooseSettingsFromMenu());
  const window = await screen.findByRole("dialog", { name: "Settings" });
  return { window, user: userEvent.setup() };
}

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
    expect(done.closest("footer")?.classList.contains("settings-footer")).toBe(true);
    expect(panel.compareDocumentPosition(done) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("scrolls only the pane, which may shrink below its content, so a tall pane never runs under Done", () => {
    expect(declares(".settings-window", "overflow", "hidden")).toBe(true);
    expect(declares(".settings-pane", "overflow-y", "auto")).toBe(true);
    expect(declares(".settings-pane", "min-height", "0")).toBe(true);
    expect(rule(".settings-pane")).not.toContain("140px");
    expect(declares(".settings-footer", "justify-content", "flex-end")).toBe(true);
    expect(declares(".settings-footer", "border-top", "1px solid var\\(--divider\\)")).toBe(true);
  });

  it("starts each pane at its top: switching gives a new pane", async () => {
    const { window, user } = await openSettings();
    const general = within(window).getByRole("tabpanel");

    await user.click(within(window).getByRole("tab", { name: "Claude" }));

    expect(within(window).getByRole("tabpanel")).not.toBe(general);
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
    expect(declares(".teach", "gap", "var\\(--settings-gap-inner\\)")).toBe(true);
  });

  it.each(SETTINGS_PANES.filter((pane) => pane !== TEACHING_PANE))("makes each setting on %s one group", async (pane) => {
    const { window, user } = await openSettings();
    await user.click(within(window).getByRole("tab", { name: pane }));
    await act(async () => {});

    const children = [...within(window).getByRole("tabpanel").children];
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
    expect(rule(".settings-option > .settings-hint")).toContain("var(--settings-mark)");
  });
});

describe("headings and hints", () => {
  it("puts a choice's heading on its own full line, its choices stacked below", () => {
    expect(rule(".settings-choice legend")).not.toContain("float");
    expect(declares(".settings-choice", "flex-direction", "column")).toBe(true);
  });

  it("lines every hint up on the left, so Nothing yet. is not centred", () => {
    expect(rule(".settings-hint")).not.toContain("align-self");
  });
});
