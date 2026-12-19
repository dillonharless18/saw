import { cleanup } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ToolCall } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, offeredTool, says } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const checkMix = (input: unknown): ToolCall => ({ id: "m1", name: "check_mix", input });

async function renderApp(scripts: Parameters<typeof createScriptedProvider>) {
  const bridge = createFakeBridge(project);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

const toolResult = (provider: ReturnType<typeof createScriptedProvider>) => {
  const told = provider.requests[1].messages.at(-1);
  return told && "results" in told ? String(told.results[0].content) : "";
};

describe("Claude checking the mix", () => {
  it("asks SAW to measure the bars against the target and gets the findings with their numbers", async () => {
    const { bridge, provider, user } = await renderApp([asks(checkMix({ start_bar: 1, end_bar: 4, target: "streaming" })), says("The bass and kick fight around 63 Hz.")]);

    await askClaude(user, "does my low end sound muddy?", "The bass and kick fight around 63 Hz.");

    expect(bridge.checkMixCalls).toEqual([{ startBar: 1, endBar: 4, target: "streaming" }]);
    expect(toolResult(provider)).toContain("Masking around 63 Hz");
    expect(bridge.writeCalls).toHaveLength(0);
  });

  it("refuses a target it doesn't know without measuring anything", async () => {
    const { bridge, provider, user } = await renderApp([asks(checkMix({ start_bar: 0, end_bar: 0, target: "loud" })), says("Let me pick a target.")]);

    await askClaude(user, "is it loud enough?", "Let me pick a target.");

    expect(bridge.checkMixCalls).toEqual([]);
    expect(toolResult(provider)).toContain("target must be one of: streaming, broadcast, k20, k14, k12");
  });

  it("is offered to Claude, not strict, since it changes nothing", async () => {
    const { provider, user } = await renderApp([says("Hi.")]);

    await askClaude(user, "hello", "Hi.");

    expect(offeredTool(provider.requests[0], "check_mix")).toMatchObject({ strict: false });
  });

  it("tells Claude masking is measured in mono, that a finding says when panning keeps the pair apart, and what to say then", async () => {
    const { provider, user } = await renderApp([says("Hi.")]);

    await askClaude(user, "hello", "Hi.");

    const { description } = offeredTool(provider.requests[0], "check_mix");
    expect(description).toContain("masking is measured in mono; a finding says when panning keeps the pair apart");
    expect(description).toContain("give the clash, then the note");
    expect(description).toContain("EQ or the arrangement if the song must work in mono");
    expect(description).not.toContain("panning is not taken into account");
  });
});
