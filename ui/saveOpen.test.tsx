// Seam: saving the project and opening a saved one, through the UI. The
// bridge is faked at the IPC boundary: it plays the Rust core and the macOS
// save and open panels. The model provider is scripted.

import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { OpenedProject, ProjectView } from "./bridge";
import { createFakeBridge } from "./testing/fakeBridge";
import { click, onLow, project, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider, says, type Script } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

async function renderApp(scripts: Script[] = [], setUp: (bridge: ReturnType<typeof createFakeBridge>) => void = () => {}) {
  const bridge = createFakeBridge(project);
  setUp(bridge);
  const provider = createScriptedProvider(...scripts);
  render(<App bridge={bridge} createProvider={() => provider} />);
  await screen.findByLabelText("Piano roll");
  await act(async () => {});
  return { bridge, provider, user: userEvent.setup() };
}

/** A saved project to open: 3 bars at 95 bpm with one note, called "Waltz". */
const waltz: OpenedProject = {
  name: "Waltz",
  project: {
    ...project,
    tempoBpm: 95,
    lengthBars: 3,
    lengthTicks: 3 * project.ticksPerBar,
    loopRange: { startTick: 0, endTick: 3 * project.ticksPerBar },
    notes: [project.notes[0]],
  } satisfies ProjectView,
};

const name = () => screen.getByLabelText("Project name").textContent;
const field = (label: string) => (screen.getByLabelText(label) as HTMLInputElement).value;
const button = (label: string) => screen.getByRole("button", { name: label }) as HTMLButtonElement;
const SAVE = "{Meta>}s{/Meta}";
const SAVE_AS = "{Meta>}{Shift>}s{/Shift}{/Meta}";
const OPEN = "{Meta>}o{/Meta}";

