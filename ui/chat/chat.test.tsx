import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { chatMenuItem, chooseFromChatMenu } from "../testing/chatMenu";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import { MAX_TOOL_CALLS } from "../model/chat";
import { ModelError, type ModelEvent, type ModelProvider } from "../model/provider";
import { createFakeBridge, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { click, onLow, project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, turn, type Script } from "../testing/scriptedProvider";
import { SYSTEM_PROMPT } from "./systemPrompt";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SYNTH_TRACK_ID = 1;
const BASS_TRACK_ID = 2;

interface Setup {
  bridge?: ReturnType<typeof createFakeBridge>;
  provider?: ModelProvider;
}

async function renderApp(scripts: Script[] = [], setup: Setup = {}) {
  const bridge = setup.bridge ?? createFakeBridge(project);
  const provider = createScriptedProvider(...scripts);
  const keysUsed: string[] = [];
  await renderLoaded(
    <App
      bridge={bridge}
      createProvider={(apiKey) => {
        keysUsed.push(apiKey);
        return setup.provider ?? provider;
      }}
    />,
  );
  return { bridge, provider, keysUsed, user: userEvent.setup() };
}

const chatBox = () => screen.findByLabelText("Ask Claude") as Promise<HTMLTextAreaElement>;

async function send(user: ReturnType<typeof userEvent.setup>, text: string) {
  await user.click(await chatBox());
  await user.keyboard(`${text}{Enter}`);
}

const said = () => [...document.querySelectorAll("[data-entry]")].map((entry) => entry.textContent);

describe("asking about the music", () => {
  it("shows the question and Claude's reply", async () => {
    const { user, keysUsed } = await renderApp([says("Two notes, ", "a fifth apart.")]);

    await send(user, "what is going on here?");

    expect(await screen.findByText("Two notes, a fifth apart.")).toBeTruthy();
    expect(screen.getByText("what is going on here?")).toBeTruthy();
    expect((await chatBox()).value).toBe("");
    expect(keysUsed).toEqual(["test-key", "test-key"]);
  });

  it("tells Claude which track is showing with each question: the first, then the one the user moves to", async () => {
    const twoTracks = { ...project, tracks: [track(SYNTH_TRACK_ID, "Synth"), track(BASS_TRACK_ID, "Bass", { sound: "bass" })] };
    const { user, bridge } = await renderApp([says("The synth."), says("The bass.")], { bridge: createFakeBridge(twoTracks) });

    await send(user, "what am I looking at?");
    await screen.findByText("The synth.");
    await user.click(within(screen.getByRole("navigation", { name: "Tracks" })).getByRole("button", { name: "Bass" }));
    await send(user, "and now?");
    await screen.findByText("The bass.");

    expect(bridge.contextShowing).toEqual([SYNTH_TRACK_ID, BASS_TRACK_ID]);
  });

  it("tells Claude to choose the track by what is asked for, and how a drum track is written", async () => {
    const { user, provider } = await renderApp([says("Done.")]);

    await send(user, "write me a bassline");
    await screen.findByText("Done.");

    const told = provider.requests[0].system;
    expect(told).toContain("Choose the track by what is asked for, not by which one is showing: a bassline goes on a bass track");
    expect(told).toContain("names the pad that is hit where a pitch would be");
  });

  it("sends the selected notes as context with the question", async () => {
    const { user, bridge, provider } = await renderApp([says("One note.")]);
    const canvas = screen.getByLabelText("Piano roll");
    await click(canvas, onLow);

    await send(user, "what is this?");
    await screen.findByText("One note.");

    expect(bridge.contextCalls).toEqual([{ notes: [{ clipId: 1, noteId: 1 }] }]);
    const sent = provider.requests[0].messages[0];
    const whatTheCoreSays = "<project_context>\nSelected: 1 notes\n";
    const theGridStepAsTheAppStarts = "The user's Grid step is 1/16. ";
    const theFixturesTwoBarsInView = "Their editor has bars 1 to 2 in view.\n";
    expect(sent).toEqual({
      role: "user",
      text: whatTheCoreSays + theGridStepAsTheAppStarts + theFixturesTwoBarsInView + "</project_context>\n\nwhat is this?",
    });
    expect(screen.queryByText(/project_context/), "the context is for Claude; the panel shows only what the user typed").toBeNull();
  });

  it("lets Claude read the clip when nothing is selected", async () => {
    const { user, bridge, provider } = await renderApp([
      asks({ id: "t1", name: "read_region", input: { start_bar: 1, end_bar: 2 } }),
      says("Bars 1 and 2 hold one D."),
    ]);

    await send(user, "what is in the clip?");

    expect(await screen.findByText("Bars 1 and 2 hold one D.")).toBeTruthy();
    expect(provider.requests[0].messages[0]).toHaveProperty("text", expect.stringContaining("Nothing is selected."));
    expect(provider.requests[0].tools.map((t) => t.name)).toContain("read_region");
    expect(bridge.regionCalls).toEqual([{ startBar: 1, endBar: 2 }]);
    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [{ callId: "t1", content: "notes in bars 1 to 2", isError: false }],
    });
  });

  it("shows the reply as it streams, before the turn is finished", async () => {
    let finish = () => {};
    const finished = new Promise<void>((resolve) => (finish = resolve));
    const slow: ModelProvider = {
      async *streamTurn(): AsyncIterable<ModelEvent> {
        yield { type: "text", delta: "Still wri" };
        await finished;
        yield { type: "text", delta: "ting." };
        yield { type: "turn", turn: turn("Still writing.") };
      },
    };
    const { user } = await renderApp([], { provider: slow });

    await send(user, "go");

    expect(await screen.findByText("Still wri")).toBeTruthy();

    await act(async () => finish());
    expect(await screen.findByText("Still writing.")).toBeTruthy();
  });

  it("keeps the conversation going across questions", async () => {
    const { user, provider } = await renderApp([says("First answer."), says("Second answer.")]);

    await send(user, "one");
    await screen.findByText("First answer.");
    await send(user, "two");
    await screen.findByText("Second answer.");

    expect(provider.requests[1].messages.map((m) => m.role)).toEqual(["user", "assistant", "user"]);
  });

  it("sends the same system prompt with every question, whatever changed between them, so it caches", async () => {
    const { user, provider } = await renderApp([says("First answer."), says("Second answer.")]);

    await send(user, "one");
    await screen.findByText("First answer.");
    await click(screen.getByLabelText("Piano roll"), onLow);
    await send(user, "two");
    await screen.findByText("Second answer.");

    expect(provider.requests.map((request) => request.system)).toEqual([SYSTEM_PROMPT, SYSTEM_PROMPT]);
  });

  it("breaks the line on Shift+Enter instead of sending", async () => {
    const { user, provider } = await renderApp([says("ok")]);

    await user.click(await chatBox());
    await user.keyboard("line one{Shift>}{Enter}{/Shift}line two");

    expect((await chatBox()).value).toBe("line one\nline two");
    expect(provider.requests).toHaveLength(0);
  });
});

