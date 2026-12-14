import { act, cleanup, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import { MAX_TOOL_CALLS } from "../model/chat";
import type { ModelEvent, ToolCall } from "../model/provider";
import { unfold } from "../testing/cardRows";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, stalls, type Script } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const WRITING = /^Writing…/;
const READY = "Ready for you";

const writes = (id: string, bar: number, variation = ""): ToolCall => ({
  id,
  name: "write_notes",
  input: { track: "Synth", start_bar: bar, end_bar: bar, notes: "", variation, extend: false, summary: "A test change." },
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
  return { bridge, user: userEvent.setup() };
}

async function send(user: ReturnType<typeof userEvent.setup>, text: string) {
  await user.click(await screen.findByLabelText("Ask Claude"));
  await user.keyboard(`${text}{Enter}`);
}

const accept = () => screen.getByRole("button", { name: "Accept" }) as HTMLButtonElement;

const card = () => screen.getByRole("group", { name: "Proposed change" });

async function acceptWaits(writing: string | RegExp = WRITING) {
  await waitFor(() => expect(accept().disabled).toBe(true));
  expect(screen.getByText(writing).id).toBe(accept().getAttribute("aria-describedby"));
  expect(card().classList).toContain("is-writing");
}

async function acceptIsLive() {
  await waitFor(() => expect(accept().disabled).toBe(false));
  expect(screen.queryByText(WRITING)).toBeNull();
  expect(screen.getByText(READY)).toBeTruthy();
  expect(card().classList).not.toContain("is-writing");
}

describe("Accept while Claude is still working", () => {
  it("is greyed out, the card saying Claude is still writing, while the question runs, and comes back with Ready for you when Claude answers", async () => {
    const rest = held();
    const { bridge, user } = await renderApp(asks(writes("w1", 1)), heldThen(rest.until, says("Done.")));

    await send(user, "write the synth");
    await acceptWaits();
    await user.click(accept());
    act(() => (document.activeElement as HTMLElement).blur());
    await user.keyboard("{Enter}");
    expect(bridge.acceptCalls).toEqual([]);

    await act(async () => rest.release());
    await screen.findByText("Done.");
    await acceptIsLive();
    await user.click(accept());
    await waitFor(() => expect(bridge.acceptCalls).toHaveLength(1));
  });

  it("comes back when the reply is stopped", async () => {
    const { user } = await renderApp(asks(writes("w1", 1)), stalls("Writing more"));

    await send(user, "write the synth");
    await acceptWaits();
    await user.click(screen.getByRole("button", { name: "Stop" }));

    await screen.findByText("You stopped this reply.");
    await acceptIsLive();
  });

  it("comes back when Claude is cut off at the cap", async () => {
    const untilTheCap = Array.from({ length: MAX_TOOL_CALLS }, (_, i) => asks(writes(`w${i}`, i + 1)));
    const { user } = await renderApp(...untilTheCap);

    await send(user, "make me a track");

    await screen.findByRole("button", { name: "Carry on" });
    await acceptIsLive();
  });

  it("leaves Reject, hearing and the shortcut line's other keys working", async () => {
    const rest = held();
    const { bridge, user } = await renderApp(asks(writes("w1", 1)), heldThen(rest.until, says("Done.")));

    await send(user, "write the synth");
    await acceptWaits();
    unfold(screen.getByRole("group", { name: "Proposed change" }));
    expect(screen.queryByText(/Enter accepts/)).toBeNull();
    expect(screen.getByText(/Esc rejects/)).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Original" }));
    await waitFor(() => expect(screen.getByRole("button", { name: "Original" }).getAttribute("aria-pressed")).toBe("true"));

    await user.click(screen.getByRole("button", { name: "Reject" }));
    await waitFor(() => expect(bridge.rejectCalls).toBe(1));
    await act(async () => rest.release());
    await screen.findByText("Done.");
  });

  it("leaves the variation picker working", async () => {
    const rest = held();
    const twoTakes = asks(writes("w1", 1, "Busy"), writes("w2", 1, "Calm"));
    const { bridge, user } = await renderApp(twoTakes, heldThen(rest.until, says("Done.")));

    await send(user, "write the synth two ways");
    await acceptWaits("Writing… 2 variations so far");
    await user.click(screen.getByRole("tab", { name: "2 Calm" }));
    await waitFor(() => expect(bridge.pickCalls).toEqual([{ trackId: null, index: 1 }]));

    await act(async () => rest.release());
    await screen.findByText("Done.");
  });
});
