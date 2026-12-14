import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ProjectView } from "./bridge";
import { createFakeBridge } from "./testing/fakeBridge";
import { shownAsEdited, untilShownAsEdited } from "./testing/projectTitle";
import { renderLoaded } from "./testing/renderLoaded";
import { openProposal, pressKey, project, useFixedRollSize } from "./testing/rollFixture";
import { TOOLBAR_ITEMS, labelOf } from "./toolbar/toolbarItems";

beforeEach(useFixedRollSize);
afterEach(cleanup);

async function renderApp(start: ProjectView = project) {
  const bridge = createFakeBridge(start);
  await renderLoaded(<App bridge={bridge} />);
  return { bridge, user: userEvent.setup() };
}

const sheet = () => screen.getByRole("dialog", { name: "Customize Toolbar" });
const checkbox = (name: string) => within(sheet()).getByRole<HTMLInputElement>("checkbox", { name });
const toolbar = () => screen.getByRole("group", { name: "Transport" }).closest("header")!;
const zoneNamed = (name: string) => screen.queryByRole("group", { name });

async function openFromTheViewMenu(start: ProjectView = project) {
  const app = await renderApp(start);
  act(() => app.bridge.chooseCustomizeToolbarFromMenu());
  await screen.findByRole("dialog", { name: "Customize Toolbar" });
  return app;
}

describe("View ▸ Customize Toolbar…", () => {
  it("opens a sheet with one checkbox for each control, grouped by zone, every one ticked at first", async () => {
    await openFromTheViewMenu();

    const groups = within(sheet()).getAllByRole("group").map((group) => group.getAttribute("aria-label") ?? group.querySelector("legend")?.textContent);
    expect(groups).toEqual(["Recording", "Input", "Editing", "Project", "Selection", "MIDI keyboard"]);
    const boxes = within(sheet()).getAllByRole<HTMLInputElement>("checkbox");
    expect(boxes.map((box) => box.labels?.[0]?.textContent?.trim())).toEqual(TOOLBAR_ITEMS.map(labelOf));
    expect(boxes.every((box) => box.checked)).toBe(true);
  });

  it("does not list Play, Record or the status, which are always shown", async () => {
    await openFromTheViewMenu();

    for (const name of ["Play", "Record", "Status"]) expect(within(sheet()).queryByRole("checkbox", { name })).toBeNull();
  });

  it("takes a control out of the toolbar when it is unticked, keeping the rest in their zones and order, and marks the project Edited", async () => {
    const { bridge, user } = await openFromTheViewMenu();
    expect(shownAsEdited()).toBe(false);

    await user.click(checkbox("Metronome"));

    expect(bridge.toolbarHiddenCalls).toEqual([["metronome"]]);
    await untilShownAsEdited();
    const recording = within(toolbar()).getByRole("group", { name: "Recording" });
    expect(within(recording).getAllByRole("button").map((button) => button.firstChild?.textContent)).toEqual(["Cycle", "Count-in"]);
    expect(checkbox("Metronome").checked).toBe(false);
  });

  it("leaves a zone out once every control in it is hidden", async () => {
    await renderApp({ ...project, toolbarHidden: ["cycle", "metronome", "count_in", "tempo"] });

    expect(zoneNamed("Recording")).toBeNull();
    expect(within(screen.getByRole("group", { name: "Project" })).queryByLabelText("Tempo")).toBeNull();
    expect(within(screen.getByRole("group", { name: "Project" })).getByLabelText("Bars")).toBeTruthy();
  });

  it("shows every control again with Restore Defaults", async () => {
    const { bridge, user } = await openFromTheViewMenu({ ...project, toolbarHidden: ["cycle", "tempo"] });
    expect(checkbox("Cycle").checked).toBe(false);

    await user.click(within(sheet()).getByRole("button", { name: "Restore Defaults" }));

    expect(bridge.toolbarHiddenCalls).toEqual([[]]);
    await waitFor(() => expect(checkbox("Cycle").checked).toBe(true));
    expect(within(within(toolbar()).getByRole("group", { name: "Recording" })).getByRole("button", { name: "Cycle" })).toBeTruthy();
  });

  it("closes with Done and with Escape", async () => {
    const { bridge, user } = await openFromTheViewMenu();

    await user.click(within(sheet()).getByRole("button", { name: "Done" }));
    expect(screen.queryByRole("dialog", { name: "Customize Toolbar" })).toBeNull();

    act(() => bridge.chooseCustomizeToolbarFromMenu());
    await screen.findByRole("dialog", { name: "Customize Toolbar" });
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: "Customize Toolbar" })).toBeNull();
  });

  it("names every checkbox for a screen reader and reaches each by Tab, with no drag", async () => {
    const { user } = await openFromTheViewMenu();
    const boxes = within(sheet()).getAllByRole<HTMLInputElement>("checkbox");
    const reached: Element[] = [];

    for (let step = 0; step < boxes.length + 2; step += 1) {
      await user.tab();
      if (document.activeElement) reached.push(document.activeElement);
    }

    for (const box of boxes) {
      expect(box.labels?.[0]?.textContent?.trim()).toBeTruthy();
      expect(reached).toContain(box);
    }
  });
});