describe("when Claude does not answer", () => {
  it("says so when Claude declines", async () => {
    const { user } = await renderApp([[{ type: "turn", turn: turn("", "refused") }]]);
    await send(user, "go");
    expect(await screen.findByText(/declined/i)).toBeTruthy();
  });

  it("keeps what arrived of a reply that was cut off, then says it was cut off", async () => {
    const { user } = await renderApp([[{ type: "turn", turn: turn("Bars 1 to", "truncated") }]]);
    await send(user, "go");

    await screen.findByText("The reply was cut off before it finished. Try asking for less at once.");
    expect(said()).toEqual(["go", "Bars 1 to", "The reply was cut off before it finished. Try asking for less at once."]);
  });

  it("says only that a reply was cut off when none of it arrived", async () => {
    const { user } = await renderApp([[{ type: "turn", turn: turn("", "truncated") }]]);
    await send(user, "go");

    await screen.findByText("The reply was cut off before it finished. Try asking for less at once.");
    expect(said()).toEqual(["go", "The reply was cut off before it finished. Try asking for less at once."]);
  });

  it("stops a question Claude keeps reading for without answering, and offers to carry on", async () => {
    const reading = asks({ id: "t1", name: "read_region", input: { start_bar: 1, end_bar: 2 } });
    const { user } = await renderApp(Array.from({ length: MAX_TOOL_CALLS }, () => reading));
    await send(user, "go");

    const stopped = `Claude stopped after ${MAX_TOOL_CALLS} steps, before it finished.`;
    await screen.findByText(stopped);
    expect(said()[0]).toBe("go");
    expect(said()).toHaveLength(2);
    expect(screen.getByRole("button", { name: "Carry on" })).toBeTruthy();
  });

  it("says so when Claude's reply is empty", async () => {
    const { user } = await renderApp([says()]);
    await send(user, "go");

    expect(await screen.findByText("(Claude sent an empty reply.)")).toBeTruthy();
  });

  it("says what went wrong when something other than the model fails, and keeps the key", async () => {
    const { user } = await renderApp([new Error("the disk is full")]);
    await send(user, "go");

    expect(await screen.findByText("Something went wrong: the disk is full")).toBeTruthy();
    expect(screen.queryByLabelText("Anthropic API key")).toBeNull();
  });

  it("shows why a request failed and can be asked again", async () => {
    const { user } = await renderApp([new ModelError("network", "Could not reach Anthropic."), says("Back.")]);

    await send(user, "go");
    expect(await screen.findByText("Could not reach Anthropic.")).toBeTruthy();

    await send(user, "go again");
    expect(await screen.findByText("Back.")).toBeTruthy();
  });
});

