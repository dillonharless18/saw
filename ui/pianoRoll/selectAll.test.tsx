// Seam: selecting every note with ⌘A, through the UI. The bridge is faked at
// the IPC boundary; selecting edits nothing, so it is never called.

import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import { createFakeBridge } from "../testing/fakeBridge";
import { click, high, low, onLow, openProposal, pressKey, project, ref, useFixedRollSize } from "../testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

async function renderApp(bridge = createFakeBridge(project)) {
  render(<App bridge={bridge} />);
  const canvas = await screen.findByLabelText("Piano roll");
  // Let the roll render at its measured size, so presses hit a laid-out grid.
  await act(async () => {});
  return { bridge, canvas };
}

const selectAll = (target?: Element) => pressKey("a", { metaKey: true }, target);

describe("⌘A", () => {
  it("selects every note, editing nothing", async () => {
    const { bridge } = await renderApp();

    const event = await selectAll();

    expect(screen.getByText("2 notes selected")).toBeTruthy();
    expect(bridge.commands).toEqual([]);
    expect(event.defaultPrevented).toBe(true);
  });

  it("adds the rest to a selection already made", async () => {
    const { canvas } = await renderApp();
    await click(canvas, onLow);

    await selectAll();

    expect(screen.getByText("2 notes selected")).toBeTruthy();
  });

  it("is what the next edit acts on", async () => {
    const { bridge } = await renderApp();
    await selectAll();

    await pressKey("Delete");

    expect(bridge.commands).toEqual([{ type: "deleteNotes", notes: [ref(low), ref(high)] }]);
  });

  it("takes over from text selected on the page, so the next copy is of the notes", async () => {
    const { bridge } = await renderApp();
    await selectAll();
    window.getSelection()?.selectAllChildren(screen.getByText("2 notes selected"));

    await selectAll();
    await pressKey("c", { metaKey: true });
    await pressKey("v", { metaKey: true });

    expect(bridge.batches).toHaveLength(1);
    expect(bridge.batches[0]).toHaveLength(2);
  });

  it("selects nothing in an empty project, and still keeps the key from the page", async () => {
    await renderApp(createFakeBridge({ ...project, notes: [] }));

    const event = await selectAll();

    expect(screen.queryByText(/selected/)).toBeNull();
    expect(event.defaultPrevented).toBe(true);
  });

  it("selects the notes while a proposal is open, without answering or switching it", async () => {
    const { bridge } = await renderApp(createFakeBridge({ ...project, proposal: openProposal }));

    await selectAll();

    expect(screen.getByText("2 notes selected")).toBeTruthy();
    expect(bridge.hearCalls).toEqual([]);
  });

  it.each(["Ask Claude", "Tempo"])("selects the text in the %s field, not the notes", async (label) => {
    await renderApp();

    const event = await selectAll(await screen.findByLabelText(label));

    expect(screen.queryByText(/selected/)).toBeNull();
    expect(event.defaultPrevented).toBe(false);
  });

  it("does nothing with Shift held as well", async () => {
    await renderApp();

    await pressKey("a", { metaKey: true, shiftKey: true });

    expect(screen.queryByText(/selected/)).toBeNull();
  });

  it("works from the roll after typing in the chat box", async () => {
    const { canvas } = await renderApp();
    const user = userEvent.setup();
    await user.click(await screen.findByLabelText("Ask Claude"));
    // A press on the roll takes the keyboard back from the chat box.
    await click(canvas, { clientX: 300, clientY: 300 }, { shiftKey: true });

    await selectAll(document.activeElement ?? undefined);

    expect(screen.getByText("2 notes selected")).toBeTruthy();
  });
});
