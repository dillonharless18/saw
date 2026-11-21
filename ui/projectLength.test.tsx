// Seam: the project's length, set by hand in the header, through the UI.
// The bridge is faked at the IPC boundary; `respond` plays the Rust core.

import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ProjectView } from "./bridge";
import { createFakeBridge } from "./testing/fakeBridge";
import { click, GUTTER, project, useFixedRollSize } from "./testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

/** The fixture project made `bars` long, as the core would return it. */
const lengthened = (bars: number): ProjectView => ({
  ...project,
  lengthBars: bars,
  lengthTicks: bars * 3_840,
  loopRange: { startTick: 0, endTick: bars * 3_840 },
});

async function renderApp() {
  const bridge = createFakeBridge(project);
  bridge.respond = (command) => ({
    project: command.type === "setLength" ? lengthened(command.bars) : project,
    notes: [],
  });
  render(<App bridge={bridge} />);
  const canvas = await screen.findByLabelText("Piano roll");
  await act(async () => {});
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

  it("hands the keyboard back after Enter, so the change can be undone at once", async () => {
    const { bridge, bars, user } = await renderApp();
    await user.clear(bars);
    await user.type(bars, "8{Enter}");
    expect(document.activeElement).not.toBe(bars);

    await user.keyboard("{Meta>}z{/Meta}");
    await user.keyboard(" ");

    expect(bridge.undoCalls).toBe(1);
    expect(bridge.toggleCalls).toBe(1);
    // One command for one change: pressing Enter and leaving the field are not two.
    expect(bridge.commands).toEqual([{ type: "setLength", bars: 8 }]);
  });

  it("follows the length when an undo changes it", async () => {
    const { bridge, bars, user } = await renderApp();
    await user.clear(bars);
    await user.type(bars, "8{Enter}");
    expect(bars.value).toBe("8");
    bridge.respondHistory = () => ({ project, notes: [] }); // the core puts 2 bars back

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

  it("sets the length on leaving the field", async () => {
    const { bridge, bars, user } = await renderApp();

    await user.clear(bars);
    await user.type(bars, "4");
    expect(bridge.commands).toEqual([]); // not while typing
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

  it("snaps back from a value that is not 1 to 999 without asking the core", async () => {
    const { bridge, bars, user } = await renderApp();
    for (const nonsense of ["0", "1000", "-3", "2.5", ""]) {
      await user.click(bars);
      await user.clear(bars);
      if (nonsense) await user.type(bars, nonsense);
      await user.keyboard("{Enter}");
      expect(bars.value).toBe("2");
      // And it says what is allowed.
      expect(screen.getByRole("alert").textContent).toContain("1 to 999 bars");
    }
    expect(bridge.commands).toEqual([]);

    // The hint goes once a good value is entered.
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
    await click(canvas, { clientX: 90, clientY: 430 }); // select a note
    await user.click(bars);
    await user.keyboard("{Backspace}1 2");
    expect(bridge.toggleCalls).toBe(0);
    expect(bridge.commands.filter((c) => c.type === "deleteNotes")).toEqual([]);
  });
});

describe("the roll after the length changes", () => {
  it("spans the whole project, so a click lands in the new bars", async () => {
    const { bridge, bars, canvas, user } = await renderApp();
    await user.clear(bars);
    await user.type(bars, "4{Enter}");
    await act(async () => {});

    // 4 bars now cross the same 768 px: 0.05 px per tick. Grid x 600 is tick 12_000, in bar 4.
    fireEvent.mouseDown(canvas, { button: 0, clientX: GUTTER + 600, clientY: 230 });
    fireEvent.mouseUp(window, { clientX: GUTTER + 600, clientY: 230 });
    await act(async () => {});

    expect(bridge.commands.at(-1)).toMatchObject({ type: "addNote", startTick: 12_000 });
  });

  it("spans the project even when the loop covers only part of it", async () => {
    const bridge = createFakeBridge({ ...lengthened(4), loopRange: { startTick: 3_840, endTick: 7_680 } });
    render(<App bridge={bridge} />);
    const canvas = await screen.findByLabelText("Piano roll");
    await act(async () => {});

    // Grid x 0 is the start of the project (tick 0), not the start of the loop.
    fireEvent.mouseDown(canvas, { button: 0, clientX: GUTTER + 1, clientY: 230 });
    fireEvent.mouseUp(window, { clientX: GUTTER + 1, clientY: 230 });
    await act(async () => {});

    expect(bridge.commands.at(-1)).toMatchObject({ type: "addNote", startTick: 0 });
  });
});
