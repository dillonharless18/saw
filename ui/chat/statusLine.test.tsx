import { act, cleanup, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import { MAX_TOOL_CALLS } from "../model/chat";
import type { ModelEvent, ToolCall } from "../model/provider";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, stalls, type Script } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const writes = (id: string, bar: number): ToolCall => ({
  id,
  name: "write_notes",
  input: { track: "Synth", start_bar: bar, end_bar: bar + 3, notes: "", variation: "", extend: false, summary: "A test change." },
});

function held(): { release(): void; until: Promise<void> } {
  let release = () => {};
  const until = new Promise<void>((resolve) => (release = resolve));
  return { release, until };
}

function heldThen(hold: Promise<void>, events: ModelEvent[]): Script {
  return async function* () {
    await hold;
    yield* events;
  };
}

async function renderApp(...scripts: Script[]) {
  const bridge = createFakeBridge(project);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

async function send(user: ReturnType<typeof userEvent.setup>, text: string) {
  await user.click(await screen.findByLabelText("Ask Claude"));
  await user.keyboard(`${text}{Enter}`);
}

const statusLine = () => screen.queryByRole("status", { name: "Claude is working" });
const lineReads = async (words: string) => waitFor(() => expect(statusLine()?.textContent).toBe(words));

describe("the status line while Claude works", () => {
  it("says Thinking… from the moment the question is sent, and goes when Claude answers", async () => {
    const first = held();
    const { user } = await renderApp(heldThen(first.until, says("Two notes.")));

    await send(user, "what is here?");

    await lineReads("Thinking…");
    await act(async () => first.release());
    await screen.findByText("Two notes.");
    expect(statusLine()).toBeNull();
  });

  it("follows each step, naming its track and bars, and says Thinking… between rounds", async () => {
    const step = held();
    const second = held();
    const { bridge, user } = await renderApp(asks(writes("w1", 9)), heldThen(second.until, says("Done.")));
    const write = bridge.writeNotes.bind(bridge);
    bridge.writeNotes = async (request) => {
      await step.until;
      return write(request);
    };

    await send(user, "write the synth");

    await lineReads("Writing Synth, bars 9 to 12…");
    await act(async () => step.release());
    await lineReads("Thinking…");
    await act(async () => second.release());
    await screen.findByText("Done.");
    expect(statusLine()).toBeNull();
  });

  it("stays under the reply while its text streams, and goes when the reply is stopped", async () => {
    const { user } = await renderApp(stalls("Two notes, ", "a fif"));
    await send(user, "what is here?");
    await screen.findByText("Two notes, a fif");

    await lineReads("Thinking…");
    await user.click(screen.getByRole("button", { name: "Stop" }));

    await screen.findByText("You stopped this reply.");
    expect(statusLine()).toBeNull();
  });

  it("goes when Claude is cut off at the cap", async () => {
    const untilTheCap = Array.from({ length: MAX_TOOL_CALLS }, (_, i) => asks(writes(`w${i}`, i + 1)));
    const { user } = await renderApp(...untilTheCap);

    await send(user, "make me a track");

    await screen.findByRole("button", { name: "Carry on" });
    expect(statusLine()).toBeNull();
  });
});
