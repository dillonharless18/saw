import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import { MAX_TOOL_CALLS } from "../model/chat";
import type { ToolCall } from "../model/provider";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";
import { CARRY_ON } from "./replyOutcome";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SONG = "Song";

const adds = (id: string, name: string): ToolCall => ({
  id,
  name: "change_track",
  input: { operation: "add", track: null, name, sound: "bass" },
});

const writes = (id: string, bar: number): ToolCall => ({
  id,
  name: "write_notes",
  input: { track: "Synth", start_bar: bar, end_bar: bar, notes: "", variation: "", extend: false, summary: "A test change." },
});

const ADDED = 2;
const settingUpThenWritingUntilTheCap: Script[] = [
  asks(adds("a1", "Keys"), adds("a2", "Pad")),
  ...Array.from({ length: MAX_TOOL_CALLS - ADDED }, (_, i) => asks(writes(`w${i}`, i + 1))),
];
const CUT_OFF = `Claude stopped after ${MAX_TOOL_CALLS} steps. It wrote Synth, bars 1 to ${MAX_TOOL_CALLS - ADDED}. Keys and Pad are still empty.`;

async function renderApp(scripts: Script[]) {
  const bridge = createFakeBridge(project);
  bridge.savedAs = SONG;
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

async function askAndRunIntoTheCap(user: ReturnType<typeof userEvent.setup>) {
  await user.click(await screen.findByLabelText("Ask Claude"));
  await user.keyboard("make me a track{Enter}");
  return (await screen.findByText(CUT_OFF)).closest("[data-entry]") as HTMLElement;
}

const carryOnButtons = () => screen.queryAllByRole("button", { name: "Carry on" });

describe("a question cut off at the cap", () => {
  it("says what Claude wrote and which of the tracks it added are still empty, under the proposal it made", async () => {
    const { user } = await renderApp(settingUpThenWritingUntilTheCap);

    const notice = await askAndRunIntoTheCap(user);

    expect(within(notice).getByRole("group", { name: "Proposed change" })).toBeTruthy();
    expect(within(notice).getByRole("button", { name: "Carry on" })).toBeTruthy();
  });

  it("is carried on by one follow-up, whose notes join the open proposal", async () => {
    const carriesOn: Script[] = [...settingUpThenWritingUntilTheCap, asks(writes("k1", 39)), says("Finished.")];
    const { bridge, provider, user } = await renderApp(carriesOn);
    const notice = await askAndRunIntoTheCap(user);
    const requestsAtTheCap = provider.requests.length;

    await user.click(within(notice).getByRole("button", { name: "Carry on" }));
    await screen.findByText("Finished.");

    expect(provider.requests).toHaveLength(requestsAtTheCap + 2);
    const carryOnRequest = provider.requests[requestsAtTheCap].messages;
    expect(carryOnRequest.filter((m) => m.role === "user" && m.text.endsWith(CARRY_ON))).toHaveLength(1);
    expect(carryOnRequest.at(-2)).toMatchObject({ role: "user", text: expect.stringContaining("You were stopped after") });
    expect(bridge.writeCalls.at(-1)?.into).toBe(bridge.openProposal?.id);
    expect(new Set(bridge.writeCalls.slice(1).map((write) => write.into))).toEqual(new Set([bridge.openProposal?.id]));
    expect(screen.getAllByRole("group", { name: "Proposed change" })).toHaveLength(1);
    expect(screen.getByText(CARRY_ON)).toBeTruthy();
    expect(carryOnButtons()).toEqual([]);
  });

  it("offers Carry on only on the latest entry, and not while Claude is answering", async () => {
    const { user } = await renderApp([...settingUpThenWritingUntilTheCap, says("Something else.")]);
    await askAndRunIntoTheCap(user);
    expect(carryOnButtons()).toHaveLength(1);

    await user.click(screen.getByLabelText("Ask Claude"));
    await user.keyboard("never mind{Enter}");

    expect(carryOnButtons()).toEqual([]);
    await screen.findByText("Something else.");
    expect(carryOnButtons()).toEqual([]);
  });

  it("is kept in the saved chat, its notice with it", async () => {
    const { bridge, user } = await renderApp(settingUpThenWritingUntilTheCap);
    await askAndRunIntoTheCap(user);

    await waitFor(() =>
      expect(bridge.chats[SONG]).toEqual([
        { from: "user", text: "make me a track" },
        expect.objectContaining({ from: "notice", text: CUT_OFF, proposal: { outcome: "setaside", id: 1 } }),
      ]),
    );
  });
});
