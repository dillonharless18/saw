import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { chatMenuItem, chatMoreButton, chooseFromChatMenu } from "../testing/chatMenu";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ProjectView, SavedChatEntry } from "../bridge";
import { ModelError, type ModelMessage, type ToolCall } from "../model/provider";
import { NOTHING_SPENT, spentAfter } from "../model/usage";
import { askClaude } from "../testing/askClaude";
import { BRAIN_UNCACHED, CHAT_AS_BUILT, HAIKU_AT_LOW_UNCACHED, providingWithProfilesNoted } from "../testing/profilesNoted";
import { createFakeBridge } from "../testing/fakeBridge";
import { shownAsEdited, shownName, untilShownAsEdited } from "../testing/projectTitle";
import { comesBefore } from "../testing/comesBefore";
import { countingReads } from "../testing/countingReads";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, callOn, createScriptedProvider, says, spends, stalls, type Script } from "../testing/scriptedProvider";
import { RESTORED_LABEL } from "./SpentSummary";
import { spentSummary } from "./spentWords";
import { RESTORED_TOKEN_LIMIT, SUMMARY_SYSTEM, tokensAbout, TOO_LONG_TO_READ_WHOLE, WHOLE_TOKEN_LIMIT } from "./restoredHistory";
import { answerUnsavedPrompt } from "../testing/unsavedPrompt";
import { discardPrompt } from "../testing/discardPrompt";
import { filledButtonsIn } from "../testing/filledButtons";
import { proposalBar } from "../testing/proposalBar";

beforeEach(useFixedRollSize);
afterEach(cleanup);

type Fake = ReturnType<typeof createFakeBridge>;

const SONG = "Song";
const inSong = (bridge: Fake) => (bridge.savedAs = SONG);

async function renderApp(scripts: Script[] = [], setUp: (bridge: Fake) => void = () => {}, open: ProjectView = project) {
  const bridge = createFakeBridge(open);
  setUp(bridge);
  const provider = createScriptedProvider(...scripts);
  const { createProvider, profiles } = providingWithProfilesNoted(provider, bridge);
  await renderLoaded(<App bridge={bridge} createProvider={createProvider} />);
  return { bridge, provider, profiles, user: userEvent.setup() };
}

const writeCall: ToolCall = {
  id: "w1",
  name: "write_notes",
  input: { track: "Synth", start_bar: 1, end_bar: 1, notes: "1.1.000 D3 1/8 v100", summary: "A test change." },
};
const settingsCall: ToolCall = {
  id: "s1",
  name: "set_project",
  input: { length_bars: 8, cycle_start_bar: null, cycle_end_bar: null, tempo_bpm: null },
};

const earlier: SavedChatEntry[] = [
  { from: "user", text: "make it busier" },
  {
    from: "claude",
    text: "Two takes for you.",
    proposal: {
      outcome: "accepted",
      variation: "Busy",
      added: 12,
      undone: false,
      tracks: [{ name: "Bass", notes: 12, kinds: [{ kind: "new", notes: 12 }] }],
    },
  },
  { from: "claude", text: "Another go.", proposal: { outcome: "discarded" } },
  {
    from: "claude",
    text: "Longer now.",
    settings: [
      { changes: ["Length 4 → 8 bars"], undone: false },
      { changes: ["Tempo 120 → 126 bpm"], undone: true },
    ],
  },
  { from: "notice", text: "The reply was cut off before it finished." },
];
const withEarlier = (bridge: Fake) => {
  inSong(bridge);
  bridge.chats[SONG] = earlier;
};

const sentText = (message: ModelMessage) => (message.role === "user" ? message.text : "");

const divider = () => screen.queryByRole("separator", { name: "Earlier session" });
const clearButton = (user: UserEvent) => chatMenuItem(user, "Clear chat");
const confirmation = () => screen.queryByRole("alertdialog", { name: "Clear chat" });
const SAVE = "{Meta>}s{/Meta}";