describe("saving the project", () => {
  it("is called Untitled until it is saved", async () => {
    await renderApp();
    expect(name()).toBe("Untitled");
  });

  it("asks where the first time ⌘S is pressed, then takes the name given and says it is saved", async () => {
    const { bridge, user } = await renderApp();
    bridge.nameInSavePanel = "First Song";
    await user.keyboard(SAVE);

    expect(bridge.saveCalls).toEqual([false]);
    await waitFor(() => expect(name()).toBe("First Song"));
    expect(screen.getByRole("status", { name: "Project file" }).textContent).toBe("Saved “First Song”");
  });

  it("saves in place from then on", async () => {
    const { bridge, user } = await renderApp();
    await user.keyboard(SAVE);
    bridge.nameInSavePanel = "Never Asked";
    await user.click(button("Save"));

    expect(bridge.saveCalls).toEqual([false, false]);
    await waitFor(() => expect(bridge.savedAs).toBe("My Song"));
    expect(name()).toBe("My Song");
  });

  it("saves under a new name with Save As or ⇧⌘S", async () => {
    const { bridge, user } = await renderApp();
    await user.keyboard(SAVE);
    bridge.nameInSavePanel = "Second Take";
    await user.keyboard(SAVE_AS);
    await waitFor(() => expect(name()).toBe("Second Take"));

    bridge.nameInSavePanel = "Third Take";
    await user.click(button("Save As"));
    await waitFor(() => expect(name()).toBe("Third Take"));
    expect(bridge.saveCalls).toEqual([false, true, true]);
  });

  it("changes nothing if the save panel is cancelled", async () => {
    const { bridge, user } = await renderApp();
    bridge.nameInSavePanel = null;
    await user.keyboard(SAVE);
    await act(async () => {});

    expect(name()).toBe("Untitled");
    expect(screen.queryByRole("status", { name: "Project file" })).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("says why when a save fails, until dismissed", async () => {
    const { bridge, user } = await renderApp();
    bridge.refuseSave = "Could not save “My Song”: it could not be written: the disk is full";
    await user.keyboard(SAVE);

    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("Could not save “My Song”: it could not be written: the disk is full");
    expect(name()).toBe("Untitled");
    await user.click(button("Dismiss"));
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("saves from the chat box too, where ⌘S types nothing", async () => {
    const { bridge, user } = await renderApp();
    await user.click(screen.getByLabelText("Ask Claude"));
    await user.keyboard(SAVE);
    expect(bridge.saveCalls).toEqual([false]);
  });

  it("stops saying Saved once the project changes", async () => {
    const { bridge, user } = await renderApp();
    await user.keyboard(SAVE);
    await screen.findByRole("status", { name: "Project file" });

    bridge.respond = () => ({ project: { ...project, tempoBpm: 90 }, notes: [] });
    await click(screen.getByLabelText("Piano roll"), onLow);
    await user.keyboard("{Backspace}");
    await waitFor(() => expect(screen.queryByRole("status", { name: "Project file" })).toBeNull());
  });

  it("shows the name of a project that was already saved when the window loads", async () => {
    await renderApp([], (bridge) => (bridge.savedAs = "Earlier"));
    await waitFor(() => expect(name()).toBe("Earlier"));
  });

  it("is Untitled again after New", async () => {
    const { user } = await renderApp();
    await user.keyboard(SAVE);
    await waitFor(() => expect(name()).toBe("My Song"));
    await user.click(button("New"));
    await user.click(button("Create"));
    await waitFor(() => expect(name()).toBe("Untitled"));
    expect(screen.queryByRole("status", { name: "Project file" })).toBeNull();
  });
});

describe("opening a saved project", () => {
  it("shows the chosen project and its name, from ⌘O or the Open button", async () => {
    const { bridge, user } = await renderApp();
    bridge.pickedInOpenPanel = waltz;
    await user.keyboard(OPEN);

    await waitFor(() => expect([name(), field("Bars"), field("Tempo")]).toEqual(["Waltz", "3", "95"]));
    await user.click(button("Open"));
    expect(bridge.openCalls).toBe(2);
  });

  it("then saves in place, without asking where", async () => {
    const { bridge, user } = await renderApp();
    bridge.pickedInOpenPanel = waltz;
    await user.keyboard(OPEN);
    await waitFor(() => expect(name()).toBe("Waltz"));
    bridge.nameInSavePanel = "Never Asked";
    await user.keyboard(SAVE);
    await screen.findByText("Saved “Waltz”");
  });

  it("changes nothing if the open panel is cancelled", async () => {
    const { bridge, user } = await renderApp();
    await click(screen.getByLabelText("Piano roll"), onLow);
    await user.keyboard(OPEN);
    await act(async () => {});

    expect(bridge.openCalls).toBe(1);
    expect(name()).toBe("Untitled");
    expect(screen.getByRole("status", { name: "Selected notes" })).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("says why a project cannot be opened and leaves the open one as it was", async () => {
    const { bridge, user } = await renderApp([says("Two notes.")]);
    await click(screen.getByLabelText("Piano roll"), onLow);
    await user.type(screen.getByLabelText("Ask Claude"), "what is here?{Enter}");
    await screen.findByText("Two notes.");

    bridge.pickedInOpenPanel = waltz;
    bridge.refuseOpen = "Could not open “Waltz”: it is damaged: the tempo is 900 bpm; it must be 20 to 300";
    await user.keyboard(OPEN);

    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("it is damaged: the tempo is 900 bpm");
    expect([name(), field("Bars"), field("Tempo")]).toEqual(["Untitled", "2", "120"]);
    expect(screen.getByRole("status", { name: "Selected notes" })).toBeTruthy();
    expect(screen.getByText("Two notes.")).toBeTruthy();
  });

  it("drops what belonged to the old project: the selection, the transport and the chat", async () => {
    const { bridge, provider, user } = await renderApp([says("Two notes."), says("One note.")]);
    await click(screen.getByLabelText("Piano roll"), onLow);
    await user.type(screen.getByLabelText("Ask Claude"), "what is here?{Enter}");
    await screen.findByText("Two notes.");
    await user.click(button("Play"));

    bridge.pickedInOpenPanel = waltz;
    await user.keyboard(OPEN);
    await waitFor(() => expect(name()).toBe("Waltz"));

    expect(screen.queryByRole("status", { name: "Selected notes" })).toBeNull();
    expect(screen.getByText("Stopped")).toBeTruthy();
    expect(screen.queryByText("Two notes.")).toBeNull();
    // Claude starts afresh: the next question carries none of the old conversation.
    await user.type(await screen.findByLabelText("Ask Claude"), "and now?{Enter}");
    await screen.findByText("One note.");
    expect(provider.requests[1].messages).toHaveLength(1);
  });

  it("clears an earlier failure once a project opens", async () => {
    const { bridge, user } = await renderApp();
    bridge.pickedInOpenPanel = waltz;
    bridge.refuseOpen = "Could not open “Waltz”: it is not a SAW project";
    await user.keyboard(OPEN);
    await screen.findByRole("alert");

    bridge.refuseOpen = null;
    await user.keyboard(OPEN);
    await waitFor(() => expect(name()).toBe("Waltz"));
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("is not offered while Claude is answering, though saving is", async () => {
    const { bridge, provider, user } = await renderApp([says("Done thinking.")]);
    let release = () => {};
    provider.gate = new Promise<void>((resolve) => (release = resolve));
    bridge.pickedInOpenPanel = waltz;
    await user.type(screen.getByLabelText("Ask Claude"), "hello{Enter}");

    expect(button("Open").disabled).toBe(true);
    await user.keyboard(OPEN);
    expect(bridge.openCalls).toBe(0);
    await user.keyboard(SAVE);
    expect(bridge.saveCalls).toEqual([false]);

    await act(async () => release());
    await screen.findByText("Done thinking.");
    expect(button("Open").disabled).toBe(false);
  });

  it("asks the core once however fast ⌘O or ⌘S is pressed twice", async () => {
    const { bridge } = await renderApp();
    const press = (key: string) => window.dispatchEvent(new KeyboardEvent("keydown", { key, metaKey: true }));
    await act(async () => {
      press("o");
      press("o");
      press("s");
    });
    // The panel for the first is still up: the others are not asked for.
    expect([bridge.openCalls, bridge.saveCalls.length]).toEqual([1, 0]);
  });
});
