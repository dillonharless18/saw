// Seam: the chat panel through the app, with the bridge and the model
// provider faked. Stopping a reply in flight, and sending over one.

import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import { stoppedNote } from "../model/chat";
import { createFakeBridge } from "../testing/fakeBridge";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, stalls, type Script } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const STOPPED = "You stopped this reply.";

async function renderApp(...scripts: Script[]) {
  const bridge = createFakeBridge(project);
  const provider = createScriptedProvider(...scripts);
  render(<App bridge={bridge} createProvider={() => provider} />);
  await screen.findByLabelText("Piano roll");
  await act(async () => {});
  return { bridge, provider, user: userEvent.setup() };
}

const chatBox = () => screen.findByLabelText("Ask Claude") as Promise<HTMLTextAreaElement>;

async function send(user: ReturnType<typeof userEvent.setup>, text: string) {
  await user.click(await chatBox());
  await user.keyboard(`${text}{Enter}`);
}

const stopButton = () => screen.queryByRole("button", { name: "Stop" });
const newButton = () => screen.getByRole("button", { name: "New" }) as HTMLButtonElement;

/** The text of every message in the chat, in order. */
const said = () => [...document.querySelectorAll("[data-entry]")].map((entry) => entry.textContent);

describe("stopping a reply", () => {
  it("offers Stop only while Claude is answering", async () => {
    const { user } = await renderApp(says("Done."));
    expect(stopButton()).toBeNull();

    await send(user, "what is here?");
    await screen.findByText("Done.");

    expect(stopButton()).toBeNull();
  });

  it("stops with the button, keeping what had arrived", async () => {
    const { user } = await renderApp(stalls("Two notes, ", "a fif"));
    await send(user, "what is here?");
    await screen.findByText("Two notes, a fif");

    await user.click(stopButton() as HTMLElement);

    await screen.findByText(STOPPED);
    expect(said()).toEqual(["what is here?", "Two notes, a fif", STOPPED]);
    expect(stopButton()).toBeNull();
    // The app is no longer waiting on Claude.
    expect(newButton().disabled).toBe(false);
  });

  it("stops with Escape in the question box, keeping a draft", async () => {
    const { user } = await renderApp(stalls("Thinking it thr"));
    await send(user, "what is here?");
    await screen.findByText("Thinking it thr");

    await user.keyboard("and another thing{Escape}");

    await screen.findByText(STOPPED);
    expect((await chatBox()).value).toBe("and another thing");
  });

  it("stops with ⌘. from anywhere", async () => {
    const { user } = await renderApp(stalls("Thinking it thr"));
    await send(user, "what is here?");
    await screen.findByText("Thinking it thr");
    (await chatBox()).blur();

    await user.keyboard("{Meta>}.{/Meta}");

    await screen.findByText(STOPPED);
  });

  it("says so when nothing had arrived yet", async () => {
    const { user } = await renderApp(stalls());
    await send(user, "what is here?");
    await waitFor(() => expect(stopButton()).toBeTruthy());

    await user.click(stopButton() as HTMLElement);

    await screen.findByText(STOPPED);
    expect(said()).toEqual(["what is here?", STOPPED]);
  });

  it("tells Claude what was stopped when the next question is asked", async () => {
    const { user, provider } = await renderApp(stalls("Two notes, a fif"), says("In C."));
    await send(user, "what is here?");
    await screen.findByText("Two notes, a fif");
    await user.click(stopButton() as HTMLElement);
    await screen.findByText(STOPPED);

    await send(user, "what key?");
    await screen.findByText("In C.");

    const sent = provider.requests[1].messages;
    expect(sent.map((m) => m.role)).toEqual(["user", "user", "user"]);
    expect(sent[0]).toHaveProperty("text", expect.stringContaining("what is here?"));
    expect(sent[1]).toEqual({ role: "user", text: stoppedNote("Two notes, a fif") });
    expect(sent[2]).toHaveProperty("text", expect.stringContaining("what key?"));
  });

  it("keeps a settings change Claude had already made, with its card", async () => {
    const { user, bridge } = await renderApp(
      asks({ id: "t1", name: "set_project", input: { length_bars: null, loop_start_bar: null, loop_end_bar: null, tempo_bpm: 90 } }),
      stalls("Slowed it"),
    );
    await send(user, "slow it down");
    await screen.findByText("Slowed it");

    await user.click(stopButton() as HTMLElement);
    await screen.findByText(STOPPED);

    expect(bridge.settingsCalls).toHaveLength(1);
    expect(screen.getByRole("group", { name: "Project changed" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Undo" })).toBeTruthy();
  });
});

describe("sending while Claude is answering", () => {
  it("stops the reply and sends the new message at once", async () => {
    const { user, provider } = await renderApp(stalls("Two notes, a fif"), says("In C."));
    await send(user, "what is here?");
    await screen.findByText("Two notes, a fif");

    await send(user, "never mind, what key?");

    await screen.findByText("In C.");
    expect(said()).toEqual(["what is here?", "Two notes, a fif", STOPPED, "never mind, what key?", "In C."]);
    expect(provider.requests).toHaveLength(2);
    expect(provider.requests[1].messages.at(-2)).toEqual({ role: "user", text: stoppedNote("Two notes, a fif") });
    expect(stopButton()).toBeNull();
  });

  it("keeps the app waiting on Claude from one reply to the next", async () => {
    const { user } = await renderApp(stalls("One"), stalls("Two"));
    await send(user, "first");
    await screen.findByText("One");

    await send(user, "second");
    await screen.findByText("Two");

    expect(newButton().disabled).toBe(true);
    expect(stopButton()).toBeTruthy();
    await user.click(stopButton() as HTMLElement);
    await waitFor(() => expect(newButton().disabled).toBe(false));
    expect(said()).toEqual(["first", "One", STOPPED, "second", "Two", STOPPED]);
  });

  it("goes on taking messages, each stopping the one before", async () => {
    const { user, provider } = await renderApp(stalls("One"), stalls("Two"), says("Third answered."));
    await send(user, "first");
    await screen.findByText("One");
    await send(user, "second");
    await screen.findByText("Two");

    await send(user, "third");

    await screen.findByText("Third answered.");
    expect(said()).toEqual(["first", "One", STOPPED, "second", "Two", STOPPED, "third", "Third answered."]);
    expect(provider.requests).toHaveLength(3);
    expect(newButton().disabled).toBe(false);
  });
});
