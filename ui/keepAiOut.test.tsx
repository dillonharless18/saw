import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ToolCall } from "./model/provider";
import { rowsOn, unfold } from "./testing/cardRows";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "./testing/scriptedProvider";
import { openTrackMenu } from "./testing/trackMenu";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BASS = 2;
const twoTracks = { ...project, tracks: [...project.tracks, track(BASS, "Bass")] };

const NOTES = { range: { startTick: 0, endTick: 3_840 }, removed: [], added: [{ pitch: 60, startTick: 0, durationTicks: 480, velocity: 100, lyric: "" }] };

const writes = (id: string, on: string): ToolCall => ({
  id,
  name: "write_notes",
  input: { track: on, start_bar: 1, end_bar: 1, notes: "", variation: "", extend: false, summary: "A test change." },
});

async function renderApp(...scripts: Script[]) {
  const bridge = createFakeBridge(twoTracks);
  bridge.nextProposal = NOTES;
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  const user = userEvent.setup();
  return { bridge, user };
}

async function askClaude(user: ReturnType<typeof userEvent.setup>) {
  await user.click(await screen.findByLabelText("Ask Claude"));
  await user.keyboard("write it{Enter}");
  await screen.findByText("Done.");
}

const keepAiOut = (name: string) => screen.getByRole("button", { name: `${name}: keep AI out` });

const card = () => unfold(screen.getAllByRole("group", { name: "Proposed change" }).at(-1)!);

const take = (name: string) => within(card()).getByRole("switch", { name: `Take ${name}` });

describe("Keep AI Out on a track", () => {
  it("is a switch on the track head, named for the track, that sends one edit and shows it is on", async () => {
    const { bridge, user } = await renderApp();

    expect(keepAiOut("Synth").getAttribute("aria-pressed")).toBe("false");
    await user.click(keepAiOut("Synth"));

    await waitFor(() => expect(keepAiOut("Synth").getAttribute("aria-pressed")).toBe("true"));
    expect(bridge.commands).toEqual([{ type: "setTrackLocked", trackId: 1, locked: true }]);
  });

  it("is reached by the keyboard", async () => {
    const { bridge, user } = await renderApp();

    act(() => keepAiOut("Bass").focus());
    await user.keyboard("{Enter}");

    await waitFor(() => expect(keepAiOut("Bass").getAttribute("aria-pressed")).toBe("true"));
    expect(bridge.commands).toEqual([{ type: "setTrackLocked", trackId: BASS, locked: true }]);
  });

  it("is in the track's menu as a check item", async () => {
    const { bridge } = await renderApp();

    const item = within(openTrackMenu("Synth")).getByRole("menuitemcheckbox", { name: /Keep AI Out/ });
    expect(item.getAttribute("aria-checked")).toBe("false");
    fireEvent.click(item);

    await waitFor(() => expect(bridge.commands).toEqual([{ type: "setTrackLocked", trackId: 1, locked: true }]));
    expect(within(openTrackMenu("Synth")).getByRole("menuitemcheckbox", { name: /Keep AI Out/ }).getAttribute("aria-checked")).toBe("true");
  });

  it("tells the piano roll of a kept-out track that the user's own edits still work", async () => {
    const { user } = await renderApp();

    expect(screen.queryByRole("note")).toBeNull();
    await user.click(keepAiOut("Synth"));

    expect(await screen.findByRole("note")).toHaveProperty("textContent", "AI keeps out of Synth · your edits work as always");
  });

  it("leaves an open proposal open: the kept-out track's row says so and cannot be taken, the rest still can", async () => {
    const { user } = await renderApp(asks(writes("w1", "Synth"), writes("w2", "Bass")), says("Done."));
    await askClaude(user);

    await user.click(keepAiOut("Synth"));

    await waitFor(() => expect(rowsOn(card())).toEqual(["Synth: AI kept out, stays as it is", "Bass: 1 note · 1 new"]));
    expect(take("Synth")).toHaveProperty("disabled", true);
    expect(screen.getAllByRole("button", { name: "Accept" }).length).toBeGreaterThan(0);
  });

  it("says nothing can be accepted when every track the proposal changes keeps AI out", async () => {
    const { user } = await renderApp(asks(writes("w1", "Synth")), says("Done."));
    await askClaude(user);

    await user.click(keepAiOut("Synth"));

    const bar = screen.getByRole("region", { name: "Proposal" });
    await waitFor(() => expect(within(bar).getByText("You keep AI out of Synth: nothing here can be accepted")).toBeTruthy());
    expect(screen.queryAllByRole("button", { name: "Accept" })).toEqual([]);
  });
});
