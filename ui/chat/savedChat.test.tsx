import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ProjectView, SavedChatEntry } from "../bridge";
import type { ToolCall } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge } from "../testing/fakeBridge";
import { shownAsEdited, shownName, untilShownAsEdited } from "../testing/projectTitle";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";
import { answerUnsavedPrompt } from "../testing/unsavedPrompt";

beforeEach(useFixedRollSize);
afterEach(cleanup);

type Fake = ReturnType<typeof createFakeBridge>;

const SONG = "Song";
const inSong = (bridge: Fake) => (bridge.savedAs = SONG);

async function renderApp(scripts: Script[] = [], setUp: (bridge: Fake) => void = () => {}, open: ProjectView = project) {
  const bridge = createFakeBridge(open);
  setUp(bridge);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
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

const comesBefore = (first: Node, then: Node) => (first.compareDocumentPosition(then) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;
const divider = () => screen.queryByRole("separator", { name: "Earlier session" });
const clearButton = () => screen.getByRole("button", { name: "Clear chat" }) as HTMLButtonElement;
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
    const quit = bridge.quit;
    bridge.quit = async () => {
      chatWhenQuitting = bridge.chats["My Song"];
      return quit();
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
    expect(accepted.textContent).toContain("Accepted variation “Busy”: 12 notes written");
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
    const live = screen.getAllByRole("group", { name: "Proposed change" }).at(-1)!;
    expect(within(live).getByRole("button", { name: "Accept" })).toBeTruthy();
  });

  it("sends the first question to Claude without the earlier conversation, and saves it after it", async () => {
    const { bridge, provider, user } = await renderApp([says("One note now.")], withEarlier);
    await screen.findByText("Two takes for you.");
    await askClaude(user, "and now?", "One note now.");

    expect(provider.requests[0].messages).toHaveLength(1);
    expect(JSON.stringify(provider.requests[0])).not.toContain("make it busier");
    expect(JSON.stringify(provider.requests[0].messages)).toContain("earlier conversation with you");
    const reply = screen.getByText("One note now.");
    expect(comesBefore(divider()!, reply)).toBe(true);
    await waitFor(() =>
      expect(bridge.chats[SONG]).toEqual([
        ...earlier,
        { from: "user", text: "and now?" },
        { from: "claude", text: "One note now." },
      ]),
    );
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

describe("clearing the chat", () => {
  it("asks first, and Cancel keeps everything", async () => {
    const { bridge, user } = await renderApp([], withEarlier);
    await screen.findByText("Two takes for you.");
    await user.click(clearButton());

    expect(confirmation()!.textContent).toMatch(/music, the undo history and the Lyrics list are not touched/);
    await user.click(within(confirmation()!).getByRole("button", { name: "Cancel" }));
    expect(confirmation()).toBeNull();
    expect(screen.getByText("Two takes for you.")).toBeTruthy();
    expect(bridge.chatSaves).toEqual([]);
  });

  it("wipes the conversation on screen, in the saved project and in Claude's memory", async () => {
    const { bridge, provider, user } = await renderApp([says("Two notes."), says("Still two.")], withEarlier);
    await screen.findByText("Two takes for you.");
    await askClaude(user, "what is here?", "Two notes.");

    await user.click(clearButton());
    await user.click(within(confirmation()!).getByRole("button", { name: "Clear" }));

    expect(screen.queryByText("Two takes for you.")).toBeNull();
    expect(screen.queryByText("Two notes.")).toBeNull();
    expect(divider()).toBeNull();
    await waitFor(() => expect(bridge.chats[SONG]).toEqual([]));

    await askClaude(user, "and now?", "Still two.");
    expect(provider.requests[1].messages).toHaveLength(1);
  });

  it("never touches the music, the undo history or an open proposal", async () => {
    const { bridge, user } = await renderApp([asks(writeCall), says("I rewrote bar 1.")], inSong);
    await askClaude(user, "rewrite bar 1", "I rewrote bar 1.");
    await user.click(clearButton());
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
    await user.click(clearButton());
    await user.click(within(confirmation()!).getByRole("button", { name: "Clear" }));

    const card = screen.getByRole("group", { name: "Proposed change" });
    await waitFor(() => expect(bridge.chats[SONG]).toEqual([]));
    await user.click(within(card).getByRole("button", { name: "Accept" }));
    expect(bridge.acceptCalls).toEqual([1]);
  });

  it("is called off by asking a question, and cannot be confirmed while Claude is answering", async () => {
    const { provider, user } = await renderApp([says("One."), says("Two.")], inSong);
    await askClaude(user, "first", "One.");
    await user.click(clearButton());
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
    expect(clearButton().disabled).toBe(true);

    let release = () => {};
    provider.gate = new Promise<void>((resolve) => (release = resolve));
    await user.type(screen.getByLabelText("Ask Claude"), "hello{Enter}");
    expect(clearButton().disabled).toBe(true);
    await act(async () => release());
    await screen.findByText("Done.");
    expect(clearButton().disabled).toBe(false);
  });
});

describe("a long saved conversation", () => {
  const lines = 40_000;
  const long: SavedChatEntry[] = [{ from: "claude", text: "Many changes.", settings: [{ changes: Array.from({ length: lines }, (_, i) => `Change ${i}`), undone: false }] }];

  it("leaves typing and playing as quick as beside a short one", async () => {
    const { bridge, user } = await renderApp([], (b) => {
      inSong(b);
      b.chats[SONG] = long;
    });
    await waitFor(() => expect(screen.getByText(`Change ${lines - 1}`)).toBeTruthy());

    const started = performance.now();
    await user.type(screen.getByLabelText("Ask Claude"), "can it be a bit slower");
    for (let tick = 0; tick < 30; tick++) act(() => bridge.emitPlayhead(tick * 96));
    const took = performance.now() - started;

    expect(took).toBeLessThan(1_000);
  }, 60_000);
});
