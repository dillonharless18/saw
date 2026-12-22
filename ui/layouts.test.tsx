import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import { createFakeBridge, fakeLayoutOf, track } from "./testing/fakeBridge";
import { shownAsEdited, untilShownAsEdited } from "./testing/projectTitle";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const twoTracks = { ...project, tracks: [track(1, "Synth"), track(2, "Bass", { sound: "bass" })] };

const mixing = fakeLayoutOf({
  ...twoTracks,
  toolbarHidden: ["pencil"],
  trackHeads: { pan: false, notesBehind: true },
  othersShown: true,
  clipsShown: false,
  soundMenus: false,
});

async function renderApp(start = twoTracks) {
  const bridge = createFakeBridge(start);
  await renderLoaded(<App bridge={bridge} />);
  return { bridge, user: userEvent.setup() };
}

const sheet = () => screen.getByRole("dialog", { name: "Save Layout" });
const panKnob = () => within(screen.getByRole("navigation", { name: "Tracks" })).queryByRole("slider", { name: "Bass: pan" });
const trackListWidth = () => Number(screen.getByRole("separator", { name: "Resize track list" }).getAttribute("aria-valuenow"));
const songMapDivider = () => screen.getByRole("separator", { name: "Resize song map" });
const pencil = () => screen.queryByRole("button", { name: /^Pencil/ });

async function saveAsFromTheMenu(app: Awaited<ReturnType<typeof renderApp>>, name: string) {
  act(() => app.bridge.chooseLayoutFromMenu({ type: "saveAs" }));
  await screen.findByRole("dialog", { name: "Save Layout" });
  await app.user.type(within(sheet()).getByRole("textbox", { name: "Name" }), name);
  await app.user.click(within(sheet()).getByRole("button", { name: "Save" }));
}

describe("View ▸ Layouts", () => {
  it("saves the layout in the window under the name typed in Save Layout As…, and closes the sheet", async () => {
    const app = await renderApp({ ...twoTracks, ...mixing });

    await saveAsFromTheMenu(app, "Mixing");

    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Save Layout" })).toBeNull());
    expect(app.bridge.savedLayouts).toEqual([{ name: "Mixing", layout: mixing }]);
    expect(shownAsEdited()).toBe(false);
  });

  it("refuses a name already used, saying so in the sheet, which stays open until Cancel", async () => {
    const app = await renderApp();
    app.bridge.savedLayouts = [{ name: "Mixing", layout: mixing }];

    await saveAsFromTheMenu(app, "mixing");

    expect((await within(sheet()).findByRole("alert")).textContent).toContain('a layout is already named "Mixing"');
    await app.user.type(within(sheet()).getByRole("textbox", { name: "Name" }), "ing");
    expect(within(sheet()).queryByRole("alert")).toBeNull();
    await app.user.click(within(sheet()).getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("dialog", { name: "Save Layout" })).toBeNull();
    expect(app.bridge.savedLayouts).toEqual([{ name: "Mixing", layout: mixing }]);
  });

  it("does not offer Save with no name, and Escape closes the sheet", async () => {
    const app = await renderApp();
    act(() => app.bridge.chooseLayoutFromMenu({ type: "saveAs" }));
    await screen.findByRole("dialog", { name: "Save Layout" });

    expect(within(sheet()).getByRole<HTMLButtonElement>("button", { name: "Save" }).disabled).toBe(true);
    await app.user.keyboard("{Escape}");

    expect(screen.queryByRole("dialog", { name: "Save Layout" })).toBeNull();
  });

  it("applies a saved layout chosen from the menu to the project, which shows it and is Edited", async () => {
    const app = await renderApp();
    app.bridge.savedLayouts = [{ name: "Mixing", layout: mixing }];
    expect(panKnob()).not.toBeNull();
    expect(pencil()).not.toBeNull();

    act(() => app.bridge.chooseLayoutFromMenu({ type: "apply", name: "Mixing" }));

    await waitFor(() => expect(panKnob()).toBeNull());
    expect(pencil()).toBeNull();
    await untilShownAsEdited();
    await waitFor(() => expect(app.bridge.ticked.at(-1)).toEqual(mixing.trackHeads));
  });

  it("brings back the pane widths a saved layout keeps when it is applied", async () => {
    const app = await renderApp({ ...twoTracks, paneWidths: { trackList: 400, chat: 300 } });
    await saveAsFromTheMenu(app, "Wide tracks");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Save Layout" })).toBeNull());
    await app.user.dblClick(screen.getByRole("separator", { name: "Resize track list" }));
    await waitFor(() => expect(trackListWidth()).toBe(280));

    act(() => app.bridge.chooseLayoutFromMenu({ type: "apply", name: "Wide tracks" }));

    await waitFor(() => expect(trackListWidth()).toBe(400));
    expect(screen.getByRole("separator", { name: "Resize chat" }).getAttribute("aria-valuenow")).toBe("300");
  });

  it("brings back the song map's height a saved layout keeps when it is applied", async () => {
    const app = await renderApp({ ...twoTracks, clipsShown: true, songMapHeight: 280 });
    await saveAsFromTheMenu(app, "Tall map");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Save Layout" })).toBeNull());
    await app.user.dblClick(songMapDivider());
    await waitFor(() => expect(songMapDivider().getAttribute("aria-valuenow")).toBe("132"));

    act(() => app.bridge.chooseLayoutFromMenu({ type: "apply", name: "Tall map" }));

    await waitFor(() => expect(songMapDivider().getAttribute("aria-valuenow")).toBe("280"));
  });

  it("updates a saved layout chosen from the menu to the window's layout as it is now", async () => {
    const app = await renderApp();
    app.bridge.savedLayouts = [{ name: "Mixing", layout: mixing }];

    act(() => app.bridge.chooseLayoutFromMenu({ type: "update", name: "Mixing" }));

    await waitFor(() => expect(app.bridge.savedLayouts).toEqual([{ name: "Mixing", layout: fakeLayoutOf(twoTracks) }]));
  });

  it("says so when a layout chosen can no longer be applied", async () => {
    const app = await renderApp();

    act(() => app.bridge.chooseLayoutFromMenu({ type: "apply", name: "Gone" }));

    expect(await screen.findByText(/Could not apply the layout: nothing was changed: no layout is named "Gone"/)).toBeTruthy();
  });
});
