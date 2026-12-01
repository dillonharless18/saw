import { act, cleanup, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ProjectView } from "./bridge";
import { createFakeBridge } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { addNoteByHand, click, GRID_STEP, GUTTER, onLow, project, useFixedRollSize } from "./testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const lengthenedAsTheCoreReturnsItWithItsClipsUnchanged = (bars: number): ProjectView => ({
  ...project,
  lengthBars: bars,
  lengthTicks: bars * 3_840,
  cycleRange: { startTick: 0, endTick: bars * 3_840 },
});

async function renderApp() {
  const bridge = createFakeBridge(project);
  bridge.respond = (command) => ({
    project: command.type === "setLength" ? lengthenedAsTheCoreReturnsItWithItsClipsUnchanged(command.bars) : project,
    notes: [],
  });
  const canvas = await renderLoaded(<App bridge={bridge} />);
  const bars = screen.getByLabelText("Bars") as HTMLInputElement;
  return { bridge, canvas, bars, user: userEvent.setup() };
}

describe("the Bars field", () => {
  it("shows the project's length", async () => {
    const { bars } = await renderApp();
    expect(bars.value).toBe("2");
  });

  it("sets the length on Enter and shows what the core returns", async () => {
    const { bridge, bars, user } = await renderApp();

    await user.clear(bars);
    await user.type(bars, "8{Enter}");

    expect(bridge.commands).toEqual([{ type: "setLength", bars: 8 }]);
    expect(bars.value).toBe("8");
  });

  it("hands the keyboard back after Enter, so the change can be undone at once, sending one command for the one change", async () => {
    const { bridge, bars, user } = await renderApp();
    await user.clear(bars);
    await user.type(bars, "8{Enter}");
    expect(document.activeElement).not.toBe(bars);

    await user.keyboard("{Meta>}z{/Meta}");
    await user.keyboard(" ");

    expect(bridge.undoCalls).toBe(1);
    expect(bridge.toggleCalls).toBe(1);
    expect(bridge.commands).toEqual([{ type: "setLength", bars: 8 }]);
  });

  it("follows the length when an undo changes it", async () => {
    const { bridge, bars, user } = await renderApp();
    await user.clear(bars);
    await user.type(bars, "8{Enter}");
    expect(bars.value).toBe("8");
    const theCorePutsTwoBarsBack = () => ({ project, notes: [] });
    bridge.respondHistory = theCorePutsTwoBarsBack;

    await user.keyboard("{Meta>}z{/Meta}");

    await waitFor(() => expect(bars.value).toBe("2"));
  });

  it("shows the real length again if the core refuses a value", async () => {
    const { bridge, bars, user } = await renderApp();
    bridge.respond = () => {
      throw "a project must be 1 to 999 bars long (got 500)";
    };

    await user.clear(bars);
    await user.type(bars, "500{Enter}");

    await waitFor(() => expect(bars.value).toBe("2"));
  });

  it("sets the length on leaving the field, not while typing", async () => {
    const { bridge, bars, user } = await renderApp();

    await user.clear(bars);
    await user.type(bars, "4");
    expect(bridge.commands).toEqual([]);
    await user.tab();

    expect(bridge.commands).toEqual([{ type: "setLength", bars: 4 }]);
  });

  it("sends nothing when the length is unchanged", async () => {
    const { bridge, bars, user } = await renderApp();
    await user.click(bars);
    await user.tab();
    await user.click(bars);
    await user.clear(bars);
    await user.type(bars, "2{Enter}");
    expect(bridge.commands).toEqual([]);
  });

  it("snaps back from a value that is not 1 to 999 without asking the core, saying what is allowed until a good value is entered", async () => {
    const { bridge, bars, user } = await renderApp();
    for (const nonsense of ["0", "1000", "-3", "2.5", ""]) {
      await user.click(bars);
      await user.clear(bars);
      if (nonsense) await user.type(bars, nonsense);
      await user.keyboard("{Enter}");
      expect(bars.value).toBe("2");
      expect(screen.getByRole("alert").textContent).toContain("1 to 999 bars");
    }
    expect(bridge.commands).toEqual([]);

    await user.click(bars);
    await user.clear(bars);
    await user.type(bars, "4{Enter}");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("gives up an unfinished edit on Escape", async () => {
    const { bridge, bars, user } = await renderApp();
    await user.clear(bars);
    await user.type(bars, "16{Escape}");
    expect(bars.value).toBe("2");
    expect(bridge.commands).toEqual([]);
  });

  it("does not play, delete or pick variations while you type in it", async () => {
    const { bridge, bars, canvas, user } = await renderApp();
    await click(canvas, onLow);
    await user.click(bars);
    await user.keyboard("{Backspace}1 2");
    expect(bridge.toggleCalls).toBe(0);
    expect(bridge.commands.filter((c) => c.type === "deleteNotes")).toEqual([]);
  });
});

describe("the roll after the length changes", () => {
  it("spans the whole project, and a note added in a new bar, where no clip is, comes with a clip over it in one edit", async () => {
    const { bridge, bars, canvas, user } = await renderApp();
    await user.clear(bars);
    await user.type(bars, "4{Enter}");
    await act(async () => {});

    const pxPerTickWithFourBarsAcrossTheSame768Px = 768 / (4 * 3_840);
    const atTick12000InBar4 = { clientX: GUTTER + 12_000 * pxPerTickWithFourBarsAcrossTheSame768Px, clientY: 230 };
    await addNoteByHand(canvas, atTick12000InBar4);

    expect(bridge.commands).toEqual([{ type: "setLength", bars: 4 }]);
    const [fill, add] = bridge.batches.at(-1) ?? [];
    expect(add).toMatchObject({ type: "addNote", trackId: 1, startTick: 12_000, durationTicks: GRID_STEP });
    expect(fill).toEqual({ type: "fillGaps", trackId: 1, startTick: 12_000, endTick: 12_000 + GRID_STEP });
  });

  it("spans the project even when the cycle covers only part of it, its left edge the project's start and not the cycle's", async () => {
    const bridge = createFakeBridge({ ...lengthenedAsTheCoreReturnsItWithItsClipsUnchanged(4), cycleRange: { startTick: 3_840, endTick: 7_680 } });
    const canvas = await renderLoaded(<App bridge={bridge} />);

    await addNoteByHand(canvas, { clientX: GUTTER + 1, clientY: 230 });

    expect(bridge.commands.at(-1)).toMatchObject({ type: "addNote", startTick: 0 });
  });
});
