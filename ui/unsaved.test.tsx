// Seam: never losing work, through the UI. The window title and header mark
// unsaved changes; leaving a project that has them (New, Open, closing the
// window, Quit) asks first. The bridge is faked at the IPC boundary: it
// plays the Rust core, the macOS panels and the window being closed.

import { act, cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { NamedProject, ProjectView } from "./bridge";
import { createFakeBridge } from "./testing/fakeBridge";
import { click, onLow, project, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

/** The fixture project with a change that was never saved. */
const edited: ProjectView = { ...project, unsaved: true };

async function renderApp(open: ProjectView = edited, setUp: (bridge: ReturnType<typeof createFakeBridge>) => void = () => {}) {
  const bridge = createFakeBridge(open);
  setUp(bridge);
  render(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  await screen.findByLabelText("Piano roll");
  await act(async () => {});
  return { bridge, user: userEvent.setup() };
}

const waltz: NamedProject = { name: "Waltz", project: { ...project, tempoBpm: 95 } };

const prompt = () => screen.queryByRole("alertdialog", { name: "Unsaved changes" });
const newDialog = () => screen.queryByRole("dialog", { name: "New project" });
const name = () => screen.getByLabelText("Project name").textContent;
const marker = () => screen.queryByLabelText("Unsaved changes marker");
const tempo = () => (screen.getByLabelText("Tempo") as HTMLInputElement).value;
const answer = (user: ReturnType<typeof userEvent.setup>, label: string) =>
  user.click(within(prompt()!).getByRole("button", { name: label }));
const NEW = "{Meta>}n{/Meta}";
const OPEN = "{Meta>}o{/Meta}";
const SAVE = "{Meta>}s{/Meta}";

describe("the unsaved marker", () => {
  it("shows in the header and the window title while there are unsaved changes", async () => {
    const { bridge } = await renderApp(edited);
    expect(marker()?.textContent).toBe("Edited");
    expect(bridge.titles.at(-1)).toBe("Untitled — Edited");
  });

  it("is absent when nothing has changed", async () => {
    const { bridge } = await renderApp(project);
    expect(marker()).toBeNull();
    expect(bridge.titles.at(-1)).toBe("Untitled");
  });

  it("goes when the project is saved, and the title takes the project's name", async () => {
    const { bridge, user } = await renderApp(edited);
    await user.keyboard(SAVE);
    await waitFor(() => expect(marker()).toBeNull());
    expect(bridge.titles.at(-1)).toBe("My Song");
  });

  it("follows the core through edits and undo", async () => {
    const { bridge, user } = await renderApp(project);
    bridge.respond = () => ({ project: edited, notes: [] });
    bridge.respondHistory = () => ({ project, notes: [] });
    await click(screen.getByLabelText("Piano roll"), onLow);
    await user.keyboard("{Backspace}");
    await waitFor(() => expect(marker()).not.toBeNull());
    await user.keyboard("{Meta>}z{/Meta}");
    await waitFor(() => expect(marker()).toBeNull());
    expect(bridge.titles.slice(-2)).toEqual(["Untitled — Edited", "Untitled"]);
  });

  it("stays if the project was edited while the save was being written", async () => {
    const { bridge, user } = await renderApp(edited);
    bridge.afterSave = edited;
    await user.keyboard(SAVE);
    await waitFor(() => expect(name()).toBe("My Song"));
    expect(marker()).not.toBeNull();
  });
});

describe("leaving a project with unsaved changes", () => {
  it("asks before New, and Cancel leaves everything as it was", async () => {
    const { bridge, user } = await renderApp();
    await user.keyboard(NEW);
    expect(prompt()!.textContent).toContain("Save changes to “Untitled”?");
    expect(newDialog()).toBeNull();

    await answer(user, "Cancel");
    expect(prompt()).toBeNull();
    expect(newDialog()).toBeNull();
    expect(bridge.saveCalls).toEqual([]);
    expect(marker()).not.toBeNull();
  });

  it("goes on to the New dialog after Don't Save, saving nothing", async () => {
    const { bridge, user } = await renderApp();
    await user.click(screen.getByRole("button", { name: "New" }));
    await answer(user, "Don't Save");

    expect(prompt()).toBeNull();
    expect(newDialog()).not.toBeNull();
    expect(bridge.saveCalls).toEqual([]);
    await user.click(within(newDialog()!).getByRole("button", { name: "Create" }));
    await waitFor(() => expect(marker()).toBeNull());
  });

  it("saves and then goes on to the New dialog after Save", async () => {
    const { bridge, user } = await renderApp();
    await user.keyboard(NEW);
    await answer(user, "Save");

    await waitFor(() => expect(newDialog()).not.toBeNull());
    expect(prompt()).toBeNull();
    expect(bridge.saveCalls).toEqual([false]);
    expect(bridge.savedAs).toBe("My Song");
  });

  it("asks before Open: Save saves then opens, Don't Save just opens, Cancel does neither", async () => {
    for (const [reply, saves, opens] of [
      ["Save", 1, 1],
      ["Don't Save", 0, 1],
      ["Cancel", 0, 0],
    ] as const) {
      const { bridge, user } = await renderApp(edited, (b) => (b.pickedInOpenPanel = waltz));
      await user.keyboard(OPEN);
      expect(bridge.openCalls).toBe(0);
      await answer(user, reply);

      await waitFor(() => expect(bridge.openCalls).toBe(opens));
      expect(bridge.saveCalls).toHaveLength(saves);
      await waitFor(() => expect([name(), tempo()]).toEqual(opens ? ["Waltz", "95"] : ["Untitled", "120"]));
      expect(prompt()).toBeNull();
      cleanup();
    }
  });

  it("asks when the window is closed or Quit is chosen: Save saves then quits, Don't Save quits, Cancel stays", async () => {
    for (const [reply, saves, quits] of [
      ["Save", 1, 1],
      ["Don't Save", 0, 1],
      ["Cancel", 0, 0],
    ] as const) {
      const { bridge, user } = await renderApp();
      await act(async () => bridge.requestQuit());
      expect(bridge.quitCalls).toBe(0);
      await answer(user, reply);

      await waitFor(() => expect(bridge.quitCalls).toBe(quits));
      expect(bridge.saveCalls).toHaveLength(saves);
      expect(prompt()).toBeNull();
      cleanup();
    }
  });

  it("cancels with Escape", async () => {
    const { bridge, user } = await renderApp();
    await act(async () => bridge.requestQuit());
    await user.keyboard("{Escape}");
    expect(prompt()).toBeNull();
    expect(bridge.quitCalls).toBe(0);
  });

  it("stays, and does not leave, if the save panel is cancelled", async () => {
    const { bridge, user } = await renderApp();
    bridge.nameInSavePanel = null;
    await act(async () => bridge.requestQuit());
    await answer(user, "Save");
    await act(async () => {});

    expect(bridge.saveCalls).toEqual([false]);
    expect(bridge.quitCalls).toBe(0);
    expect(prompt()).not.toBeNull();
  });

  it("stays and says why if the save fails", async () => {
    const { bridge, user } = await renderApp();
    bridge.refuseSave = "Could not save “My Song”: it could not be written: the disk is full";
    await user.keyboard(OPEN);
    await answer(user, "Save");

    const alert = await within(prompt()!).findByRole("alert");
    expect(alert.textContent).toContain("the disk is full");
    expect(bridge.openCalls).toBe(0);
    // Don't Save is still there to leave by.
    await answer(user, "Don't Save");
    expect(bridge.openCalls).toBe(1);
  });

  it("stays if the project was edited while the save was being written", async () => {
    const { bridge, user } = await renderApp();
    bridge.afterSave = edited;
    await act(async () => bridge.requestQuit());
    await answer(user, "Save");
    await act(async () => {});
    expect(bridge.quitCalls).toBe(0);
    expect(prompt()).not.toBeNull();
  });

  it("cannot be answered again while its save is being written", async () => {
    const { bridge, user } = await renderApp();
    let release = () => {};
    bridge.saveGate = new Promise<void>((resolve) => (release = resolve));
    await act(async () => bridge.requestQuit());
    await answer(user, "Save");

    for (const label of ["Saving…", "Don't Save", "Cancel"]) {
      expect((within(prompt()!).getByRole("button", { name: label }) as HTMLButtonElement).disabled).toBe(true);
    }
    await user.keyboard("{Escape}");
    expect(prompt()).not.toBeNull();

    await act(async () => release());
    await waitFor(() => expect(bridge.quitCalls).toBe(1));
    expect(bridge.saveCalls).toEqual([false]);
  });

  it("is taken over by a request to quit, and hides the New dialog behind it", async () => {
    const { bridge, user } = await renderApp(edited, (b) => (b.pickedInOpenPanel = waltz));
    await user.keyboard(OPEN);
    await act(async () => bridge.requestQuit());
    await answer(user, "Don't Save");
    expect([bridge.quitCalls, bridge.openCalls]).toEqual([1, 0]);
    cleanup();

    const second = await renderApp(project);
    await second.user.keyboard(NEW);
    expect(newDialog()).not.toBeNull();
    await act(async () => second.bridge.requestQuit());
    expect(newDialog()).toBeNull();
    await answer(second.user, "Cancel");
    expect(newDialog()).not.toBeNull();
  });

  it("asks from the Open button as from ⌘O", async () => {
    const { bridge, user } = await renderApp();
    await user.click(screen.getByRole("button", { name: "Open" }));
    expect(prompt()).not.toBeNull();
    expect(bridge.openCalls).toBe(0);
    await answer(user, "Cancel");
  });

  it("keeps the app's own keys out while it is up", async () => {
    const { bridge, user } = await renderApp();
    await user.keyboard(NEW);
    await user.keyboard("{Meta>}z{/Meta}");
    await user.keyboard(OPEN);
    await user.keyboard("f");
    expect(bridge.undoCalls).toBe(0);
    expect(bridge.openCalls).toBe(0);
    expect(prompt()).not.toBeNull();
  });

  it("names the project it would save", async () => {
    const { bridge, user } = await renderApp(edited, (b) => (b.savedAs = "Earlier"));
    await waitFor(() => expect(name()).toBe("Earlier"));
    await act(async () => bridge.requestQuit());
    expect(prompt()!.textContent).toContain("Save changes to “Earlier”?");
    await answer(user, "Cancel");
  });
});

describe("leaving a project with nothing unsaved", () => {
  it("asks nothing before New or Open", async () => {
    const { bridge, user } = await renderApp(project, (b) => (b.pickedInOpenPanel = waltz));
    await user.keyboard(NEW);
    expect(prompt()).toBeNull();
    expect(newDialog()).not.toBeNull();
    await user.keyboard("{Escape}");

    await user.keyboard(OPEN);
    expect(prompt()).toBeNull();
    await waitFor(() => expect(name()).toBe("Waltz"));
    expect(bridge.saveCalls).toEqual([]);
  });

  it("still asks before quitting if the core says there are changes this side has not seen yet", async () => {
    const { bridge, user } = await renderApp(project);
    await act(async () => bridge.requestQuit());
    expect(bridge.quitCalls).toBe(0);
    await answer(user, "Don't Save");
    expect(bridge.quitCalls).toBe(1);
  });
});

describe("launching", () => {
  it("says so when the last project could not be reopened", async () => {
    const why = "Could not reopen “Song”: it is no longer at /Music/SAW/Song.saw. A new project was started instead.";
    const { user } = await renderApp(project, (b) => (b.notReopened = why));
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain(why);
    await user.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(screen.queryByRole("alert")).toBeNull();
  });
});