describe("saving the conversation", () => {
  it("writes it into the project's folder as it grows", async () => {
    const { bridge, user } = await renderApp([says("Two notes, a D and an A."), says("Yes.")], inSong);
    await askClaude(user, "what is here?", "Two notes, a D and an A.");
    await waitFor(() =>
      expect(bridge.chats[SONG]).toEqual([
        { from: "user", text: "what is here?" },
        { from: "claude", text: "Two notes, a D and an A." },
      ]),
    );

    await askClaude(user, "sure?", "Yes.");
    await waitFor(() => expect(bridge.chats[SONG]).toHaveLength(4));
  });

  it("keeps it in memory until the project has a folder, then saves it with the project", async () => {
    const { bridge, user } = await renderApp([says("Two notes.")]);
    await askClaude(user, "what is here?", "Two notes.");
    expect(bridge.chats).toEqual({});

    await user.keyboard(SAVE);
    await waitFor(() =>
      expect(bridge.chats["My Song"]).toEqual([
        { from: "user", text: "what is here?" },
        { from: "claude", text: "Two notes." },
      ]),
    );
  });

  it("does not make the project unsaved", async () => {
    const { user } = await renderApp([says("Two notes.")], inSong);
    await askClaude(user, "what is here?", "Two notes.");
    expect(shownAsEdited()).toBe(false);
  });

  it("saves a proposal as set aside while it is open, keeping it open, and as accepted once it is", async () => {
    const { bridge, user } = await renderApp([asks(writeCall), says("I rewrote bar 1.")], inSong);
    await askClaude(user, "rewrite bar 1", "I rewrote bar 1.");
    await waitFor(() => expect(bridge.chats[SONG]?.[1]).toEqual({
      from: "claude",
      text: "I rewrote bar 1.",
      proposal: { outcome: "setaside", id: 1 },
      steps: ["Wrote Synth, bar 1"],
    }));
    expect(bridge.keptIn[SONG].setAside.map(({ id, why }) => ({ id, why }))).toEqual([{ id: 1, why: "saved" }]);
    expect(screen.getByRole("button", { name: "Accept" })).toBeTruthy();

    await user.click(screen.getByRole("button", { name: "Accept" }));
    await waitFor(() =>
      expect(bridge.chats[SONG][1].proposal).toEqual({ outcome: "accepted", variation: null, added: 0, undone: false, tracks: [] }),
    );
  });

  it("saves a settings change with whether it has been undone", async () => {
    const { bridge, user } = await renderApp([asks(settingsCall), says("It's 8 bars now.")], inSong);
    await askClaude(user, "make it 8 bars", "It's 8 bars now.");
    await waitFor(() =>
      expect(bridge.chats[SONG]?.[1].settings).toEqual([{ changes: ["Length 2 → 8 bars"], undone: false }]),
    );

    await user.click(screen.getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(bridge.chats[SONG][1].settings?.[0].undone).toBe(true));
  });

  it("is written before the app quits from the prompt's Save", async () => {
    const edited = { ...project, unsaved: true };
    const { bridge, user } = await renderApp([says("Two notes.")], () => {}, edited);
    await askClaude(user, "what is here?", "Two notes.");
    let chatWhenQuitting: SavedChatEntry[] | undefined;
    const quitIfSaved = bridge.quitIfSaved;
    bridge.quitIfSaved = async () => {
      chatWhenQuitting = bridge.chats["My Song"];
      return quitIfSaved();
    };

    await act(async () => bridge.requestQuit());
    const prompt = screen.getByRole("alertdialog", { name: "Unsaved changes" });
    await user.click(within(prompt).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(bridge.quitCalls).toBe(1));
    expect(chatWhenQuitting).toHaveLength(2);
  });

  it("replaces the conversation of a project it is saved over", async () => {
    const { bridge, user } = await renderApp([], (b) => (b.chats["Other"] = earlier));
    bridge.nameInSavePanel = "Other";
    await user.keyboard(SAVE);
    await waitFor(() => expect(bridge.chats["Other"]).toEqual([]));
  });

  it("says so, once, if it cannot be written", async () => {
    const { bridge, user } = await renderApp([says("Two notes.")], inSong);
    bridge.saveChat = async () => {
      throw "The conversation could not be saved: it could not be written: the disk is full";
    };
    await askClaude(user, "what is here?", "Two notes.");
    const alerts = await screen.findAllByText(/The conversation could not be saved/);
    expect(alerts).toHaveLength(1);
  });
});