describe("a right-click on the toolbar", () => {
  it("offers Customize Toolbar…, which opens the same sheet", async () => {
    const { user } = await renderApp();

    fireEvent.contextMenu(toolbar(), { clientX: 40, clientY: 20 });
    await user.click(await screen.findByRole("menuitem", { name: "Customize Toolbar…" }));

    expect(sheet()).toBeTruthy();
    expect(screen.queryByRole("menu", { name: "Toolbar" })).toBeNull();
  });
});

describe("a hidden control", () => {
  it("keeps its key: K still switches the metronome with the Metronome switch hidden", async () => {
    const { bridge } = await renderApp({ ...project, toolbarHidden: ["metronome"] });
    expect(screen.queryByRole("button", { name: "Metronome" })).toBeNull();

    await pressKey("k");

    expect(bridge.metronomeCalls).toEqual([true]);
  });

  it("stays hidden when a proposal opens, and the toolbar moves no other control", async () => {
    const hidden: ProjectView = { ...project, toolbarHidden: ["pencil", "selection"] };
    await renderApp(hidden);
    const before = within(toolbar()).getAllByRole("group").map((group) => group.getAttribute("aria-label"));
    cleanup();

    await renderApp({ ...hidden, proposal: openProposal });

    expect(within(toolbar()).getAllByRole("group").map((group) => group.getAttribute("aria-label"))).toEqual(before);
    expect(screen.queryByRole("button", { name: "Pencil" })).toBeNull();
  });

  it("follows the project opened", async () => {
    const { bridge, user } = await renderApp({ ...project, toolbarHidden: ["tempo"] });
    bridge.pickedInOpenPanel = { name: "Older Song", project };

    await user.keyboard("{Meta>}o{/Meta}");

    await waitFor(() => expect(within(screen.getByRole("group", { name: "Project" })).getByLabelText("Tempo")).toBeTruthy());
  });

  it("stays as it was and says so when the project refuses the change", async () => {
    const { bridge, user } = await openFromTheViewMenu();
    bridge.setToolbarHidden = () => Promise.reject("the session is busy");

    await user.click(checkbox("Cycle"));

    expect(await screen.findByText("Could not change the toolbar: the session is busy")).toBeTruthy();
    expect(checkbox("Cycle").checked).toBe(true);
  });
});

describe("the toolbar's edges", () => {
  it("keeps two quick changes, the second building on the first before the project answers", async () => {
    const { bridge, user } = await openFromTheViewMenu();
    const answers: (() => void)[] = [];
    const answered = bridge.setToolbarHidden.bind(bridge);
    bridge.setToolbarHidden = (hidden) => new Promise((resolve) => answers.push(() => resolve(answered(hidden))));

    await user.click(checkbox("Cycle"));
    await user.click(checkbox("Tempo"));
    for (const answer of answers) answer();

    expect(bridge.toolbarHiddenCalls).toEqual([["cycle"], ["cycle", "tempo"]]);
    await waitFor(() => expect(checkbox("Cycle").checked).toBe(false));
    expect(checkbox("Tempo").checked).toBe(false);
  });

  it("leaves the Input zone out when all it would show is Snap to key while recording from the keyboard", async () => {
    await renderApp({ ...project, recordInput: "keys", toolbarHidden: ["record_input", "record_snap"] });

    expect(zoneNamed("Input")).toBeNull();
  });

  it("leaves a text field's own right-click alone", async () => {
    await renderApp();

    fireEvent.contextMenu(within(screen.getByRole("group", { name: "Project" })).getByLabelText("Tempo"));

    expect(screen.queryByRole("menu", { name: "Toolbar" })).toBeNull();
  });

  it("does not bring the right-click menu back after a dialog it was under closes", async () => {
    const { bridge, user } = await renderApp();
    fireEvent.contextMenu(toolbar(), { clientX: 40, clientY: 20 });
    await screen.findByRole("menu", { name: "Toolbar" });

    act(() => bridge.chooseSettingsFromMenu());
    await user.click(within(await screen.findByRole("dialog", { name: "Settings" })).getByRole("button", { name: "Done" }));

    expect(screen.queryByRole("menu", { name: "Toolbar" })).toBeNull();
  });
});
