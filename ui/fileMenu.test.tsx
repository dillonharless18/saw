import { act, cleanup, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { FileMenuItem, ProjectView } from "./bridge";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { shownAsEdited, shownName } from "./testing/projectTitle";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider, says, type Script } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

async function renderApp(open: ProjectView = project, scripts: Script[] = []) {
  const bridge = createFakeBridge(open);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  const choose = (item: FileMenuItem) => act(async () => bridge.chooseFromFileMenu(item));
  return { bridge, provider, choose, user: userEvent.setup() };
}

const newDialog = () => screen.queryByRole("dialog", { name: "New project" });
const unsavedPrompt = () => screen.queryByRole("alertdialog", { name: "Unsaved changes" });
const notice = () => screen.queryByRole("alert")?.textContent ?? null;

describe("the header", () => {
  it("no longer holds the file buttons, the project's name or an unsaved marker", async () => {
    await renderApp({ ...project, unsaved: true });

    for (const name of ["New", "Open", "Save", "Save As"]) {
      expect(screen.queryByRole("button", { name })).toBeNull();
    }
    const [appHeader] = screen.getAllByRole("banner");
    expect(appHeader.textContent).not.toContain("Untitled");
    expect(appHeader.textContent).not.toContain("Edited");
  });

  it("leaves the name and the unsaved state to the title", async () => {
    const { bridge } = await renderApp({ ...project, unsaved: true });

    expect(bridge.titles.at(-1)).toBe("Untitled — Edited");
    expect([shownName(), shownAsEdited()]).toEqual(["Untitled", true]);
  });
});

describe("choosing from the File menu", () => {
  it("New opens the New project dialog", async () => {
    const { choose } = await renderApp();

    await choose("new");

    expect(newDialog()).not.toBeNull();
  });

  it("Open asks which project and shows the one picked", async () => {
    const { bridge, choose } = await renderApp();
    bridge.pickedInOpenPanel = { name: "Waltz", project: { ...project, tempoBpm: 95 } };

    await choose("open");

    expect(bridge.openCalls).toBe(1);
    await waitFor(() => expect(shownName()).toBe("Waltz"));
  });

  it("Save saves, asking where the first time; Save As always asks", async () => {
    const { bridge, choose } = await renderApp();

    await choose("save");
    await choose("saveAs");

    const asksWhereOnlyIfNeverSaved = false;
    const alwaysAsksWhere = true;
    expect(bridge.saveCalls).toEqual([asksWhereOnlyIfNeverSaved, alwaysAsksWhere]);
    await waitFor(() => expect(shownName()).toBe("My Song"));
  });

  it("New and Open ask about unsaved changes first, as the shortcuts do", async () => {
    const { bridge, choose, user } = await renderApp({ ...project, unsaved: true });

    await choose("open");

    expect(unsavedPrompt()).not.toBeNull();
    expect(bridge.openCalls).toBe(0);
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    await choose("new");
    expect(unsavedPrompt()).not.toBeNull();
    expect(newDialog()).toBeNull();
  });
});

describe("Export to Logic", () => {
  it("says it is exporting, then that it has finished, with the number of stems", async () => {
    const { bridge, choose } = await renderApp();
    bridge.noticeOnExport = "Exporting to “Song Export”…";

    await choose("exportToLogic");

    expect(bridge.exportCalls).toBe(1);
    await waitFor(() => expect(notice()).toBe("Exporting to “Song Export”…"));
    act(() => bridge.finishExport("Exported “Song.mid” and 3 stems to “Song Export”: drag them into Logic at bar 1."));
    expect(notice()).toBe("Exported “Song.mid” and 3 stems to “Song Export”: drag them into Logic at bar 1.");
    expect(bridge.saveCalls).toEqual([]);
  });

  it("names the audio clip left silent by a missing file in the finished notice", async () => {
    const { bridge, choose } = await renderApp();
    const finished =
      "Exported “Song.mid” and 2 stems to “Song Export”: drag them into Logic at bar 1. The audio clip “Take 2” is silent in its stem: its file audio/Vox.wav is missing or cannot be read. Put it back in the project folder and export again.";

    await choose("exportToLogic");
    await waitFor(() => expect(bridge.exportCalls).toBe(1));
    act(() => bridge.finishExport(finished));

    expect(notice()).toBe(finished);
  });

  it("keeps the finished notice when the export finishes before the exporting reply arrives", async () => {
    const { bridge, choose } = await renderApp();
    bridge.finishedBeforeReplying = "Exported “Untitled.mid” and no stems to “Untitled Export”: drag them into Logic at bar 1.";

    await choose("exportToLogic");

    await waitFor(() => expect(bridge.exportCalls).toBe(1));
    expect(notice()).toBe("Exported “Untitled.mid” and no stems to “Untitled Export”: drag them into Logic at bar 1.");
  });

  it("shows why a second export is refused while one is under way", async () => {
    const { bridge, choose } = await renderApp();
    bridge.refuseExport = "An export is already under way; wait for it to finish.";

    await choose("exportToLogic");

    await waitFor(() => expect(notice()).toBe("An export is already under way; wait for it to finish."));
  });

  it("shows nothing when the panel is cancelled", async () => {
    const { bridge, choose } = await renderApp();
    bridge.noticeOnExport = null;

    await choose("exportToLogic");

    expect(bridge.exportCalls).toBe(1);
    expect(notice()).toBeNull();
  });

  it("says why when the export fails", async () => {
    const { bridge, choose } = await renderApp();
    bridge.refuseExport = "Could not export “Song”: it could not be written: the disk is full";

    await choose("exportToLogic");

    await waitFor(() => expect(notice()).toBe("Could not export “Song”: it could not be written: the disk is full"));
  });

  it("still exports while Claude is answering, as Save still saves", async () => {
    const { bridge, provider, choose, user } = await renderApp(project, [says("Done thinking.")]);
    provider.gate = new Promise<void>(() => {});
    await user.type(screen.getByLabelText("Ask Claude"), "hello{Enter}");

    await choose("exportToLogic");

    expect(bridge.exportCalls).toBe(1);
  });
});

