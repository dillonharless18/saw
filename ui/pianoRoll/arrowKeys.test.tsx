import { cleanup, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import { clipOverBars, createFakeBridge, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import {
  click,
  GRID_STEP,
  high,
  low,
  onHigh,
  onLow,
  openProposal,
  pressKey,
  setTheGrid,
  project,
  ref,
  useFixedRollSize,
} from "../testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SEMITONE = 1;
const OCTAVE = 12 * SEMITONE;

async function renderApp(bridge = createFakeBridge(project)) {
  const canvas = await renderLoaded(<App bridge={bridge} />);
  return { bridge, canvas };
}

const refusedAsTauriRefuses = (commandErrorText: string): never => {
  throw commandErrorText;
};

const moved = (deltaTicks: number, deltaPitch: number, notes = [ref(low)]) => ({
  type: "moveNotes",
  notes,
  deltaTicks,
  deltaPitch,
});

describe("moving the selection with the arrow keys", () => {
  it.each([
    ["ArrowUp", {}, moved(0, SEMITONE)],
    ["ArrowDown", {}, moved(0, -SEMITONE)],
    ["ArrowUp", { shiftKey: true }, moved(0, OCTAVE)],
    ["ArrowDown", { shiftKey: true }, moved(0, -OCTAVE)],
    ["ArrowRight", {}, moved(GRID_STEP, 0)],
  ])("%s %o moves it, and the page does not scroll as well", async (key, init, command) => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    const event = await pressKey(key, init);

    expect(bridge.commands).toEqual([command]);
    expect(event.defaultPrevented).toBe(true);
  });

  it("ArrowLeft moves a note a grid step earlier inside its clip, and the page does not scroll as well", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onHigh);

    const event = await pressKey("ArrowLeft");

    expect(bridge.commands).toEqual([moved(-GRID_STEP, 0, [ref(high)])]);
    expect(event.defaultPrevented).toBe(true);
  });

  it("moves every selected note together", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await click(canvas, onHigh, { shiftKey: true });

    await pressKey("ArrowUp");

    expect(bridge.commands).toEqual([moved(0, SEMITONE, [ref(low), ref(high)])]);
  });

  it("nudges by the step the Grid is set to", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await setTheGrid(480);

    await pressKey("ArrowRight");

    expect(bridge.commands).toEqual([moved(480, 0)]);
  });

  it("keeps the selection and shows the notes where the core put them", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    expect(screen.getByLabelText("Selected notes").textContent).toMatch(/^D3 · /);
    bridge.respond = () => ({ project: { ...project, notes: [{ ...low, pitch: low.pitch + SEMITONE }, high] }, notes: [ref(low)] });

    await pressKey("ArrowUp");

    expect(screen.getByText("1 note selected")).toBeTruthy();
    expect(screen.getByLabelText("Selected notes").textContent).toMatch(/^D#3 · /);
  });

  it("is undone like any other edit, one press at a time", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await pressKey("ArrowUp");

    await pressKey("z", { metaKey: true });

    expect(bridge.commands).toHaveLength(1);
    expect(bridge.undoCalls).toBe(1);
  });

  it("moves again for each repeat of a held key", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    await pressKey("ArrowUp");
    await pressKey("ArrowUp", { repeat: true });

    expect(bridge.commands).toHaveLength(2);
  });

  it("leaves every note where it was when the core refuses the move, and asks the core again what it holds", async () => {
    const bridge = createFakeBridge(project);
    const { canvas } = await renderApp(bridge);
    await click(canvas, onLow);
    await click(canvas, onHigh, { shiftKey: true });
    const before = screen.getByLabelText("Selected notes").textContent;
    const asked = bridge.projectCalls;
    bridge.respond = () => refusedAsTauriRefuses("note 1 would be out of range");

    await pressKey("ArrowDown", { shiftKey: true });

    expect(screen.getByText("2 notes selected")).toBeTruthy();
    expect(screen.getByLabelText("Selected notes").textContent).toBe(before);
    expect(bridge.projectCalls).toBe(asked + 1);
  });
});

