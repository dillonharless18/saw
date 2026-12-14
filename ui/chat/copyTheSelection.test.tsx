import { cleanup, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ToolCall } from "../model/provider";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { click, low, onLow, project, ref, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR_3 = 2 * 3_840;
const SIXTEENTH = 240;
const EIGHTH = 480;

const copyToBar3: ToolCall = {
  id: "c1",
  name: "copy_bars",
  input: { source: "selection", track: "", every_track: false, from_start_bar: 0, from_end_bar: 0, to_start_bar: 3, to_beat: 0, times: 1, variation: "", extend: false, on_top: true, summary: "The low note again in bar 3." },
};

describe("Claude copying the selection", () => {
  it("opens a proposal holding the selected notes copied to the bar asked for", async () => {
    const bridge = createFakeBridge(project);
    const provider = createScriptedProvider(asks(copyToBar3), says("I copied it to bar 3."));
    const canvas = await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
    const user = userEvent.setup();
    await click(canvas, onLow);

    await user.click(await screen.findByLabelText("Ask Claude"));
    await user.keyboard("copy this to bar 3{Enter}");
    await screen.findByText("I copied it to bar 3.");

    expect(bridge.copyNotesCalls).toEqual([
      { notes: [ref(low)], gridTicks: SIXTEENTH, track: null, toTrack: null, toStartBar: 3, toBeat: 0, times: 1, variation: null, into: null, summary: "The low note again in bar 3." },
    ]);
    expect(bridge.openProposal?.parts.flatMap((part) => part.added)).toEqual([
      { pitch: low.pitch, startTick: BAR_3, durationTicks: low.durationTicks, velocity: low.velocity, lyric: "" },
    ]);
    const card = await screen.findByRole("group", { name: "Proposed change" });
    expect(card.closest("[data-entry]")?.textContent).toContain("I copied it to bar 3.");
  });

  it("places the copy by the Grid step the user has when Claude copies it", async () => {
    const bridge = createFakeBridge(project);
    const provider = createScriptedProvider(asks(copyToBar3), says("I copied it to bar 3."));
    const canvas = await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
    const user = userEvent.setup();
    await click(canvas, onLow);
    await user.selectOptions(screen.getByLabelText("Grid"), String(EIGHTH));

    await user.click(await screen.findByLabelText("Ask Claude"));
    await user.keyboard("copy this to bar 3{Enter}");
    await screen.findByText("I copied it to bar 3.");

    expect(bridge.copyNotesCalls.map((copy) => copy.gridTicks)).toEqual([EIGHTH]);
  });
});
