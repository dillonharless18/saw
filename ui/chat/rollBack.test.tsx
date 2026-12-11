import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ChatSaved, NamedProject, ProjectView, SavedChatEntry, SetAsideView } from "../bridge";
import type { ToolCall } from "../model/provider";
import { letTheAppRunItsEffects } from "../testing/appEffects";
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
const song: NamedProject = { name: SONG, project };
const waltz: NamedProject = { name: "Waltz", project: { ...project, tempoBpm: 95 } };
const OPEN = "{Meta>}o{/Meta}";
const SAVE = "{Meta>}s{/Meta}";
const UNDO = "{Meta>}z{/Meta}";
const edited = { ...project, unsaved: true };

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

const ASKED = "rewrite bar 1";
const REWROTE = "I rewrote bar 1.";
const proposedAndSaved: SavedChatEntry[] = [
  { from: "user", text: ASKED },
  { from: "claude", text: REWROTE, proposal: { outcome: "setaside", id: 1 }, steps: ["Wrote Synth, bar 1"] },
];

function inSongWhereAcceptingEdits(bridge: Fake) {
  bridge.savedAs = SONG;
  const accept = bridge.respondAccept;
  bridge.respondAccept = () => ({ ...accept(), project: edited });
  bridge.respondHistory = () => ({ project, notes: [] });
}

function inSongWhereSettingsEdit(bridge: Fake) {
  bridge.savedAs = SONG;
  const respond = bridge.respondSettings;
  bridge.respondSettings = (settings) => {
    const result = respond(settings);
    return { ...result, project: { ...result.project, unsaved: true } };
  };
}