describe("reopening a project with a saved conversation", () => {
  it("shows the earlier conversation, then a divider", async () => {
    await renderApp([], withEarlier);
    for (const { text } of earlier) expect(await screen.findByText(text)).toBeTruthy();
    const mark = divider()!;
    const lastEarlier = screen.getByText("The reply was cut off before it finished.");
    expect(comesBefore(lastEarlier, mark)).toBe(true);
  });

  it("shows earlier cards as past: accepted or discarded, a turn's settings changes in one card, with nothing to press", async () => {
    await renderApp([], withEarlier);
    const [accepted, discarded] = await screen.findAllByRole("group", { name: "Proposed change" });
    expect(accepted.textContent).toContain("Accepted: Busy · Bass, 12 new");
    expect(accepted.textContent).not.toContain("⌘Z");
    expect(discarded.textContent).toContain("Discarded");

    const [settings, ...more] = screen.getAllByRole("group", { name: "Project changed" });
    expect(more).toEqual([]);
    const [kept, undone] = within(settings).getAllByRole("list");
    expect(kept.textContent).toBe("Length 4 → 8 bars");
    expect(kept.classList.contains("is-undone")).toBe(false);
    expect(undone.textContent).toBe("Tempo 120 → 126 bpm");
    expect(undone.classList.contains("is-undone")).toBe(true);
    expect(within(settings).getAllByText("Undone")).toHaveLength(1);
    for (const name of ["Accept", "Reject", "Undo"]) expect(screen.queryByRole("button", { name })).toBeNull();
  });

  it("offers Bring back on an earlier card whose proposal was saved set aside, and brings it back below", async () => {
    const { bridge, user } = await renderApp([asks(writeCall), says("I rewrote bar 1.")], inSong);
    await askClaude(user, "rewrite bar 1", "I rewrote bar 1.");
    await user.click(screen.getByRole("button", { name: "Reject" }));
    await waitFor(() => expect(bridge.keptIn[SONG]?.setAside.map(({ id, why }) => ({ id, why }))).toEqual([{ id: 1, why: "rejected" }]));
    bridge.pickedInOpenPanel = { name: "Waltz", project };
    await user.keyboard("{Meta>}o{/Meta}");
    await waitFor(() => expect(shownName()).toBe("Waltz"));
    bridge.pickedInOpenPanel = { name: SONG, project };
    await user.keyboard("{Meta>}o{/Meta}");
    await waitFor(() => expect(shownName()).toBe(SONG));

    const [card] = await screen.findAllByRole("group", { name: "Proposed change" });
    expect(card.closest(".is-earlier")).not.toBeNull();
    expect(card.textContent).toContain("Rejected");
    await user.click(within(card).getByRole("button", { name: "Bring back" }));

    await screen.findByText("Brought back a proposal from earlier.");
    expect(bridge.bringBackCalls).toEqual([1]);
    expect(card.textContent).toContain("Brought back below");
    screen.getAllByRole("group", { name: "Proposed change" }).at(-1)!;
    expect(within(proposalBar()).getByRole("button", { name: "Accept" })).toBeTruthy();
  });

  it("gives Claude the earlier conversation with the first question, once, and saves it after it", async () => {
    const { bridge, provider, user } = await renderApp([says("One note now."), says("Still one.")], withEarlier);
    await screen.findByText("Two takes for you.");
    expect(divider()!.textContent).toBe("Earlier session · Claude has this conversation");
    await askClaude(user, "and now?", "One note now.");

    const [restored, asked] = provider.requests[0].messages;
    const said = sentText(restored);
    for (const before of ["User: make it busier", "You: Two takes for you.", "accepted", "discarded", "Length 4 → 8 bars", "SAW: The reply was cut off"]) {
      expect(said).toContain(before);
    }
    expect(sentText(asked)).toContain("and now?");
    expect(JSON.stringify(provider.requests[0])).not.toContain("You were not given it");
    const reply = screen.getByText("One note now.");
    expect(comesBefore(divider()!, reply)).toBe(true);
    await waitFor(() =>
      expect(bridge.chats[SONG]).toEqual([
        ...earlier,
        { from: "user", text: "and now?" },
        { from: "claude", text: "One note now." },
      ]),
    );

    await askClaude(user, "sure?", "Still one.");
    const again = JSON.stringify(provider.requests[1].messages);
    expect(again.split("make it busier")).toHaveLength(2);
    expect(provider.requests[1].messages).toHaveLength(4);
  });

  it("shows what the first ask, which brought the earlier conversation back, cost", async () => {
    const { user } = await renderApp([spends([callOn({ cacheWritten1h: 1_200, output: 30 })], "One note now.")], withEarlier);
    await screen.findByText("Two takes for you.");
    await askClaude(user, "and now?", "One note now.");

    const cost = screen.getByRole("group", { name: "What this chat cost" });
    expect(cost.textContent).toContain(`${RESTORED_LABEL}: 1,230 tokens`);
  });

  it("does not rewrite a conversation that has not changed", async () => {
    const { bridge } = await renderApp([], withEarlier);
    await screen.findByText("Two takes for you.");
    await act(async () => {});
    expect(bridge.chatSaves).toEqual([]);
  });

  it("has no divider, and tells Claude of no earlier conversation, when there was none", async () => {
    const { provider, user } = await renderApp([says("Two notes.")], inSong);
    await askClaude(user, "what is here?", "Two notes.");
    expect(divider()).toBeNull();
    expect(JSON.stringify(provider.requests[0].messages)).not.toContain("earlier conversation");
  });

  it("starts a new project with an empty conversation", async () => {
    const { bridge, user } = await renderApp([], withEarlier);
    await screen.findByText("Two takes for you.");
    await user.keyboard("{Meta>}n{/Meta}");
    await user.click(screen.getByRole("button", { name: "Create" }));

    await waitFor(() => expect(screen.queryByText("Two takes for you.")).toBeNull());
    expect(divider()).toBeNull();
    expect(bridge.chats[SONG]).toEqual(earlier);
  });

  it("shows the conversation of a project opened with ⌘O, in place of this one", async () => {
    const { bridge, user } = await renderApp([says("Two notes.")], (b) => (b.chats["Waltz"] = earlier));
    await askClaude(user, "what is here?", "Two notes.");
    bridge.pickedInOpenPanel = { name: "Waltz", project };
    await untilShownAsEdited();
    await user.keyboard("{Meta>}o{/Meta}");
    await answerUnsavedPrompt(user, "Don't Save");

    await screen.findByText("Two takes for you.");
    expect(screen.queryByText("Two notes.")).toBeNull();
    expect(divider()).not.toBeNull();
    expect(bridge.chats["Waltz"]).toEqual(earlier);
  });

  it("opens the project anyway if its conversation cannot be read, and says so", async () => {
    await renderApp([], (b) => {
      inSong(b);
      b.refuseChat = "The saved conversation could not be shown: it is damaged: the chat file is empty";
    });
    expect(await screen.findByText(/The saved conversation could not be shown: it is damaged/)).toBeTruthy();
    expect(shownName()).toBe(SONG);
    expect(screen.getByLabelText("Ask Claude")).toBeTruthy();
  });

  it("leaves an unreadable conversation on disk until there is something new to save", async () => {
    const { bridge, user } = await renderApp([says("Two notes.")], (b) => {
      inSong(b);
      b.refuseChat = "The saved conversation could not be shown: it is damaged: the chat file is empty";
    });
    await screen.findByText(/could not be shown/);
    await act(async () => {});
    expect(bridge.chatSaves).toEqual([]);

    await user.keyboard(SAVE);
    await waitFor(() => expect(bridge.saveCalls).toEqual([false]));
    await act(async () => {});
    expect(bridge.chatSaves).toEqual([]);

    await askClaude(user, "what is here?", "Two notes.");
    await waitFor(() => expect(bridge.chats[SONG]).toHaveLength(2));
    await waitFor(() => expect(screen.queryByText(/could not be shown/)).toBeNull());
  });
});

