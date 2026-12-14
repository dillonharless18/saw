import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import App from "../App";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { createScriptedProvider } from "../testing/scriptedProvider";

afterEach(cleanup);

type Fake = ReturnType<typeof createFakeBridge>;

async function openSettings(setUp: (bridge: Fake) => void = () => {}) {
  const bridge = createFakeBridge();
  setUp(bridge);
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  act(() => bridge.chooseSettingsFromMenu());
  const window = await screen.findByRole("dialog", { name: "Settings" });
  return { bridge, window, user: userEvent.setup() };
}

const checkbox = (window: HTMLElement, name: string) => within(window).findByRole<HTMLInputElement>("checkbox", { name });

describe("the Settings window", () => {
  it("opens from SAW ▸ Settings… on the General pane", async () => {
    const { window } = await openSettings();

    const tabs = within(window).getAllByRole("tab");
    expect(tabs.map((tab) => tab.textContent)).toEqual(["General", "Claude", "AI Apps"]);
    expect(within(window).getByRole("tab", { selected: true }).textContent).toBe("General");
    expect(within(window).getByRole("tabpanel", { name: "General" })).toBeTruthy();
  });

  it("is one window: choosing Settings again keeps it and brings it to the front, with the focus in it", async () => {
    const { bridge, window, user } = await openSettings();
    await user.click(within(window).getByRole("tab", { name: "Claude" }));
    (document.activeElement as HTMLElement).blur();

    act(() => bridge.chooseSettingsFromMenu());

    expect(screen.getAllByRole("dialog", { name: "Settings" })).toHaveLength(1);
    expect(within(window).getByRole("tab", { selected: true }).textContent).toBe("Claude");
    await waitFor(() => expect(window.contains(document.activeElement)).toBe(true));
  });

  it("closes with Done and with Escape", async () => {
    const { bridge, window, user } = await openSettings();

    await user.click(within(window).getByRole("button", { name: "Done" }));
    expect(screen.queryByRole("dialog", { name: "Settings" })).toBeNull();

    act(() => bridge.chooseSettingsFromMenu());
    await screen.findByRole("dialog", { name: "Settings" });
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: "Settings" })).toBeNull();
  });
});

describe("General: Ask Before Discarding a Proposal", () => {
  it("shows the setting as kept and sets it", async () => {
    const { bridge, window, user } = await openSettings((fake) => {
      fake.asking = false;
    });
    const box = await checkbox(window, "Ask Before Discarding a Proposal");
    await waitFor(() => expect(box.checked).toBe(false));

    await user.click(box);

    expect(bridge.settingAskingCalls).toEqual([true]);
    await waitFor(() => expect(box.checked).toBe(true));
  });

  it("shows a change made elsewhere, such as the discard prompt's Don't ask again", async () => {
    const { bridge, window } = await openSettings();
    const box = await checkbox(window, "Ask Before Discarding a Proposal");
    await waitFor(() => expect(box.checked).toBe(true));

    act(() => bridge.askingChangeHeard(false));

    expect(box.checked).toBe(false);
  });
});

describe("Claude: Undo Claude's Mix Changes", () => {
  it("shows the setting as kept and sets it", async () => {
    const { bridge, window, user } = await openSettings((fake) => {
      fake.mixUndo = true;
    });
    await user.click(within(window).getByRole("tab", { name: "Claude" }));
    const box = await checkbox(window, "Undo Claude's Mix Changes");
    await waitFor(() => expect(box.checked).toBe(true));

    await user.click(box);

    expect(bridge.settingMixUndoCalls).toEqual([false]);
    await waitFor(() => expect(box.checked).toBe(false));
  });

  it("stays as it was and says why when the setting cannot be kept", async () => {
    const { window, user } = await openSettings((fake) => {
      fake.setUndoingClaudesMixChanges = () => Promise.reject("SAW could not keep this setting for the next launch: disk full");
    });
    await user.click(within(window).getByRole("tab", { name: "Claude" }));
    const box = await checkbox(window, "Undo Claude's Mix Changes");

    await user.click(box);

    expect((await within(window).findByRole("alert")).textContent).toBe("SAW could not keep this setting for the next launch: disk full");
    expect(box.checked).toBe(false);
  });

  it("says what it does when the read fails", async () => {
    const { window, user } = await openSettings((fake) => {
      fake.undoingClaudesMixChanges = () => Promise.reject(new Error("the settings file could not be read"));
    });
    await user.click(within(window).getByRole("tab", { name: "Claude" }));

    expect((await within(window).findByRole("alert")).textContent).toContain("the settings file could not be read");
  });
});

describe("AI Apps: Let AI Apps Connect and the apps allowed", () => {
  it("holds the switch, set as kept, and the apps allowed", async () => {
    const { window, user } = await openSettings((fake) => {
      fake.aiAppsNow = { ...fake.aiAppsNow, on: true, apps: [{ name: "Cursor", connected: false }] };
    });
    await user.click(within(window).getByRole("tab", { name: "AI Apps" }));

    expect((await checkbox(window, "Let AI Apps Connect")).checked).toBe(true);
    expect(within(window).getByRole("button", { name: "Take Back Cursor" })).toBeTruthy();
  });
});

describe("the keyboard and a screen reader", () => {
  it("move between panes with the arrow keys, and Tab reaches the pane's switch and Done", async () => {
    const { window, user } = await openSettings();
    await checkbox(window, "Ask Before Discarding a Proposal");
    within(window).getByRole("tab", { name: "General" }).focus();

    await user.keyboard("{ArrowRight}");
    expect(document.activeElement).toBe(within(window).getByRole("tab", { name: "Claude" }));
    expect(within(window).getByRole("tabpanel", { name: "Claude" })).toBeTruthy();
    const box = await checkbox(window, "Undo Claude's Mix Changes");

    await user.tab();
    expect(document.activeElement).toBe(box);
    await user.tab();
    expect(document.activeElement).toBe(within(window).getByRole("button", { name: "Done" }));
  });

  it("give every pane's switch a name read aloud", async () => {
    const { window, user } = await openSettings();

    for (const [pane, name] of [
      ["General", "Ask Before Discarding a Proposal"],
      ["Claude", "Undo Claude's Mix Changes"],
      ["AI Apps", "Let AI Apps Connect"],
    ]) {
      await user.click(within(window).getByRole("tab", { name: pane }));
      expect(await checkbox(window, name)).toBeTruthy();
    }
  });
});
