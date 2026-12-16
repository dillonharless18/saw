import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ModelEvent, ToolCall } from "../model/provider";
import { NO_TOKENS, NOTHING_SPENT, spentAfter, type CallUsage, type TokenUse } from "../model/usage";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { createScriptedProvider, turn, type Script } from "../testing/scriptedProvider";
import { spentSummary } from "./spentWords";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const onOpus = (some: Partial<TokenUse>, model = "claude-opus-5-5"): CallUsage => ({ model, tokens: { ...NO_TOKENS, ...some } });

const COLD = onOpus({ input: 12, cacheWritten1h: 45_000, output: 300 });
const WARM = onOpus({ input: 40, cacheWritten1h: 500, cacheRead: 45_000, output: 900 });
const DECLINED = onOpus({ input: 12, cacheWritten1h: 45_500, output: 30 });
const FALLBACK = onOpus({ input: 15, cacheWritten1h: 45_500, output: 400 }, "claude-opus-5");
const FIVE_MINUTE = onOpus({ cacheWritten5m: 2_000, output: 10 });

const lookAround: ToolCall = { id: "r1", name: "read_region", input: { start_bar: 1, end_bar: 1, tracks: [] } };

const spending = (text: string, calls: CallUsage[], toolCalls: ToolCall[] = []): ModelEvent[] => [
  { type: "turn", turn: turn(text, toolCalls.length > 0 ? "tools" : "end", toolCalls, calls) },
];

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

const chatLine = () => screen.queryByRole("group", { name: "What this chat cost" });

const summed = (...calls: CallUsage[]) => spentAfter(NOTHING_SPENT, calls);

describe("the line under the chat that says what it cost", () => {
  it("is not there before Claude has been asked anything", async () => {
    await renderApp();
    expect(chatLine()).toBeNull();
  });

  it("adds up every call of a tool loop and a fallback, priced at each model's rates", async () => {
    const { user } = await renderApp(spending("", [COLD], [lookAround]), spending("Bar 1 is empty.", [WARM, DECLINED, FALLBACK]));

    await send(user, "what is in bar 1?");
    await screen.findByText("Bar 1 is empty.");

    await waitFor(() => expect(chatLine()?.querySelector("summary")?.textContent).toBe(spentSummary("This chat", summed(COLD, WARM, DECLINED, FALLBACK))));
  });

  it("shows cache written at each lifetime and cache read in its detail", async () => {
    const { user } = await renderApp(spending("Done.", [COLD, WARM, FIVE_MINUTE]));

    await send(user, "go");
    await screen.findByText("Done.");
    const line = await waitFor(() => chatLine()!);
    await user.click(within(line).getByText(/^This chat:/));

    const row = (name: string) => within(line).getByText(name).nextElementSibling?.textContent;
    expect(row("Cache written, 5 minutes")).toBe("2,000");
    expect(row("Cache written, 1 hour")).toBe("45,500");
    expect(row("Cache read")).toBe("45,000");
  });

  it("starts again when the chat is cleared", async () => {
    const { user } = await renderApp(spending("Done.", [COLD]));

    await send(user, "go");
    await screen.findByText("Done.");
    await waitFor(() => expect(chatLine()).not.toBeNull());
    await user.click(screen.getByRole("button", { name: "Clear chat" }));
    await user.click(within(screen.getByRole("alertdialog", { name: "Clear chat" })).getByRole("button", { name: "Clear" }));

    expect(chatLine()).toBeNull();
  });
});

describe("the session's total in Settings", () => {
  const settingsTotal = async (bridge: ReturnType<typeof createFakeBridge>, user: ReturnType<typeof userEvent.setup>) => {
    act(() => bridge.chooseSettingsFromMenu());
    const window = await screen.findByRole("dialog", { name: "Settings" });
    await user.click(within(window).getByRole("tab", { name: "Claude" }));
    return within(window).getByRole("group", { name: "What Claude cost this session" });
  };

  it("says nothing has been spent before Claude is asked", async () => {
    const { bridge, user } = await renderApp();

    const total = await settingsTotal(bridge, user);

    expect(total.querySelector("summary")?.textContent).toBe(spentSummary("This session", NOTHING_SPENT));
  });

  it("matches the sum of every call, and keeps counting across a cleared chat", async () => {
    const { bridge, user } = await renderApp(spending("Done.", [COLD]), spending("Again.", [WARM, DECLINED, FALLBACK]));

    await send(user, "go");
    await screen.findByText("Done.");
    await user.click(screen.getByRole("button", { name: "Clear chat" }));
    await user.click(within(screen.getByRole("alertdialog", { name: "Clear chat" })).getByRole("button", { name: "Clear" }));
    await send(user, "again");
    await screen.findByText("Again.");

    const total = await settingsTotal(bridge, user);
    expect(total.querySelector("summary")?.textContent).toBe(spentSummary("This session", summed(COLD, WARM, DECLINED, FALLBACK)));
  });
});