describe("Export to Logic with tracks you can't hear", () => {
  const withTracks = (...tracks: ProjectView["tracks"]): ProjectView => ({ ...project, tracks });
  const question = () => screen.queryByRole("alertdialog", { name: /muted/ });

  it("asks nothing when every track is heard, and exports them all", async () => {
    const { bridge, choose } = await renderApp(withTracks(track(1, "Bass"), track(2, "Keys")));

    await choose("exportToLogic");

    expect(question()).toBeNull();
    expect(bridge.exportedSilent).toEqual([false]);
  });

  it("names the count of tracks you can't hear, a soloed-out one too, with Leave Out the default", async () => {
    const { bridge, choose, user } = await renderApp(
      withTracks(track(1, "Bass", { soloed: true }), track(2, "Keys", { muted: true }), track(3, "Pad"), track(4, "Kit", { soloed: true })),
    );

    await choose("exportToLogic");

    expect(question()?.textContent).toContain("2 tracks are muted. Export them too?");
    expect(bridge.exportCalls).toBe(0);
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Leave Out" }));
    await user.keyboard("{Enter}");
    expect(question()).toBeNull();
    expect(bridge.exportedSilent).toEqual([false]);
  });

  it("says it of one track alone, and Include exports every track", async () => {
    const { bridge, choose, user } = await renderApp(withTracks(track(1, "Bass", { muted: true }), track(2, "Keys")));

    await choose("exportToLogic");
    expect(question()?.textContent).toContain("1 track is muted. Export it too?");
    await user.click(screen.getByRole("button", { name: "Include" }));

    expect(question()).toBeNull();
    expect(bridge.exportedSilent).toEqual([true]);
  });
});

describe("a File menu choice that cannot go ahead", () => {
  it("New and Open say why while Claude is answering, and once it has answered New goes ahead and the reason is gone; Save still saves", async () => {
    const { bridge, provider, choose, user } = await renderApp(project, [says("Done thinking.")]);
    let release = () => {};
    provider.gate = new Promise<void>((resolve) => (release = resolve));
    await user.type(screen.getByLabelText("Ask Claude"), "hello{Enter}");

    await choose("new");
    expect(newDialog()).toBeNull();
    expect(notice()).toMatch(/Claude is answering/);
    await choose("open");
    expect(bridge.openCalls).toBe(0);
    await choose("save");
    expect(bridge.saveCalls).toEqual([false]);

    await act(async () => release());
    await screen.findByText("Done thinking.");
    await choose("new");
    expect(newDialog()).not.toBeNull();
    expect(notice()).toBeNull();
  });

  it("leaves a message that is already showing, such as a failed save, where it is", async () => {
    const { bridge, provider, choose, user } = await renderApp(project, [says("Done thinking.")]);
    bridge.refuseSave = "the disk is full";
    await choose("save");
    await waitFor(() => expect(notice()).toMatch(/the disk is full/));
    let release = () => {};
    provider.gate = new Promise<void>((resolve) => (release = resolve));
    await user.type(screen.getByLabelText("Ask Claude"), "hello{Enter}");

    await choose("new");
    expect(newDialog()).toBeNull();
    expect(notice()).toMatch(/the disk is full/);

    await act(async () => release());
    await screen.findByText("Done thinking.");
    expect(notice()).toMatch(/the disk is full/);
  });

  it("New does nothing while a save or open is under way, a file panel being up", async () => {
    const { bridge, choose } = await renderApp();
    let finish = () => {};
    bridge.saveGate = new Promise<void>((resolve) => (finish = resolve));
    await choose("save");

    await choose("new");
    expect(newDialog()).toBeNull();

    await act(async () => finish());
    await choose("new");
    expect(newDialog()).not.toBeNull();
  });

  it("does nothing while the unsaved-changes prompt is up", async () => {
    const { bridge, choose } = await renderApp({ ...project, unsaved: true });
    await choose("new");
    expect(unsavedPrompt()).not.toBeNull();

    await choose("save");
    await choose("open");

    expect(bridge.saveCalls).toEqual([]);
    expect(bridge.openCalls).toBe(0);
    expect(unsavedPrompt()).not.toBeNull();
  });

  it("does nothing while the New project dialog is up", async () => {
    const { bridge, choose } = await renderApp();
    await choose("new");

    await choose("open");
    await choose("save");

    expect(bridge.openCalls).toBe(0);
    expect(bridge.saveCalls).toEqual([]);
    expect(newDialog()).not.toBeNull();
  });
});