describe("a saved conversation too long for Claude to get back whole", () => {
  const turns = 40;
  const longEarlier: SavedChatEntry[] = Array.from({ length: turns }, (_, turn) => ({
    from: turn % 2 === 0 ? "user" : "claude",
    text: `Turn ${turn}. ${"la ".repeat(1_000)}`,
  }));
  const withLongEarlier = (bridge: Fake) => {
    inSong(bridge);
    bridge.chats[SONG] = longEarlier;
  };
  const SUMMARY = "You and the user built a 40-turn song.";
  const reopen = async (bridge: Fake, user: ReturnType<typeof userEvent.setup>) => {
    bridge.pickedInOpenPanel = { name: "Waltz", project };
    await user.keyboard("{Meta>}o{/Meta}");
    await waitFor(() => expect(shownName()).toBe("Waltz"));
    bridge.pickedInOpenPanel = { name: SONG, project };
    await user.keyboard("{Meta>}o{/Meta}");
    await waitFor(() => expect(shownName()).toBe(SONG));
    await screen.findByText(/^Turn 0\./);
  };

  it("is sent as a summary of the older part, made once and saved, and the recent turns in full", async () => {
    const { bridge, provider, user } = await renderApp([says(SUMMARY), says("Carrying on."), says("Again.")], withLongEarlier);
    await screen.findByText(/^Turn 0\./);
    expect(divider()!.textContent).toBe("Earlier session · Claude has the recent part and a summary of the rest");
    await askClaude(user, "what next?", "Carrying on.");

    const [summarising, asked] = provider.requests;
    expect(summarising.system).toBe(SUMMARY_SYSTEM);
    expect(summarising.tools).toEqual([]);
    expect(JSON.stringify(summarising.messages)).toContain("Turn 0.");
    const restored = sentText(asked.messages[0]);
    expect(restored).toContain(SUMMARY);
    expect(restored).toContain(`Turn ${turns - 1}.`);
    expect(restored).not.toContain("Turn 0.");
    expect(tokensAbout(restored)).toBeLessThanOrEqual(RESTORED_TOKEN_LIMIT);
    await waitFor(() => expect(bridge.summariesIn[SONG]).toEqual({ text: SUMMARY, covers: expect.any(Number) }));
    const { covers } = bridge.summariesIn[SONG]!;
    expect(restored).toContain(`Turn ${covers}.`);
    expect(restored).not.toContain(`Turn ${covers - 1}.`);

    await reopen(bridge, user);
    await askClaude(user, "and now?", "Again.");
    expect(provider.requests).toHaveLength(3);
    expect(sentText(provider.requests[2].messages[0])).toContain(SUMMARY);
  });

  it.each([
    ["Haiku 5.5 at effort low", true, HAIKU_AT_LOW_UNCACHED],
    ["the brain's own model and effort", false, BRAIN_UNCACHED],
  ])("is made by %s with no prompt cache to write, while the chat keeps its own", async (_, smallJobsCheaper, summarising) => {
    const { provider, profiles, user } = await renderApp([says(SUMMARY), says("Carrying on.")], (bridge) => {
      withLongEarlier(bridge);
      bridge.keptSmallJobsCheaper = smallJobsCheaper;
    });
    await screen.findByText(/^Turn 0\./);
    await askClaude(user, "what next?", "Carrying on.");

    expect(provider.requests.map(({ system }) => system === SUMMARY_SYSTEM)).toEqual([true, false]);
    expect(profiles).toEqual([summarising, CHAT_AS_BUILT]);
  });

  it("is counted in what the chat cost", async () => {
    const summarising = callOn({ input: 12_000, output: 700 });
    const chat = callOn({ input: 40, output: 20 });
    const { user } = await renderApp([spends([summarising], SUMMARY), spends([chat], "Carrying on.")], withLongEarlier);
    await screen.findByText(/^Turn 0\./);
    await askClaude(user, "what next?", "Carrying on.");

    const chatCost = () => screen.queryByRole("group", { name: "What this chat cost" })?.querySelector("summary")?.textContent;
    await waitFor(() => expect(chatCost()).toBe(spentSummary("This chat", spentAfter(NOTHING_SPENT, [summarising, chat]))));
  });

  it("stops while the summary is being made without a failure, and makes it with the next question", async () => {
    const { bridge, provider, user } = await renderApp([stalls(), says(SUMMARY), says("Carrying on.")], withLongEarlier);
    await screen.findByText(/^Turn 0\./);
    await user.click(screen.getByLabelText("Ask Claude"));
    await user.keyboard("what next?{Enter}");
    await waitFor(() => expect(provider.requests).toHaveLength(1));
    await user.click(screen.getByRole("button", { name: "Stop" }));
    await waitFor(() => expect(screen.queryByRole("button", { name: "Stop" })).toBeNull());
    expect(screen.queryByText(/aborted/)).toBeNull();
    expect(bridge.summariesIn[SONG] ?? null).toBeNull();

    await askClaude(user, "go on", "Carrying on.");
    expect(provider.requests[1].system).toBe(SUMMARY_SYSTEM);
    const [restored, ...after] = provider.requests[2].messages;
    expect(sentText(restored)).toContain(SUMMARY);
    expect(JSON.stringify(after)).toContain("what next?");
  });

  it("says so when the summary cannot be made, and tries again with the next question", async () => {
    const { bridge, provider, user } = await renderApp([new ModelError("network", "SAW could not reach Claude."), says(SUMMARY), says("Carrying on.")], withLongEarlier);
    await screen.findByText(/^Turn 0\./);
    await askClaude(user, "what next?", "SAW could not reach Claude.");
    expect(bridge.summariesIn[SONG] ?? null).toBeNull();

    await askClaude(user, "what next?", "Carrying on.");
    expect(provider.requests[1].system).toBe(SUMMARY_SYSTEM);
    expect(sentText(provider.requests[2].messages[0])).toContain(SUMMARY);
  });
});

