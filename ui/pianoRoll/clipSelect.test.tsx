import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ProjectView } from "../bridge";
import { clipOverBars, createFakeBridge, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { click, low, onLow, openProposal, pressKey, project, ref, useFixedRollSize } from "../testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR = project.ticksPerBar;
const VERSE = 1;
const OUTRO = 2;
const twoClips: ProjectView = {
  ...project,
  tracks: [track(1, "Synth", { clips: [clipOverBars(VERSE, "Verse", 1, 1, BAR), clipOverBars(OUTRO, "Outro", 2, 1, BAR)] })],
};

async function renderApp(start: ProjectView = twoClips) {
  const bridge = createFakeBridge(start);
  const canvas = await renderLoaded(<App bridge={bridge} />);
  return { bridge, canvas };
}

const block = (name: string) => within(screen.getByRole("list", { name: "Clips" })).getByRole("listitem", { name: new RegExp(`^${name},`) });
const isSelected = (name: string) => block(name).getAttribute("aria-current") === "true";
const selectedBlocks = () => ["Verse", "Outro"].filter(isSelected);
const notesSelectedText = () => screen.queryByText(/notes? selected$/)?.textContent ?? null;

async function pressBlock(name: string) {
  await act(async () => {
    fireEvent.mouseDown(block(name), { button: 0 });
    fireEvent.mouseUp(block(name), { button: 0 });
  });
}

describe("selecting a clip by hand", () => {
  it("selects a clip when its block is pressed, and highlights only that block", async () => {
    await renderApp();

    await pressBlock("Outro");
    expect(selectedBlocks()).toEqual(["Outro"]);

    await pressBlock("Verse");
    expect(selectedBlocks()).toEqual(["Verse"]);
  });

  it("lets the clip go when a note is clicked, and lets the notes go when a block is pressed", async () => {
    const { canvas } = await renderApp();
    await pressBlock("Verse");

    await click(canvas, onLow);
    expect(selectedBlocks()).toEqual([]);
    expect(notesSelectedText()).toBe("1 note selected");

    await pressBlock("Verse");
    expect(selectedBlocks()).toEqual(["Verse"]);
    expect(notesSelectedText()).toBeNull();
  });

  it("lets the clip go on Escape", async () => {
    await renderApp();
    await pressBlock("Verse");

    await pressKey("Escape");

    expect(selectedBlocks()).toEqual([]);
  });

  it("leaves Delete to the notes: with notes selected after a clip, Delete deletes them", async () => {
    const { bridge, canvas } = await renderApp();
    await pressBlock("Verse");
    await pressKey("Delete");
    expect(bridge.commands).toEqual([]);

    await click(canvas, onLow);
    await pressKey("Delete");

    expect(bridge.commands).toEqual([{ type: "deleteNotes", notes: [ref(low)] }]);
  });

  it("rejects an open proposal on Escape and keeps the clip selected, then lets the clip go on a second Escape", async () => {
    const { bridge } = await renderApp({ ...twoClips, proposal: openProposal });
    await pressBlock("Verse");

    await pressKey("Escape");
    await waitFor(() => expect(bridge.rejectCalls).toBe(1));
    expect(selectedBlocks()).toEqual(["Verse"]);

    await pressKey("Escape");
    expect(selectedBlocks()).toEqual([]);
    expect(bridge.rejectCalls).toBe(1);
  });

  it("selects the clip with the pencil on, adding no note", async () => {
    const { bridge } = await renderApp();
    await pressKey("p");
    expect(screen.getByRole("button", { name: "Pencil" }).getAttribute("aria-pressed")).toBe("true");

    await pressBlock("Outro");
    await pressBlock("Outro");

    expect(selectedBlocks()).toEqual(["Outro"]);
    expect(bridge.commands).toEqual([]);
    expect(bridge.batches).toEqual([]);
  });
});
