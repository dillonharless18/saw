import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ProjectView, SavedChatEntry } from "../bridge";
import type { ToolCall } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { summariesOn, unfold } from "../testing/cardRows";
import { createFakeBridge, KINDS_OF_CHANGE, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";
import { NO_ANSWERS, ProposalCard } from "./ProposalCard";
import { proposalBar } from "../testing/proposalBar";

beforeEach(useFixedRollSize);
afterEach(cleanup);

type Fake = ReturnType<typeof createFakeBridge>;

const KEYS_SAID = "Stabbed chords on the off-beats, opening out into held chords in bar 8 as the chorus comes in.";
const BASS_SAID = "The bass walks up to the chorus instead of sitting on the root.";
const WROTE = "I wrote chords and a bassline.";
const SONG = "Song";

const keysAndBass: ProjectView = {
  ...project,
  tracks: [track(1, "Keys"), track(2, "Bass", { sound: "bass" })],
};

const writing = (id: string, trackName: string, summary: string): ToolCall => ({
  id,
  name: "write_notes",
  input: { track: trackName, start_bar: 1, end_bar: 1, notes: "", variation: "", extend: false, summary },
});

const CHORDS_AND_BASSLINE: Script[] = [asks(writing("w1", "Keys", KEYS_SAID), writing("w2", "Bass", BASS_SAID)), says(WROTE)];

async function renderApp(scripts: Script[], setUp: (bridge: Fake) => void = () => {}) {
  const bridge = createFakeBridge(keysAndBass);
  bridge.nextProposal = { ...bridge.nextProposal, added: [{ pitch: 36, startTick: 0, durationTicks: 240, velocity: 100, lyric: "" }] };
  setUp(bridge);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, user: userEvent.setup() };
}

async function proposedChordsAndBassline(setUp?: (bridge: Fake) => void) {
  const shown = await renderApp(CHORDS_AND_BASSLINE, setUp);
  await askClaude(shown.user, "chords and a bassline", WROTE);
  return { ...shown, card: unfold(screen.getByRole("group", { name: "Proposed change" })) };
}

const summaryOn = (card: HTMLElement, said: string) => within(card).getByRole("button", { name: said });

describe("each track's summary on a proposal card", () => {
  it("is shown under the track's counts, each track with its own", async () => {
    const { card } = await proposedChordsAndBassline();

    expect(summariesOn(card)).toEqual([KEYS_SAID, BASS_SAID]);
  });

  it("shows its first two lines folded, opens in place on a click and folds again on the next", async () => {
    const { card, user } = await proposedChordsAndBassline();
    const drums = summaryOn(card, KEYS_SAID);
    expect(drums.getAttribute("aria-expanded")).toBe("false");
    expect(drums.classList.contains("is-opened")).toBe(false);

    await user.click(drums);
    expect(drums.getAttribute("aria-expanded")).toBe("true");
    expect(drums.classList.contains("is-opened")).toBe(true);
    expect(summaryOn(card, BASS_SAID).getAttribute("aria-expanded")).toBe("false");

    await user.click(drums);
    expect(drums.getAttribute("aria-expanded")).toBe("false");
  });

  it("does nothing to the proposal when clicked: it is still open, unanswered", async () => {
    const { bridge, card, user } = await proposedChordsAndBassline();

    await user.click(summaryOn(card, BASS_SAID));

    expect(bridge.acceptCalls).toEqual([]);
    expect(bridge.rejectCalls).toBe(0);
    expect(within(proposalBar()).getByRole("button", { name: "Accept" })).toBeTruthy();
  });

  it("stays on the card once the proposal is accepted, and is saved with the chat", async () => {
    const { bridge, card, user } = await proposedChordsAndBassline((fake) => (fake.savedAs = SONG));

    await user.click(within(proposalBar()).getByRole("button", { name: "Accept" }));

    await within(card).findByText(/^Accepted: /);
    expect(summariesOn(unfold(card))).toEqual([KEYS_SAID, BASS_SAID]);
    await waitFor(() => {
      const saved = bridge.chats[SONG]?.find((entry) => entry.proposal?.outcome === "accepted")?.proposal;
      expect(saved?.outcome === "accepted" && saved.tracks?.map((row) => row.summary)).toEqual([KEYS_SAID, BASS_SAID]);
    });
  });

  it("stays on a set-aside proposal's card", async () => {
    const { card, user } = await proposedChordsAndBassline();

    await user.click(within(proposalBar()).getByRole("button", { name: "Reject" }));

    expect(await within(card).findByRole("button", { name: "Bring back" })).toBeTruthy();
    expect(summariesOn(unfold(card))).toEqual([KEYS_SAID, BASS_SAID]);
  });
});

describe("a saved chat's accepted card", () => {
  const accepted = (summary?: string): SavedChatEntry[] => [
    {
      from: "claude",
      text: "Here it is.",
      proposal: {
        outcome: "accepted",
        variation: null,
        added: 4,
        undone: false,
        tracks: [{ name: "Keys", notes: 4, kinds: [{ kind: "new", notes: 4 }], ...(summary === undefined ? {} : { summary }) }],
      },
    },
  ];
  const reopened = async (entries: SavedChatEntry[]) => {
    await renderApp([], (bridge) => {
      bridge.savedAs = SONG;
      bridge.chats[SONG] = entries;
    });
    return unfold(await screen.findByRole("group", { name: "Proposed change" }));
  };

  it("shows each track's summary when the project is opened again", async () => {
    expect(summariesOn(await reopened(accepted(KEYS_SAID)))).toEqual([KEYS_SAID]);
  });

  it("shows none for a chat saved before summaries, and its rows as before", async () => {
    const card = await reopened(accepted());

    expect(summariesOn(card)).toEqual([null]);
    expect(within(card).getByRole("listitem").textContent).toBe("Keys: 4 notes · 4 new");
  });
});

describe("a track with no summary", () => {
  it("shows no summary line on its row", () => {
    const rows = [
      { trackId: 1, picked: 0, leftOut: false, name: "Keys", notes: 2, kinds: [{ kind: "new", notes: 2 }], summary: "" },
      { trackId: 2, picked: 0, leftOut: false, name: "Bass", notes: 1, kinds: [{ kind: "new", notes: 1 }], summary: BASS_SAID },
    ];
    const open = { id: 1, variations: [{ label: "" }], pickedForAll: 0, tracks: rows, parts: [], hearing: "proposal" as const, notApplied: null };

    render(<ProposalCard kinds={KINDS_OF_CHANGE} open={open} accepted={undefined} {...NO_ANSWERS} />);

    expect(summariesOn(screen.getByRole("group", { name: "Proposed change" }))).toEqual([null, BASS_SAID]);
  });
});