describe("what Claude remembers when a project reopens, as chosen in Settings", () => {
  it("whole conversation: gives Claude every saved message, none summarised, past the summary's limit and with a summary saved", async () => {
    const long: SavedChatEntry[] = [
      { from: "user", text: `Oldest. ${"la ".repeat(RESTORED_TOKEN_LIMIT * 3)}` },
      { from: "claude", text: "Older." },
      { from: "user", text: "Recent." },
    ];
    const { provider, user } = await renderApp([says("Carrying on.")], (bridge) => {
      inSong(bridge);
      bridge.chats[SONG] = long;
      bridge.summariesIn[SONG] = { text: "A summary saved before.", covers: 2 };
      bridge.keptChatOnReopen = "whole";
    });
    await screen.findByText("Recent.");
    expect(divider()!.textContent).toBe("Earlier session · Claude has this conversation");
    await askClaude(user, "what next?", "Carrying on.");

    expect(provider.requests).toHaveLength(1);
    const restored = sentText(provider.requests[0].messages[0]);
    for (const said of ["User: Oldest.", "You: Older.", "User: Recent."]) expect(restored).toContain(said);
    expect(restored).not.toContain("A summary saved before.");
  });

  it("nothing: gives Claude none of the earlier messages, and the divider says Claude starts fresh", async () => {
    const { provider, user } = await renderApp([says("Fresh.")], (bridge) => {
      withEarlier(bridge);
      bridge.keptChatOnReopen = "nothing";
    });
    await screen.findByText("Two takes for you.");
    expect(divider()!.textContent).toBe("Earlier session · Claude starts fresh from here");
    await askClaude(user, "and now?", "Fresh.");

    const sent = JSON.stringify(provider.requests[0].messages);
    expect(sent).not.toContain("make it busier");
    expect(sent).not.toContain("earlier_conversation");
    expect(provider.requests[0].messages).toHaveLength(1);
  });

  it("whole conversation, on a chat too long for Claude to read at once: falls back to a summary and says so once", async () => {
    const tooLong: SavedChatEntry[] = Array.from({ length: 6 }, (_, turn) => ({
      from: turn % 2 === 0 ? "user" : "claude",
      text: `Turn ${turn}. ${"la ".repeat(WHOLE_TOKEN_LIMIT / 3)}`,
    }));
    const { provider, user } = await renderApp([says("A summary."), says("Carrying on."), says("Still.")], (bridge) => {
      inSong(bridge);
      bridge.chats[SONG] = tooLong;
      bridge.keptChatOnReopen = "whole";
    });
    await screen.findByText(/^Turn 0\./);
    expect(divider()!.textContent).toBe("Earlier session · Claude has the recent part and a summary of the rest");
    await askClaude(user, "what next?", "Carrying on.");

    expect(provider.requests[0].system).toBe(SUMMARY_SYSTEM);
    expect(sentText(provider.requests[1].messages[0])).toContain("A summary.");
    expect(screen.getAllByText(TOO_LONG_TO_READ_WHOLE)).toHaveLength(1);
    await askClaude(user, "and then?", "Still.");
    expect(screen.getAllByText(TOO_LONG_TO_READ_WHOLE)).toHaveLength(1);
  });

  it("is read when the project opens, so a change applies the next time a project opens", async () => {
    const { bridge, provider, user } = await renderApp([says("Remembered."), says("Fresh.")], withEarlier);
    await screen.findByText("Two takes for you.");
    bridge.keptChatOnReopen = "nothing";
    await askClaude(user, "and now?", "Remembered.");
    expect(sentText(provider.requests[0].messages[0])).toContain("make it busier");

    bridge.pickedInOpenPanel = { name: "Waltz", project };
    await user.keyboard("{Meta>}o{/Meta}");
    await waitFor(() => expect(shownName()).toBe("Waltz"));
    bridge.pickedInOpenPanel = { name: SONG, project };
    await user.keyboard("{Meta>}o{/Meta}");
    await waitFor(() => expect(shownName()).toBe(SONG));
    await waitFor(() => expect(divider()!.textContent).toBe("Earlier session · Claude starts fresh from here"));
    await askClaude(user, "and after?", "Fresh.");
    expect(JSON.stringify(provider.requests[1].messages)).not.toContain("make it busier");
  });
});