describe("an arrow move the core refuses", () => {
  it("says why in the notice line", async () => {
    const bridge = createFakeBridge(project);
    const { canvas } = await renderApp(bridge);
    await click(canvas, onLow);
    bridge.respond = () => refusedAsTauriRefuses("note 1 would be out of range");

    await pressKey("ArrowUp");

    expect((await screen.findByRole("alert")).textContent).toBe("Could not move the notes: note 1 would be out of range");
  });

  it("takes the notice away when the next move goes through", async () => {
    const bridge = createFakeBridge(project);
    const { canvas } = await renderApp(bridge);
    await click(canvas, onLow);
    const answers = bridge.respond;
    bridge.respond = () => refusedAsTauriRefuses("note 1 would be out of range");
    await pressKey("ArrowUp");
    await screen.findByRole("alert");
    bridge.respond = answers;

    await pressKey("ArrowDown");

    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("takes the notice away when the next hand edit of another kind goes through", async () => {
    const bridge = createFakeBridge(project);
    const { canvas } = await renderApp(bridge);
    await click(canvas, onLow);
    const answers = bridge.respond;
    bridge.respond = () => refusedAsTauriRefuses("note 1 would be out of range");
    await pressKey("ArrowUp");
    await screen.findByRole("alert");
    bridge.respond = answers;

    await pressKey("Delete");

    expect(bridge.commands.at(-1)).toEqual({ type: "deleteNotes", notes: [ref(low)] });
    expect(screen.queryByRole("alert")).toBeNull();
  });
});

describe("an arrow move that would take a note out of its clip", () => {
  const BAR = project.ticksPerBar;
  const verse = clipOverBars(1, "Verse", 1, 1, BAR);
  const lastOfTheVerse = { ...low, startTick: BAR - GRID_STEP };
  const verseThenNothing = { ...project, notes: [lastOfTheVerse], tracks: [track(1, "Synth", { clips: [verse] })] };

  it("sends nothing and says which edge of which clip is in the way", async () => {
    const bridge = createFakeBridge(verseThenNothing);
    await renderApp(bridge);
    await pressKey("a", { metaKey: true });

    await pressKey("ArrowRight");

    expect(bridge.commands).toEqual([]);
    expect(screen.getByRole("alert").textContent).toBe(
      "Could not move the notes: a note would leave the clip \u201cVerse\u201d, which ends at bar 1.",
    );
  });

  it("goes through, and takes the notice away, when it keeps the note inside", async () => {
    const bridge = createFakeBridge(verseThenNothing);
    await renderApp(bridge);
    await pressKey("a", { metaKey: true });
    await pressKey("ArrowRight");

    await pressKey("ArrowLeft");

    expect(bridge.commands).toEqual([moved(-GRID_STEP, 0, [ref(lastOfTheVerse)])]);
    expect(screen.queryByRole("alert")).toBeNull();
  });
});

describe("arrow keys that are not for the notes", () => {
  it("do nothing with no selection, and leave the key to the page", async () => {
    const { bridge } = await renderApp();

    const event = await pressKey("ArrowUp");

    expect(bridge.commands).toEqual([]);
    expect(event.defaultPrevented).toBe(false);
  });

  it("do nothing sideways with Option held, where Up and Down are the velocity's", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    const right = await pressKey("ArrowRight", { altKey: true });

    expect(bridge.commands).toEqual([]);
    expect(right.defaultPrevented).toBe(false);
  });

  it.each([{ metaKey: true }, { ctrlKey: true }])("do nothing with %o held", async (init) => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    const up = await pressKey("ArrowUp", init);
    const right = await pressKey("ArrowRight", init);

    expect(bridge.commands).toEqual([]);
    expect(up.defaultPrevented || right.defaultPrevented).toBe(false);
  });

  it("do nothing sideways with Shift held", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    await pressKey("ArrowRight", { shiftKey: true });

    expect(bridge.commands).toEqual([]);
  });

  it("move the cursor in the chat box, not the notes", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    const user = userEvent.setup();
    await user.click(await screen.findByLabelText("Ask Claude"));

    await user.keyboard("up{ArrowUp}{ArrowLeft}");

    expect(bridge.commands).toEqual([]);
  });

  it("are left to the Grid menu when it has the keyboard", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    const event = await pressKey("ArrowDown", {}, screen.getByLabelText("Grid"));

    expect(bridge.commands).toEqual([]);
    expect(event.defaultPrevented).toBe(false);
  });

  it("are the Tempo field's when it has the keyboard: they nudge the tempo, not the notes", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    await pressKey("ArrowUp", {}, screen.getByLabelText("Tempo"));

    expect(bridge.commands).toEqual([]);
    expect(bridge.dragCalls.map((call) => call.type)).toEqual(["tempo"]);
  });

  it("do nothing while a proposal is open, so a stray arrow cannot discard it", async () => {
    const { bridge, canvas } = await renderApp(createFakeBridge({ ...project, proposal: openProposal }));
    await click(canvas, onLow);
    expect(screen.getByText("1 note selected")).toBeTruthy();

    await pressKey("ArrowUp");

    expect(bridge.commands).toEqual([]);
  });
});
