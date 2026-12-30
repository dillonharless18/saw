import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ProjectView } from "./bridge";
import { createFakeBridge } from "./testing/fakeBridge";
import { untilShownAsEdited } from "./testing/projectTitle";
import { renderLoaded } from "./testing/renderLoaded";
import { addNoteByHand, click, drag, GUTTER, onLow, project, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider, says, type Script } from "./testing/scriptedProvider";
import { answerUnsavedPrompt } from "./testing/unsavedPrompt";

beforeEach(useFixedRollSize);
afterEach(cleanup);

async function renderApp(open: ProjectView = project, scripts: Script[] = []) {
  const bridge = createFakeBridge(open);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

const dialog = () => screen.queryByRole("dialog", { name: "New project" });
const meter = () => (screen.getByLabelText("Time signature") as HTMLSelectElement).value;
const field = (label: string) => (screen.getByLabelText(label) as HTMLInputElement).value;

describe("starting a new project", () => {
  it("shows the open project's meter in the header", async () => {
    await renderApp();
    expect(meter()).toBe("4/4");
  });

  it("offers a meter, 4/4 unless you choose another, and replaces the open project", async () => {
    const { bridge, user } = await renderApp();

    await user.keyboard("{Meta>}n{/Meta}");
    const shown = dialog()!;
    const choice = within(shown).getByLabelText("Meter") as HTMLSelectElement;
    expect(choice.value).toBe("4/4");
    expect([...choice.options].map((o) => o.value)).toEqual(expect.arrayContaining(["4/4", "3/4", "6/8"]));
    await user.selectOptions(choice, "6/8");
    await user.click(within(shown).getByRole("button", { name: "Create" }));

    expect(bridge.newProjectCalls).toEqual([{ numerator: 6, denominator: 8 }]);
    await waitFor(() => expect(dialog()).toBeNull());
    const emptyIn68 = ["6/8", "4", "120"];
    await waitFor(() => expect([meter(), field("Bars"), field("Tempo")]).toEqual(emptyIn68));
  });

  it("opens with ⌘N and closes with Escape or Cancel, changing nothing", async () => {
    const { bridge, user } = await renderApp();

    await user.keyboard("{Meta>}n{/Meta}");
    expect(dialog()).not.toBeNull();
    await user.keyboard("{Escape}");
    expect(dialog()).toBeNull();

    await user.keyboard("{Meta>}n{/Meta}");
    await user.click(within(dialog()!).getByRole("button", { name: "Cancel" }));
    expect(dialog()).toBeNull();
    expect(bridge.newProjectCalls).toEqual([]);
    expect(bridge.demoCalls).toBe(0);
  });

  it("says that the open project will be replaced", async () => {
    const { user } = await renderApp();
    await user.keyboard("{Meta>}n{/Meta}");
    expect(dialog()!.textContent).toMatch(/replaces the open project/);
  });

  it("shows the new project with what went wrong once it was made, beside it", async () => {
    const { bridge, user } = await renderApp();
    bridge.noticeOnNew = "The song's plugins could not be started: audio lock poisoned.";

    await user.keyboard("{Meta>}n{/Meta}");
    await user.selectOptions(within(dialog()!).getByLabelText("Meter"), "6/8");
    await user.click(within(dialog()!).getByRole("button", { name: "Create" }));

    await waitFor(() => expect(dialog()).toBeNull());
    expect(meter()).toBe("6/8");
    expect(screen.queryByRole("alert")?.textContent).toBe("The song's plugins could not be started: audio lock poisoned.");
  });

  it("can start from the demo instead", async () => {
    const { bridge, user } = await renderApp();
    await user.keyboard("{Meta>}n{/Meta}");
    await user.click(within(dialog()!).getByRole("button", { name: "New from demo" }));

    expect(bridge.demoCalls).toBe(1);
    await waitFor(() => expect(dialog()).toBeNull());
    await waitFor(() => expect(field("Tempo")).toBe("110"));
  });

  it("leaves the app's own keys alone while the dialog is open", async () => {
    const { bridge, user } = await renderApp();
    await click(screen.getByLabelText("Piano roll"), onLow);
    await user.keyboard("{Meta>}n{/Meta}");

    await user.keyboard("{Meta>}z{/Meta}");
    await user.keyboard("{Backspace}");
    await user.keyboard("f");

    expect(bridge.undoCalls).toBe(0);
    expect(bridge.commands).toEqual([]);
    expect(dialog()).not.toBeNull();
  });

  it("drops what belonged to the old project: the selection, the transport and the chat", async () => {
    const { bridge, provider, user } = await renderApp(project, [says("Two notes, a D and an A."), says("Nothing yet.")]);
    const canvas = screen.getByLabelText("Piano roll");
    await click(canvas, onLow);
    await user.click(screen.getByLabelText("Ask Claude"));
    await user.keyboard("what is here?{Enter}");
    await screen.findByText("Two notes, a D and an A.");
    await user.click(screen.getByRole("button", { name: "Play" }));
    expect(screen.getByText("Playing")).toBeTruthy();
    await untilShownAsEdited();

    await user.keyboard("{Meta>}n{/Meta}");
    await answerUnsavedPrompt(user, "Don't Save");
    await user.click(within(dialog()!).getByRole("button", { name: "Create" }));

    await waitFor(() => expect(screen.queryByRole("status", { name: "Selected notes" })).toBeNull());
    expect(screen.getByText("Stopped")).toBeTruthy();
    expect(screen.queryByText("Two notes, a D and an A.")).toBeNull();
    expect(screen.queryByText("what is here?")).toBeNull();

    await user.click(await screen.findByLabelText("Ask Claude"));
    await user.keyboard("and now?{Enter}");
    await screen.findByText("Nothing yet.");
    expect(provider.requests[1].messages).toHaveLength(1);
    expect(bridge.contextCalls.at(-1)).toEqual({ notes: [] });
  });

  it("says that the chat and the undo history go with the old project", async () => {
    const { user } = await renderApp();
    await user.keyboard("{Meta>}n{/Meta}");
    expect(dialog()!.textContent).toMatch(/chat and the undo history start afresh/);
  });

  it("does not put the keyboard on Create, so ⌘N then Enter cannot replace the project by accident", async () => {
    const { bridge, user } = await renderApp();
    await user.keyboard("{Meta>}n{/Meta}");
    expect(document.activeElement).toBe(within(dialog()!).getByLabelText("Meter"));
    await user.keyboard("{Enter}");
    expect(bridge.newProjectCalls).toEqual([]);
  });

  it("asks the core once however many times Create is pressed", async () => {
    const { bridge, user } = await renderApp();
    await user.keyboard("{Meta>}n{/Meta}");
    const create = within(dialog()!).getByRole("button", { name: "Create" });
    await act(async () => {
      create.click();
      create.click();
    });
    expect(bridge.newProjectCalls).toHaveLength(1);
  });

  it("cannot be created from an open dialog once Claude has started answering", async () => {
    const { bridge, provider, user } = await renderApp(project, [says("Done thinking.")]);
    let release = () => {};
    provider.gate = new Promise<void>((resolve) => (release = resolve));
    await user.keyboard("{Meta>}n{/Meta}");
    await user.type(screen.getByLabelText("Ask Claude"), "hello{Enter}");

    const shown = dialog()!;
    for (const name of ["Create", "New from demo"]) {
      expect((within(shown).getByRole("button", { name }) as HTMLButtonElement).disabled).toBe(true);
    }
    expect(bridge.newProjectCalls).toEqual([]);
    await act(async () => release());
    await screen.findByText("Done thinking.");
  });

  it("is not offered while Claude is answering", async () => {
    const { provider, user } = await renderApp(project, [says("Done thinking.")]);
    let release = () => {};
    provider.gate = new Promise<void>((resolve) => (release = resolve));
    await user.click(screen.getByLabelText("Ask Claude"));
    await user.keyboard("hello{Enter}");

    await user.keyboard("{Meta>}n{/Meta}");
    expect(dialog()).toBeNull();
    expect(screen.getByRole("alert").textContent).toMatch(/Claude is answering/);

    await act(async () => release());
    await screen.findByText("Done thinking.");
    await untilShownAsEdited();
    await user.keyboard("{Meta>}n{/Meta}");
    await answerUnsavedPrompt(user, "Don't Save");
    expect(dialog()).not.toBeNull();
  });
});

describe("a project in 3/4", () => {
  const ROLL_PX = 768;
  const BAR_PX = ROLL_PX / 2;
  const BEAT_PX = BAR_PX / 3;
  const highRowSoTheRollShowsTheFixturePitches = { clipId: 1, noteId: 2, trackId: 1, pitch: 69, startTick: 0, durationTicks: 960, velocity: 100, lyric: "" };
  const lowRowOnBar2Beat1 = { clipId: 1, noteId: 1, trackId: 1, pitch: 50, startTick: 2_880, durationTicks: 960, velocity: 100, lyric: "" };
  const waltz: ProjectView = {
    ...project,
    timeSignature: { numerator: 3, denominator: 4 },
    ticksPerBar: 2_880,
    lengthTicks: 5_760,
    cycleRange: { startTick: 0, endTick: 5_760 },
    notes: [highRowSoTheRollShowsTheFixturePitches, lowRowOnBar2Beat1],
  };

  it("names positions in three-beat bars", async () => {
    await renderApp(waltz);
    await click(screen.getByLabelText("Piano roll"), { clientX: GUTTER + BAR_PX + 20, clientY: onLow.clientY });
    expect(screen.getByRole("status", { name: "Selected notes" }).textContent).toBe("D3 · 2.1.000 · 1/4");
  });

  it("sets the cycle to whole three-beat bars from a drag on the ruler", async () => {
    const { bridge } = await renderApp(waltz);
    await drag(screen.getByLabelText("Ruler"), { clientX: GUTTER + BAR_PX + 30 }, { clientX: GUTTER + BAR_PX + 200 });
    expect(bridge.commands).toEqual([{ type: "setCycle", startTick: 2_880, endTick: 5_760 }]);
  });

  it("adds a note on the grid step that was clicked, in bar 2 beat 3", async () => {
    const { bridge, user } = await renderApp(waltz);
    await user.selectOptions(screen.getByLabelText("Grid"), "960");
    const insideBar2Beat3OnAnEmptyRow = { clientX: GUTTER + BAR_PX + 2 * BEAT_PX + 40, clientY: 210 };
    await addNoteByHand(screen.getByLabelText("Piano roll"), insideBar2Beat3OnAnEmptyRow);
    expect(bridge.commands).toMatchObject([{ type: "addNote", startTick: 2_880 + 1_920, durationTicks: 960 }]);
  });
});
