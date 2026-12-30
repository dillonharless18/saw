import { act, cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { SavedChatEntry, SetAsideView, TrackRow } from "../bridge";
import type { ToolCall } from "../model/provider";
import { headlineOn, rowsOn, unfold } from "../testing/cardRows";
import { createFakeBridge, KINDS_OF_CHANGE, LEFT_OUT, TAKEN_IN, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";
import { EarlierConversation } from "./EarlierConversation";
import { NO_ROWS_SEEN, savedEntry, type Entry } from "./entries";
import { nothing } from "./ProposalCard";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BASS = 2;
const twoTracks = { ...project, tracks: [...project.tracks, track(BASS, "Bass")] };

const writes = (id: string, on: string): ToolCall => ({
  id,
  name: "write_notes",
  input: { track: on, start_bar: 1, end_bar: 1, notes: "", variation: "", extend: false, summary: "A test change." },
});

const picks = (id: string, on: string, variation: string): ToolCall => ({ id, name: "pick_variation", input: { track: on, variation } });

const NOTES = { range: { startTick: 0, endTick: 3_840 }, removed: [], added: [{ pitch: 60, startTick: 0, durationTicks: 480, velocity: 100, lyric: "" }] };

async function renderApp(...scripts: Script[]) {
  const bridge = createFakeBridge(twoTracks);
  bridge.nextProposal = NOTES;
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  const user = userEvent.setup();
  await user.click(await screen.findByLabelText("Ask Claude"));
  await user.keyboard("write the synth and the bass{Enter}");
  await screen.findByText("Done.");
  return { bridge, user };
}

const bothTracks = asks(writes("w1", "Synth"), writes("w2", "Bass"));

const card = () => unfold(screen.getAllByRole("group", { name: "Proposed change" }).at(-1)!);

const take = (name: string) => within(card()).getByRole("switch", { name: `Take ${name}` });

const isOn = (name: string) => take(name).getAttribute("aria-checked") === "true";

const focusOn = (element: HTMLElement) => act(() => element.focus());

const acceptButtons = () => screen.queryAllByRole("button", { name: "Accept" });

describe("leaving a track out of a proposal", () => {
  it("gives each row a switch, on, named for the track, and taking a track out says so on its row and in the total", async () => {
    const { bridge, user } = await renderApp(bothTracks, says("Done."));

    expect([isOn("Synth"), isOn("Bass")]).toEqual([true, true]);
    expect(take("Bass").tagName).toBe("BUTTON");
    await user.click(take("Bass"));

    await waitFor(() => expect(isOn("Bass")).toBe(false));
    expect(bridge.leaveOutCalls).toEqual([{ trackId: BASS, leftOut: true }]);
    expect(rowsOn(card())).toEqual(["Synth: 1 note · 1 new", "Bass: left out, stays as it is"]);
    expect(within(card()).getByText(/^Proposed change:/).parentElement?.textContent).toBe("Proposed change: 1 note changed.");
  });

  it("is reached by the keyboard: Enter on the switch takes the track out and back in, as on every button in SAW", async () => {
    const { bridge, user } = await renderApp(bothTracks, says("Done."));

    focusOn(take("Synth"));
    await user.keyboard("{Enter}");
    await waitFor(() => expect(isOn("Synth")).toBe(false));
    focusOn(take("Synth"));
    await user.keyboard("{Enter}");

    await waitFor(() => expect(isOn("Synth")).toBe(true));
    expect(bridge.leaveOutCalls).toEqual([
      { trackId: 1, leftOut: true },
      { trackId: 1, leftOut: false },
    ]);
  });

  it("offers no Accept, on the card or over the roll, and Enter accepts nothing, with every track left out", async () => {
    const { bridge, user } = await renderApp(bothTracks, says("Done."));

    await user.click(take("Synth"));
    await waitFor(() => expect(isOn("Synth")).toBe(false));
    await user.click(take("Bass"));
    await waitFor(() => expect(isOn("Bass")).toBe(false));

    expect(acceptButtons()).toEqual([]);
    expect(screen.getAllByText("Every track is left out").length).toBeGreaterThan(0);
    expect(screen.queryByText(/Enter accepts/)).toBeNull();
    act(() => (document.activeElement as HTMLElement).blur());
    await user.keyboard("{Enter}");
    expect(bridge.acceptCalls).toEqual([]);
    expect(screen.getAllByRole("button", { name: "Reject" }).length).toBeGreaterThan(0);
  });

  it("accepts the tracks left in, and the accepted card says what was left out and offers to bring it back", async () => {
    const { bridge, user } = await renderApp(bothTracks, says("Done."));
    await user.click(take("Bass"));
    await waitFor(() => expect(isOn("Bass")).toBe(false));

    await user.click(acceptButtons()[0]);

    await waitFor(() => expect(bridge.acceptCalls).toHaveLength(1));
    const accepted = screen.getAllByRole("group", { name: "Proposed change" }).at(-1)!;
    await waitFor(() => expect(headlineOn(accepted)).toBe("Accepted: Synth, 1 new · Bass left out"));
    expect(rowsOn(unfold(accepted))).toEqual(["Synth: 1 note · 1 new", "Bass: left out"]);
    await user.click(within(accepted).getByRole("button", { name: "Bring back" }));
    await waitFor(() => expect(bridge.bringBackCalls).toEqual([1]));
  });

  it("shows a rejected card's left-out rows too, since bringing it back opens them", async () => {
    const { user } = await renderApp(bothTracks, says("Done."));
    await user.click(take("Bass"));
    await waitFor(() => expect(isOn("Bass")).toBe(false));

    await user.click(screen.getAllByRole("button", { name: "Reject" })[0]);

    const rejected = screen.getAllByRole("group", { name: "Proposed change" }).at(-1)!;
    await waitFor(() => expect(within(rejected).getByRole("button", { name: "Bring back" })).toBeTruthy());
    expect(rowsOn(unfold(rejected))).toEqual(["Synth: 1 note · 1 new", "Bass: 1 note · 1 new"]);
  });

  it("has no switch on a proposal of one track", async () => {
    await renderApp(asks(writes("w1", "Synth")), says("Done."));

    expect(within(card()).queryAllByRole("switch")).toEqual([]);
  });

  it("lets Claude leave a track out and take it back in by name", async () => {
    const { bridge } = await renderApp(bothTracks, asks(picks("p1", "Bass", LEFT_OUT)), asks(picks("p2", "Bass", TAKEN_IN)), says("Done."));

    expect(bridge.leaveOutCalls).toEqual([
      { trackId: BASS, leftOut: true },
      { trackId: BASS, leftOut: false },
    ]);
    expect(isOn("Bass")).toBe(true);
  });
});

describe("an accepted card that left a track out, reopened with the chat", () => {
  const TAKEN: TrackRow[] = [{ name: "Synth", notes: 1, kinds: [{ kind: "new", notes: 1 }], summary: "" }];
  const entry: Entry = { id: 1, from: "claude", text: "Here.", proposal: { id: 7 } };

  it("is saved with the tracks it left out and its number", () => {
    const saved = savedEntry(entry, [{ id: 7, variation: null, added: 1, step: 3, tracks: TAKEN, leftOut: ["Bass"] }], [3]);

    expect(saved.proposal).toEqual({ outcome: "accepted", variation: null, added: 1, undone: false, tracks: TAKEN, leftOut: ["Bass"], id: 7 });
  });

  it("is saved as before when nothing was left out", () => {
    const saved = savedEntry(entry, [{ id: 7, variation: null, added: 1, step: 3, tracks: TAKEN, leftOut: [] }], [3]);

    expect(saved.proposal).toEqual({ outcome: "accepted", variation: null, added: 1, undone: false, tracks: TAKEN });
  });

  it("says what was taken and what was left out, and brings the rest back while it is kept", async () => {
    const earlier: SavedChatEntry[] = [{ from: "claude", text: "Here.", proposal: { outcome: "accepted", variation: null, added: 1, undone: false, tracks: TAKEN, leftOut: ["Bass"], id: 7 } }];
    const rest: SetAsideView = { id: 7, why: "leftOut", pickedForAll: 0, variations: [{ label: "" }], tracks: [], cantBringBack: null };
    const broughtBack: number[] = [];
    render(
      <EarlierConversation
        earlier={earlier}
        kinds={KINDS_OF_CHANGE}
        kept={{ setAside: [rest], broughtBack: new Set(), seen: NO_ROWS_SEEN, onBringBack: (id) => broughtBack.push(id) }}
        lyrics={[]}
        editing={{ onEdit: nothing, onRestore: nothing } as never}
      />,
    );

    const shown = screen.getByRole("group", { name: "Proposed change" });
    expect(headlineOn(shown)).toBe("Accepted: Synth, 1 new · Bass left out");
    expect(rowsOn(unfold(shown))).toEqual(["Synth: 1 note · 1 new", "Bass: left out"]);
    await userEvent.setup().click(within(shown).getByRole("button", { name: "Bring back" }));
    expect(broughtBack).toEqual([7]);
  });
});
