// Seam: the chat panel, end to end through the UI.
//
// Two things are faked: the bridge (at the IPC boundary) and the model
// provider (scripted turns). The tool loop, the read_region tool and the
// panel run for real.

import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { NoteView, ProjectView } from "../bridge";
import { ModelError, type ModelEvent, type ModelProvider } from "../model/provider";
import { createFakeBridge, emptyProject } from "../testing/fakeBridge";
import { asks, createScriptedProvider, says, turn, type Script } from "../testing/scriptedProvider";

const GUTTER = 44;
const note: NoteView = { clipId: 1, noteId: 1, pitch: 50, startTick: 0, durationTicks: 960, velocity: 100 };
// A second, high note fits the view to pitches 48–71, as in editingGestures.test.tsx.
const high: NoteView = { clipId: 1, noteId: 2, pitch: 69, startTick: 3_840, durationTicks: 480, velocity: 100 };
const project: ProjectView = { ...emptyProject, notes: [note, high] };
/** `note` spans x 44–140, y 420–440 on screen (see editingGestures.test.tsx). */
const onNote = { clientX: 90, clientY: 430 };

/** jsdom has no ResizeObserver; report a fixed canvas size instead. */
class FixedSizeObserver {
  constructor(private callback: (entries: { contentRect: { width: number; height: number } }[]) => void) {}
  observe() {
    this.callback([{ contentRect: { width: GUTTER + 768, height: 480 } }]);
  }
  disconnect() {}
}

beforeEach(() => {
  globalThis.ResizeObserver = FixedSizeObserver as unknown as typeof ResizeObserver;
});
afterEach(cleanup);

interface Setup {
  bridge?: ReturnType<typeof createFakeBridge>;
  provider?: ModelProvider;
}

async function renderApp(scripts: Script[] = [], setup: Setup = {}) {
  const bridge = setup.bridge ?? createFakeBridge(project);
  const provider = createScriptedProvider(...scripts);
  const keysUsed: string[] = [];
  render(
    <App
      bridge={bridge}
      createProvider={(apiKey) => {
        keysUsed.push(apiKey);
        return setup.provider ?? provider;
      }}
    />,
  );
  await screen.findByLabelText("Piano roll");
  await act(async () => {});
  return { bridge, provider, keysUsed, user: userEvent.setup() };
}

const chatBox = () => screen.findByLabelText("Ask Claude") as Promise<HTMLTextAreaElement>;

async function send(user: ReturnType<typeof userEvent.setup>, text: string) {
  await user.click(await chatBox());
  await user.keyboard(`${text}{Enter}`);
}

describe("asking about the music", () => {
  it("shows the question and Claude's reply", async () => {
    const { user, keysUsed } = await renderApp([says("Two notes, ", "a fifth apart.")]);

    await send(user, "what is going on here?");

    expect(await screen.findByText("Two notes, a fifth apart.")).toBeTruthy();
    expect(screen.getByText("what is going on here?")).toBeTruthy();
    expect((await chatBox()).value).toBe("");
    expect(keysUsed).toEqual(["test-key"]);
  });

  it("sends the selected notes as context with the question", async () => {
    const { user, bridge, provider } = await renderApp([says("One note.")]);
    const canvas = screen.getByLabelText("Piano roll");
    await act(async () => {
      fireEvent.mouseDown(canvas, { button: 0, ...onNote });
      fireEvent.mouseUp(window, onNote);
    });

    await send(user, "what is this?");
    await screen.findByText("One note.");

    expect(bridge.contextCalls).toEqual([[{ clipId: 1, noteId: 1 }]]);
    const sent = provider.requests[0].messages[0];
    expect(sent).toEqual({
      role: "user",
      text: "<project_context>\nSelected: 1 notes\n</project_context>\n\nwhat is this?",
    });
    // The context is for Claude; the panel shows only what the user typed.
    expect(screen.queryByText(/project_context/)).toBeNull();
  });

  it("lets Claude read the clip when nothing is selected", async () => {
    const { user, bridge, provider } = await renderApp([
      asks({ id: "t1", name: "read_region", input: { start_bar: 1, end_bar: 2 } }),
      says("Bars 1 and 2 hold one D."),
    ]);

    await send(user, "what is in the clip?");

    expect(await screen.findByText("Bars 1 and 2 hold one D.")).toBeTruthy();
    expect(provider.requests[0].messages[0]).toHaveProperty("text", expect.stringContaining("Nothing is selected."));
    expect(provider.requests[0].tools.map((t) => t.name)).toEqual(["read_region"]);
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
    // No second question while the first is being answered: it stays in the box.
    await user.keyboard("again{Enter}");
    expect((await chatBox()).value).toBe("again");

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
    expect(keysUsed).toEqual(["sk-new-key"]);
  });

  it("offers to replace the key when Anthropic rejects it", async () => {
    const { user } = await renderApp([new ModelError("auth", "Anthropic rejected the API key.")]);

    await send(user, "go");

    expect(await screen.findByText("Anthropic rejected the API key.")).toBeTruthy();
    expect(await screen.findByLabelText("Anthropic API key")).toBeTruthy();
  });
});

describe("going back to the piano roll", () => {
  it("hands the keyboard back when the roll is clicked, so Delete removes notes again", async () => {
    const { user, bridge } = await renderApp();
    const box = await chatBox();
    await user.click(box);
    await user.keyboard("hello");

    // The roll's press handler cancels the browser's default, which is what would move focus.
    const canvas = screen.getByLabelText("Piano roll");
    await act(async () => {
      fireEvent.mouseDown(canvas, { button: 0, ...onNote });
      fireEvent.mouseUp(window, onNote);
    });
    await user.keyboard("{Backspace}");

    expect(document.activeElement).not.toBe(box);
    expect(box.value).toBe("hello");
    expect(bridge.commands).toEqual([{ type: "deleteNotes", notes: [{ clipId: 1, noteId: 1 }] }]);
  });
});

describe("changing the key", () => {
  it("can be backed out of, keeping the key in use", async () => {
    const { user, bridge, keysUsed } = await renderApp([says("Still here.")]);

    await user.click(await screen.findByRole("button", { name: "Change key" }));
    expect(screen.queryByLabelText("Ask Claude")).toBeNull();
    await user.click(screen.getByRole("button", { name: "Keep the current key" }));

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
    await act(async () => {
      fireEvent.mouseDown(canvas, { button: 0, ...onNote });
      fireEvent.mouseUp(window, onNote);
    });

    await user.click(box);
    await user.keyboard("a / b{Backspace}");

    await waitFor(() => expect(box.value).toBe("a / "));
    expect(bridge.toggleCalls).toBe(0);
    expect(bridge.commands).toEqual([]);
  });
});
