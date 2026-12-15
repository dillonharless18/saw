import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import { sentMidTask, stoppedNote } from "../model/chat";
import type { ModelTurn } from "../model/provider";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { low, project, ref, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, stalls, turn, type Script } from "../testing/scriptedProvider";
import { unsavedPrompt } from "../testing/unsavedPrompt";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const STOPPED = "You stopped this reply.";

async function renderApp(...scripts: Script[]) {
  const bridge = createFakeBridge(project);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

const chatBox = () => screen.findByLabelText("Ask Claude") as Promise<HTMLTextAreaElement>;

async function send(user: ReturnType<typeof userEvent.setup>, text: string) {
  await user.click(await chatBox());
  await user.keyboard(`${text}{Enter}`);
}

const stopButton = () => screen.queryByRole("button", { name: "Stop" });
async function newIsHeldBack(user: ReturnType<typeof userEvent.setup>) {
  await user.keyboard("{Meta>}n{/Meta}");
  const offered = screen.queryByRole("dialog", { name: "New project" }) !== null || unsavedPrompt() !== null;
  if (offered) await user.keyboard("{Escape}");
  return !offered;
}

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
    expect(await newIsHeldBack(user)).toBe(false);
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
      asks({ id: "t1", name: "set_project", input: { length_bars: null, cycle_start_bar: null, cycle_end_bar: null, tempo_bpm: 90 } }),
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

describe("stopping a reply that had already done something", () => {
  const slowDown = { id: "t1", name: "set_project", input: { length_bars: null, cycle_start_bar: null, cycle_end_bar: null, tempo_bpm: 90 } };
  const writeNotes = {
    id: "w1",
    name: "write_notes",
    input: { track: "Synth", start_bar: 1, end_bar: 1, notes: "1.1.000 D3 1/8 v100", variation: null, extend: false, summary: "A test change." },
  };

  it("keeps everything that was on screen, not only the last part", async () => {
    const { user } = await renderApp(
      [
        { type: "text", delta: "I'll slow it down. " },
        { type: "turn", turn: turn("I'll slow it down. ", "tools", [slowDown]) },
      ],
      stalls("Done, it"),
    );
    await send(user, "slow it down");
    await screen.findByText("I'll slow it down. Done, it");

    await user.click(stopButton() as HTMLElement);
    await screen.findByText(STOPPED);

    expect(said()[1]).toContain("I'll slow it down. Done, it");
  });

  it("leaves a proposal Claude had written open, with its card", async () => {
    const { user, bridge } = await renderApp(asks(writeNotes), stalls("I doubled"));
    bridge.nextProposal = {
      range: { startTick: 0, endTick: 3_840 },
      removed: [ref(low)],
      added: [{ pitch: 50, startTick: 0, durationTicks: 480, velocity: 100, lyric: "" }],
    };
    await send(user, "make this busier");
    await screen.findByText("I doubled");

    await user.keyboard("{Escape}");
    await screen.findByText(STOPPED);

    expect(bridge.rejectCalls).toBe(0);
    const cards = screen.getAllByRole("group", { name: "Proposed change" });
    expect(cards).toHaveLength(1);
    expect(within(cards[0]).getByText("Proposal open in the piano roll")).toBeTruthy();
    expect(cards[0].closest("[data-entry]")?.textContent).toContain("I doubled");
  });

  it("puts the keyboard back in the question box after Stop", async () => {
    const { user } = await renderApp(stalls("Thinking it thr"));
    await send(user, "what is here?");
    await screen.findByText("Thinking it thr");

    await user.click(stopButton() as HTMLElement);
    await screen.findByText(STOPPED);

    expect(document.activeElement).toBe(await chatBox());
  });

  it("stops with ⌘. even while the unsaved-changes prompt is up", async () => {
    const { user, bridge } = await renderApp(stalls("Thinking it thr"));
    await send(user, "what is here?");
    await screen.findByText("Thinking it thr");
    act(() => bridge.requestQuit());
    await screen.findByRole("alertdialog", { name: "Unsaved changes" });

    await user.keyboard("{Meta>}.{/Meta}");

    await screen.findByText(STOPPED);
  });
});

function heldUntilReleased(before: string, ended: ModelTurn) {
  let release = () => {};
  const released = new Promise<void>((resolve) => (release = resolve));
  const script: Script = async function* () {
    yield { type: "text", delta: before };
    await released;
    yield { type: "turn", turn: ended };
  };
  return { script, release };
}

const slowDown = { id: "t1", name: "set_project", input: { length_bars: null, cycle_start_bar: null, cycle_end_bar: null, tempo_bpm: 90 } };

describe("sending while Claude is answering", () => {
  it("shows the message at once and lets the reply carry on, Claude getting it on its next step marked as sent mid-task", async () => {
    const held = heldUntilReleased("Slowing it. ", turn("Slowing it. ", "tools", [slowDown]));
    const { user, provider } = await renderApp(held.script, says("Slower, and in minor."));
    await send(user, "slow it down");
    await screen.findByText("Slowing it.");

    await send(user, "and make it minor");

    expect(said().slice(0, 2)).toEqual(["slow it down", "and make it minor"]);
    expect(stopButton()).toBeTruthy();
    expect(await newIsHeldBack(user)).toBe(true);
    act(held.release);
    await screen.findByText("Slower, and in minor.");
    expect(said().slice(0, 2)).toEqual(["slow it down", "and make it minor"]);
    expect(said()[2]).toMatch(/^Slower, and in minor\.Project changed/);
    expect(said()).toHaveLength(3);
    expect(provider.requests).toHaveLength(2);
    expect(provider.requests[1].messages.map((m) => m.role)).toEqual(["user", "assistant", "toolResults", "user"]);
    expect(provider.requests[1].messages.at(-1)).toEqual(sentMidTask({ role: "user", text: "and make it minor" }));
    expect(stopButton()).toBeNull();
  });

  it("starts a new turn as soon as the reply ends when Claude had only text left to write", async () => {
    const held = heldUntilReleased("Here it is.", turn("Here it is."));
    const { user, provider } = await renderApp(held.script, says("Now in minor."));
    await send(user, "write a tune");
    await screen.findByText("Here it is.");

    await send(user, "and make it minor");
    act(held.release);

    await screen.findByText("Now in minor.");
    expect(said()).toEqual(["write a tune", "and make it minor", "Here it is.", "Now in minor."]);
    const sent = provider.requests[1].messages;
    expect(sent.map((m) => m.role)).toEqual(["user", "assistant", "user"]);
    expect(sent[2]).toHaveProperty("text", expect.stringContaining("and make it minor"));
    expect(sent[2]).toHaveProperty("text", expect.not.stringContaining("while you were working"));
    await waitFor(() => expect(stopButton()).toBeNull());
  });

  it("answers a message sent after Stop while the stopped reply is still ending, after the stop notice", async () => {
    const held = heldUntilReleased("Work", turn("Work"));
    const { user, provider } = await renderApp(held.script, says("In C."));
    await send(user, "write a tune");
    await screen.findByText("Work");
    await user.click(stopButton() as HTMLElement);

    await send(user, "what key?");
    act(held.release);

    await screen.findByText("In C.");
    expect(said()).toEqual(["write a tune", "Work", STOPPED, "what key?", "In C."]);
    expect(provider.requests[1].messages.at(-1)).toHaveProperty("text", expect.stringContaining("what key?"));
    expect(provider.requests[1].messages.at(-1)).toHaveProperty("text", expect.not.stringContaining("while you were working"));
  });

  it("still stops with Stop, and Claude has the message when the next one is sent", async () => {
    const { user, provider } = await renderApp(stalls("Work"), says("In C."));
    await send(user, "write a tune");
    await screen.findByText("Work");
    await send(user, "and make it minor");

    await user.click(stopButton() as HTMLElement);

    await screen.findByText(STOPPED);
    expect(said()).toEqual(["write a tune", "and make it minor", "Work", STOPPED]);
    await send(user, "what key?");
    await screen.findByText("In C.");
    expect(provider.requests[1].messages.slice(1, 3)).toEqual([
      { role: "user", text: stoppedNote("Work") },
      sentMidTask({ role: "user", text: "and make it minor" }),
    ]);
  });
});