describe("the API key", () => {
  it("asks for a key when none is stored, saves it to the Keychain and then chats", async () => {
    const bridge = createFakeBridge(project);
    bridge.apiKey = null;
    const { user, keysUsed } = await renderApp([says("Hello.")], { bridge });

    expect(screen.queryByLabelText("Ask Claude")).toBeNull();
    await user.type(await screen.findByLabelText("Anthropic API key"), "sk-new-key");
    await user.click(screen.getByRole("button", { name: "Save key" }));

    await send(user, "hi");
    expect(await screen.findByText("Hello.")).toBeTruthy();
    expect(bridge.apiKey).toBe("sk-new-key");
    expect(keysUsed).toEqual(["sk-new-key", "sk-new-key"]);
  });

  it("asks for a key and says why when the Keychain cannot be read", async () => {
    const bridge = createFakeBridge(project);
    bridge.getApiKey = async () => {
      throw "the Keychain is locked";
    };
    await renderApp([], { bridge });

    expect(await screen.findByLabelText("Anthropic API key")).toBeTruthy();
    expect(screen.getByText("the Keychain is locked")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Keep the current API key" })).toBeNull();
    expect(screen.queryByLabelText("Ask Claude")).toBeNull();
  });

  it("keeps asking for the key and says why when it cannot be saved", async () => {
    const bridge = createFakeBridge(project);
    bridge.apiKey = null;
    bridge.setApiKey = async () => {
      throw new Error("the Keychain refused it");
    };
    const { user } = await renderApp([], { bridge });

    const field = await screen.findByLabelText("Anthropic API key");
    await user.type(field, "sk-new-key");
    await user.click(screen.getByRole("button", { name: "Save key" }));

    expect(await screen.findByText("the Keychain refused it")).toBeTruthy();
    expect((screen.getByLabelText("Anthropic API key") as HTMLInputElement).value).toBe("sk-new-key");
    expect(screen.queryByLabelText("Ask Claude")).toBeNull();
  });

  it("offers to replace the key when Anthropic rejects it", async () => {
    const { user } = await renderApp([new ModelError("auth", "Anthropic rejected the API key.")]);

    await send(user, "go");

    expect(await screen.findByText("Anthropic rejected the API key.")).toBeTruthy();
    expect(await screen.findByLabelText("Anthropic API key")).toBeTruthy();
  });
});

describe("going back to the piano roll", () => {
  it("hands the keyboard back when the roll is clicked, though its press keeps the browser from moving focus, so Delete removes notes again", async () => {
    const { user, bridge } = await renderApp();
    const box = await chatBox();
    await user.click(box);
    await user.keyboard("hello");

    const canvas = screen.getByLabelText("Piano roll");
    await click(canvas, onLow);
    await user.keyboard("{Backspace}");

    expect(document.activeElement).not.toBe(box);
    expect(box.value).toBe("hello");
    expect(bridge.commands).toEqual([{ type: "deleteNotes", notes: [{ clipId: 1, noteId: 1 }] }]);
  });
});

describe("changing the API key", () => {
  it("is API key… in the chat's More menu, its tooltip naming the Anthropic API key", async () => {
    const { user } = await renderApp([]);
    await screen.findByLabelText("Ask Claude");

    expect((await chatMenuItem(user, "API key…")).title).toBe("Change the Anthropic API key Claude uses");
    expect(screen.queryByRole("button", { name: "Change key" })).toBeNull();
  });

  it("can be backed out of, keeping the API key in use", async () => {
    const { user, bridge, keysUsed } = await renderApp([says("Still here.")]);

    await screen.findByLabelText("Ask Claude");
    await chooseFromChatMenu(user, "API key…");
    expect(screen.queryByLabelText("Ask Claude")).toBeNull();
    await user.click(screen.getByRole("button", { name: "Keep the current API key" }));

    await send(user, "hi");
    expect(await screen.findByText("Still here.")).toBeTruthy();
    expect(bridge.apiKey).toBe("test-key");
    expect(new Set(keysUsed)).toEqual(new Set(["test-key"]));
  });

  it("takes ⌘K to the key field while a key is being entered", async () => {
    const bridge = createFakeBridge(project);
    bridge.apiKey = null;
    await renderApp([], { bridge });
    const field = await screen.findByLabelText("Anthropic API key");

    fireEvent.keyDown(window, { key: "k", metaKey: true });

    expect(document.activeElement).toBe(field);
  });
});

describe("reaching the chat box from the keyboard", () => {
  it("focuses the chat box on ⌘K", async () => {
    await renderApp();
    const box = await chatBox();
    expect(document.activeElement).not.toBe(box);

    fireEvent.keyDown(window, { key: "k", metaKey: true });

    expect(document.activeElement).toBe(box);
  });

  it("focuses the chat box on / without typing it", async () => {
    const { user } = await renderApp();
    const box = await chatBox();

    await user.keyboard("/");

    expect(document.activeElement).toBe(box);
    expect(box.value).toBe("");
  });

  it("types / normally once in the chat box, and never plays or deletes from there", async () => {
    const { user, bridge } = await renderApp();
    const box = await chatBox();
    const canvas = screen.getByLabelText("Piano roll");
    await click(canvas, onLow);

    await user.click(box);
    await user.keyboard("a / b{Backspace}");

    await waitFor(() => expect(box.value).toBe("a / "));
    expect(bridge.toggleCalls).toBe(0);
    expect(bridge.commands).toEqual([]);
  });
});