async function renderApp(scripts: Script[], setUp: (bridge: Fake) => void, open: ProjectView = project) {
  const bridge = createFakeBridge(open);
  setUp(bridge);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

async function acceptedAProposal() {
  const app = await renderApp([asks(writeCall), says(REWROTE)], inSongWhereAcceptingEdits);
  await askClaude(app.user, ASKED, REWROTE);
  await waitFor(() => expect(app.bridge.chats[SONG]).toEqual(proposedAndSaved));
  await app.user.click(screen.getByRole("button", { name: "Accept" }));
  await untilShownAsEdited();
  return app;
}

type Running = { bridge: Fake; user: ReturnType<typeof userEvent.setup> };

async function openedAnotherAndCameBack({ bridge, user }: Running, unsaved: "Don't Save" | "nothing to ask") {
  bridge.pickedInOpenPanel = waltz;
  await letTheAppRunItsEffects();
  await user.keyboard(OPEN);
  if (unsaved === "Don't Save") await answerUnsavedPrompt(user, unsaved);
  await waitFor(() => expect(shownName()).toBe("Waltz"));
  bridge.pickedInOpenPanel = song;
  await letTheAppRunItsEffects();
  await user.keyboard(OPEN);
  await waitFor(() => expect(shownName()).toBe(SONG));
}

const cards = (name: "Proposed change" | "Project changed") => screen.queryAllByRole("group", { name });

describe("after Don't Save, the chat rolls back to what was saved", () => {
  it("has no Accepted card for a proposal accepted after the save, but the card it was saved with, which brings it back", async () => {
    const app = await acceptedAProposal();
    await openedAnotherAndCameBack(app, "Don't Save");

    await screen.findByText(REWROTE);
    const [card] = cards("Proposed change");
    expect(card.textContent).toContain("Set aside when the project was closed");
    expect(app.bridge.chats[SONG]).toEqual(proposedAndSaved);
    await app.user.click(within(card).getByRole("button", { name: "Bring back" }));
    await screen.findByText("Brought back a proposal from earlier.");
    expect(app.bridge.bringBackCalls).toEqual([1]);
  });

  it("keeps the set-aside proposals last written, not those set aside since", async () => {
    const keptWhenSaved: SetAsideView = { id: 1, why: "saved", pickedForAll: 0, variations: [{ label: "" }], tracks: [], cantBringBack: null };
    const app = await renderApp([asks({ ...writeCall, id: "w2" }), says("Another go.")], (b) => {
      b.savedAs = SONG;
      b.chats[SONG] = proposedAndSaved;
      b.keptIn[SONG] = { setAside: [keptWhenSaved], closed: new Map() };
    }, { ...edited, setAside: [keptWhenSaved] });
    await askClaude(app.user, "try again", "Another go.");
    await app.user.click(screen.getByRole("button", { name: "Reject" }));
    await waitFor(() => expect(app.bridge.setAside.map((kept) => kept.id)).toEqual([2, 1]));

    await openedAnotherAndCameBack(app, "Don't Save");

    await screen.findByText(REWROTE);
    expect(screen.queryByText("Another go.")).toBeNull();
    expect(app.bridge.setAside).toEqual([keptWhenSaved]);
    expect(cards("Proposed change").map((card) => card.textContent)).toEqual([expect.stringContaining("Set aside when the project was closed")]);
  });

  it("has no card for a setting Claude changed after the save, but keeps the question asked before it", async () => {
    const app = await renderApp([asks(settingsCall), says("It's 8 bars now.")], inSongWhereSettingsEdit);
    let answer = () => {};
    app.provider.gate = new Promise<void>((resolve) => (answer = resolve));
    await app.user.click(screen.getByLabelText("Ask Claude"));
    await app.user.keyboard("make it 8 bars{Enter}");
    await waitFor(() => expect(app.bridge.chats[SONG]).toEqual([{ from: "user", text: "make it 8 bars" }]));
    answer();
    await screen.findByText("It's 8 bars now.");
    await untilShownAsEdited();
    await openedAnotherAndCameBack(app, "Don't Save");

    await screen.findByText("make it 8 bars");
    expect(screen.queryByText("It's 8 bars now.")).toBeNull();
    expect(cards("Project changed")).toEqual([]);
    expect(app.bridge.chats[SONG]).toEqual([{ from: "user", text: "make it 8 bars" }]);
  });

  it("brings back a conversation cleared while the music was unsaved", async () => {
    const app = await renderApp([], (b) => {
      b.savedAs = SONG;
      b.chats[SONG] = proposedAndSaved;
    }, edited);
    await screen.findByText(REWROTE);
    await app.user.click(screen.getByRole("button", { name: "Clear chat" }));
    await app.user.click(within(screen.getByRole("alertdialog", { name: "Clear chat" })).getByRole("button", { name: "Clear" }));
    await waitFor(() => expect(app.bridge.chatSaves.at(-1)).toEqual([]));
    await openedAnotherAndCameBack(app, "Don't Save");

    expect(await screen.findByText(REWROTE)).toBeTruthy();
    expect(app.bridge.chats[SONG]).toEqual(proposedAndSaved);
  });
});

describe("the conversation waiting for the music to be saved", () => {
  it("is written with the music on Save, and reopens showing the card as Accepted", async () => {
    const { bridge, user } = await acceptedAProposal();
    await letTheAppRunItsEffects();
    await user.keyboard(SAVE);
    await waitFor(() => expect(bridge.chats[SONG][1].proposal).toEqual({ outcome: "accepted", variation: null, added: 0, undone: false, tracks: [] }));
    expect(bridge.saveCalls).toEqual([false]);
    await waitFor(() => expect(shownAsEdited()).toBe(false));

    await openedAnotherAndCameBack({ bridge, user }, "nothing to ask");
    const [card] = await screen.findAllByRole("group", { name: "Proposed change" });
    expect(card.textContent).toContain("Accepted");
  });

  it("is written once, by Save itself", async () => {
    const { bridge, user } = await acceptedAProposal();
    const before = bridge.chatSaves.length;
    await letTheAppRunItsEffects();
    await user.keyboard(SAVE);
    await waitFor(() => expect(bridge.chats[SONG][1].proposal?.outcome).toBe("accepted"));
    expect(bridge.chatSaves.length - before).toBe(1);
  });

  it("is written when undo takes the music back to the saved state, with no new message", async () => {
    const { bridge, user } = await acceptedAProposal();
    expect(bridge.chats[SONG]).toEqual(proposedAndSaved);

    await user.keyboard(UNDO);
    await waitFor(() => expect(shownAsEdited()).toBe(false));
    await waitFor(() => expect(bridge.chats[SONG][1].proposal?.outcome).toBe("accepted"));
    expect(bridge.chats[SONG]).toHaveLength(proposedAndSaved.length);
  });
});

describe("a conversation whose write is answered only after undo took the music back to the saved state", () => {
  it("is written once that answer comes", async () => {
    const { bridge, user } = await acceptedAProposal();
    const saveChat = bridge.saveChat;
    const held: (() => void)[] = [];
    bridge.saveChat = (entries, lyrics) => {
      const answer = saveChat(entries, lyrics);
      return new Promise<ChatSaved>((resolve) => held.push(() => void answer.then(resolve)));
    };
    await user.click(screen.getByRole("button", { name: "Clear chat" }));
    await user.click(within(screen.getByRole("alertdialog", { name: "Clear chat" })).getByRole("button", { name: "Clear" }));
    await waitFor(() => expect(held).toHaveLength(1));
    bridge.saveChat = saveChat;

    await user.keyboard(UNDO);
    await waitFor(() => expect(shownAsEdited()).toBe(false));
    await act(async () => held.forEach((answer) => answer()));
    await waitFor(() => expect(bridge.chats[SONG]).toEqual([]));
  });
});

describe("the conversation while the music is saved", () => {
  it("is written as each message comes", async () => {
    const { bridge, user } = await renderApp([says("Two notes."), says("Yes.")], (b) => (b.savedAs = SONG));
    await askClaude(user, "what is here?", "Two notes.");
    await waitFor(() => expect(bridge.chats[SONG]).toHaveLength(2));
    await askClaude(user, "sure?", "Yes.");
    await waitFor(() => expect(bridge.chats[SONG]).toHaveLength(4));
  });
});
