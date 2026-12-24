import type Anthropic from "@anthropic-ai/sdk";
import { cleanup } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import { paramsOf } from "../model/claudeProvider";
import { CLAUDE_PROFILE } from "../model/providerProfile";
import { requestsOfAChat } from "../testing/firstChat";
import { fixedTextPartsOf, overBudget, sizesByPart, type FixedTextBudget } from "../testing/fixedTextSizes";
import { project, useFixedRollSize } from "../testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BUDGET: FixedTextBudget = {
  total: 170_446,
  perTool: 8_500,
  ownCaps: { set_view: 15_600, change_track: 12_000 },
};

const A_THOUSAND_MORE = "x".repeat(1_000);

type Sent = ReturnType<typeof paramsOf>;
type SentTool = NonNullable<Sent["tools"]>[number];

interface Built {
  readonly system: Extract<Sent["system"], readonly unknown[]>;
  readonly tools: readonly SentTool[];
}

const isOwnTool = (tool: SentTool): tool is Anthropic.Beta.BetaTool => !("type" in tool) || tool.type === "custom" || tool.type === undefined;

async function firstRequestSent(): Promise<Built> {
  const { provider } = await requestsOfAChat({ project, kept: [], question: "write me some drums" });
  const { system, tools = [] } = paramsOf(provider.requests[0], CLAUDE_PROFILE);
  if (!Array.isArray(system)) throw new Error("the system prompt is sent as blocks, one with the fixed text's cache breakpoint");
  return { system, tools };
}

const withLongerPrompt = (built: Built): Built => ({
  ...built,
  system: built.system.map((block, at) => (at === 0 ? { ...block, text: block.text + A_THOUSAND_MORE } : block)),
});

const withLongerTool = (built: Built, name: string): Built => ({
  ...built,
  tools: built.tools.map((tool) => (isOwnTool(tool) && tool.name === name ? { ...tool, description: `${tool.description ?? ""}${A_THOUSAND_MORE}` } : tool)),
});

const overOf = (built: Built) => overBudget(fixedTextPartsOf(built), BUDGET);

describe("what SAW sends with every request", () => {
  it("is within its budget: the cached system prompt and every tool that is not deferred, in characters", async () => {
    const parts = fixedTextPartsOf(await firstRequestSent());

    expect(overBudget(parts, BUDGET), `Over budget. Sizes by part, largest first:\n${sizesByPart(parts)}`).toEqual([]);
  });

  it("is over budget with a thousand characters more in the system prompt", async () => {
    expect(overOf(withLongerPrompt(await firstRequestSent()))).not.toEqual([]);
  });

  it("is over budget with a thousand characters more in any one tool, the total catching what a cap may not", async () => {
    const built = await firstRequestSent();
    const ownTools = built.tools.filter(isOwnTool);
    const withinBudget = ownTools.filter((tool) => overOf(withLongerTool(built, tool.name)).length === 0);

    expect(ownTools.length).toBeGreaterThan(30);

    expect(withinBudget.map((tool) => tool.name)).toEqual([]);
  });
});