describe("clearing the chat", () => {
  it("asks first, and Cancel keeps everything", async () => {
    const { bridge, user } = await renderApp([], withEarlier);
    await screen.findByText("Two takes for you.");
    await chooseFromChatMenu(user, "Clear chat");

    expect(confirmation()!.textContent).toMatch(/music, the undo history and the Lyrics list are not touched/);
    await user.click(within(confirmation()!).getByRole("button", { name: "Cancel" }));
    expect(confirmation()).toBeNull();
    expect(screen.getByText("Two takes for you.")).toBeTruthy();
    expect(bridge.chatSaves).toEqual([]);
  });

  it("dismissed by a click on Cancel, leaves the keyboard with no control", async () => {
    const { user } = await renderApp([], withEarlier);
    await screen.findByText("Two takes for you.");
    await chooseFromChatMenu(user, "Clear chat");
    await user.click(within(confirmation()!).getByRole("button", { name: "Cancel" }));

    expect(document.activeElement).toBe(document.body);
  });

  it("says its warning to a screen reader as the question's description", async () => {
    const { user } = await renderApp([], withEarlier);
    await screen.findByText("Two takes for you.");
    await chooseFromChatMenu(user, "Clear chat");

    expect(screen.getByRole("alertdialog", { name: "Clear chat", description: /^Clear the whole conversation\? .* cannot be brought back\./ })).toBe(confirmation());
  });

  it("opens with the keyboard on Cancel, so Return dismisses it and keeps the conversation", async () => {
    const { bridge, user } = await renderApp([], withEarlier);
    await screen.findByText("Two takes for you.");
    await chooseFromChatMenu(user, "Clear chat");

    expect(document.activeElement).toBe(within(confirmation()!).getByRole("button", { name: "Cancel" }));
    await user.keyboard("{Enter}");

    expect(confirmation()).toBeNull();
    expect(screen.getByText("Two takes for you.")).toBeTruthy();
    expect(bridge.chatSaves).toEqual([]);
  });

  it("dismissed by Return on Cancel, puts the keyboard back on the chat's More button, where Clear chat is", async () => {
    const { user } = await renderApp([], withEarlier);
    await screen.findByText("Two takes for you.");
    await chooseFromChatMenu(user, "Clear chat");
    await user.keyboard("{Enter}");

    expect(confirmation()).toBeNull();
    expect(document.activeElement).toBe(chatMoreButton());
  });

  it("dismissed by Escape, puts the keyboard back on the chat's More button, where Clear chat is", async () => {
    const { user } = await renderApp([], withEarlier);
    await screen.findByText("Two takes for you.");
    await chooseFromChatMenu(user, "Clear chat");
    await user.keyboard("{Escape}");

    expect(confirmation()).toBeNull();
    expect(document.activeElement).toBe(chatMoreButton());
  });

  it("with a proposal open, Return pressed twice opens the chat's menu again and accepts nothing", async () => {
    const { bridge, user } = await renderApp([asks(writeCall), says("I rewrote bar 1.")], inSong);
    await askClaude(user, "rewrite bar 1", "I rewrote bar 1.");
    await chooseFromChatMenu(user, "Clear chat");
    await user.keyboard("{Enter}");
    await user.keyboard("{Enter}");

    expect(confirmation()).toBeNull();
    expect(screen.getByRole("menu", { name: "Claude" })).toBeTruthy();
    expect(bridge.acceptCalls).toEqual([]);
    expect(bridge.openProposal).not.toBeNull();
  });

  it("is dismissed by Escape, which goes no further: an open proposal stays open", async () => {
    const { bridge, user } = await renderApp([asks(writeCall), says("I rewrote bar 1.")], inSong);
    await askClaude(user, "rewrite bar 1", "I rewrote bar 1.");
    await chooseFromChatMenu(user, "Clear chat");
    await user.keyboard("{Escape}");

    expect(confirmation()).toBeNull();
    expect(screen.getByText("I rewrote bar 1.")).toBeTruthy();
    expect(bridge.rejectCalls).toBe(0);
    expect(discardPrompt()).toBeNull();
    expect(bridge.openProposal).not.toBeNull();
  });

  it("clears when the keyboard is moved to Clear and Return is pressed", async () => {
    const { bridge, user } = await renderApp([], withEarlier);
    await screen.findByText("Two takes for you.");
    await chooseFromChatMenu(user, "Clear chat");
    within(confirmation()!).getByRole("button", { name: "Clear" }).focus();
    await user.keyboard("{Enter}");

    expect(screen.queryByText("Two takes for you.")).toBeNull();
    await waitFor(() => expect(bridge.chats[SONG]).toEqual([]));
  });

  it("has no filled button, so nothing invites the eye to Clear", async () => {
    const { user } = await renderApp([], withEarlier);
    await screen.findByText("Two takes for you.");
    await chooseFromChatMenu(user, "Clear chat");

    expect(filledButtonsIn(confirmation()!)).toEqual([]);
  });

  it("wipes the conversation on screen, in the saved project and in Claude's memory", async () => {
    const { bridge, provider, user } = await renderApp([says("Two notes."), says("Still two.")], withEarlier);
    await screen.findByText("Two takes for you.");
    await askClaude(user, "what is here?", "Two notes.");

    await chooseFromChatMenu(user, "Clear chat");
    await user.click(within(confirmation()!).getByRole("button", { name: "Clear" }));

    expect(screen.queryByText("Two takes for you.")).toBeNull();
    expect(screen.queryByText("Two notes.")).toBeNull();
    expect(divider()).toBeNull();
    await waitFor(() => expect(bridge.chats[SONG]).toEqual([]));

    await askClaude(user, "and now?", "Still two.");
    expect(provider.requests[1].messages).toHaveLength(1);
    expect(JSON.stringify(provider.requests[1])).not.toContain("make it busier");
    expect(bridge.summariesIn[SONG] ?? null).toBeNull();
  });

  it("before the first question, leaves Claude nothing from the earlier conversation", async () => {
    const { provider, user } = await renderApp([says("Fresh.")], withEarlier);
    await screen.findByText("Two takes for you.");
    await chooseFromChatMenu(user, "Clear chat");
    await user.click(within(confirmation()!).getByRole("button", { name: "Clear" }));

    await askClaude(user, "hello", "Fresh.");
    expect(provider.requests[0].messages).toHaveLength(1);
    expect(JSON.stringify(provider.requests[0])).not.toContain("make it busier");
  });

  it("never touches the music, the undo history or an open proposal", async () => {
    const { bridge, user } = await renderApp([asks(writeCall), says("I rewrote bar 1.")], inSong);
    await askClaude(user, "rewrite bar 1", "I rewrote bar 1.");
    await chooseFromChatMenu(user, "Clear chat");
    await user.click(within(confirmation()!).getByRole("button", { name: "Clear" }));

    expect(bridge.commands).toEqual([]);
    expect([bridge.undoCalls, bridge.redoCalls, bridge.stepUndoCalls.length]).toEqual([0, 0, 0]);
    expect([bridge.rejectCalls, bridge.acceptCalls.length]).toEqual([0, 0]);
    expect(bridge.openProposal).not.toBeNull();
    expect(shownAsEdited()).toBe(false);
  });

  it("leaves an open proposal somewhere to be answered, outside the saved conversation", async () => {
    const { bridge, user } = await renderApp([asks(writeCall), says("I rewrote bar 1.")], inSong);
    await askClaude(user, "rewrite bar 1", "I rewrote bar 1.");
    await chooseFromChatMenu(user, "Clear chat");
    await user.click(within(confirmation()!).getByRole("button", { name: "Clear" }));

    screen.getByRole("group", { name: "Proposed change" });
    await waitFor(() => expect(bridge.chats[SONG]).toEqual([]));
    await user.click(within(proposalBar()).getByRole("button", { name: "Accept" }));
    expect(bridge.acceptCalls).toEqual([1]);
  });

  it("is called off by asking a question, and cannot be confirmed while Claude is answering", async () => {
    const { provider, user } = await renderApp([says("One."), says("Two.")], inSong);
    await askClaude(user, "first", "One.");
    await chooseFromChatMenu(user, "Clear chat");
    let release = () => {};
    provider.gate = new Promise<void>((resolve) => (release = resolve));
    await user.type(screen.getByLabelText("Ask Claude"), "second{Enter}");

    expect(confirmation()).toBeNull();
    await act(async () => release());
    await screen.findByText("Two.");
    const remembered = provider.requests[1].messages.slice(0, -1);
    expect(remembered.length).toBeGreaterThan(0);
    expect(screen.getByText("One.")).toBeTruthy();
  });

  it("is not offered when there is nothing to clear, or while Claude is answering", async () => {
    const { provider, user } = await renderApp([says("Done.")], inSong);
    expect((await clearButton(user)).disabled).toBe(true);

    let release = () => {};
    provider.gate = new Promise<void>((resolve) => (release = resolve));
    await user.type(screen.getByLabelText("Ask Claude"), "hello{Enter}");
    expect((await clearButton(user)).disabled).toBe(true);
    await act(async () => release());
    await screen.findByText("Done.");
    expect((await clearButton(user)).disabled).toBe(false);
  });
});

describe("a long saved conversation", () => {
  const lines = 40_000;

  it("is not drawn again for each key typed or tick played", async () => {
    const counter = countingReads();
    const changes = counter.watch(Array.from({ length: lines }, (_, i) => `Change ${i}`));
    const long: SavedChatEntry[] = [{ from: "claude", text: "Many changes.", settings: [{ changes, undone: false }] }];
    const { bridge, user } = await renderApp([], (b) => {
      inSong(b);
      b.chats[SONG] = long;
    });
    await waitFor(() => expect(screen.getByText(`Change ${lines - 1}`)).toBeTruthy());
    expect(counter.reads()).toBeGreaterThanOrEqual(lines);

    const drawn = counter.reads();
    await user.type(screen.getByLabelText("Ask Claude"), "can it be a bit slower");
    for (let tick = 0; tick < 30; tick++) act(() => bridge.emitPlayhead(tick * 96));

    expect(counter.reads() - drawn).toBeLessThan(lines);
  }, 60_000);
});
