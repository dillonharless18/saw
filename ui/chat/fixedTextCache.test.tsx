import { cleanup, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { Preference, ProjectView } from "../bridge";
import { paramsOf } from "../model/claudeProvider";
import type { ModelRequest } from "../model/provider";
import { CLAUDE_PROFILE } from "../model/providerProfile";
import { createFakeBridge, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { createScriptedProvider, says, type Script } from "../testing/scriptedProvider";
import { SYSTEM_PROMPT, systemFor } from "./systemPrompt";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SWUNG: Preference = { text: "Likes swung drums", added: "2026-12-14" };
const DARK: Preference = { text: "Prefers minor keys", added: "2026-12-20" };

const ANOTHER_PROJECT: ProjectView = { ...project, tempoBpm: 92, tracks: [track(1, "Synth"), track(2, "Bass")] };

interface FirstChat {
  project: ProjectView;
  kept: readonly Preference[];
  question: string;
}

async function requestsOfAChat({ project: opened, kept, question }: FirstChat, ...scripts: Script[]) {
  const provider = createScriptedProvider(says("Sure."), ...scripts);
  const bridge = createFakeBridge(opened);
  bridge.remembering = true;
  bridge.preferencesKept = [...kept];
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  const user = userEvent.setup();
  await user.click(screen.getByLabelText("Ask Claude"));
  await user.keyboard(`${question}{Enter}`);
  await screen.findByText("Sure.");
  return { provider, user };
}

const builtFor = (request: ModelRequest) => paramsOf(request, CLAUDE_PROFILE);

type SystemBlock = { type: "text"; text: string; cache_control?: unknown };

const systemBlocksOf = (request: ModelRequest) => builtFor(request).system as SystemBlock[];

const upToTheFixedTextsBreakpoint = (request: ModelRequest) => {
  const built = builtFor(request);
  const blocks = built.system as SystemBlock[];
  const breakpoint = blocks.findIndex((block) => block.cache_control !== undefined);
  expect(breakpoint, "the system prompt carries a breakpoint").toBeGreaterThanOrEqual(0);
  return JSON.stringify({ tools: built.tools, system: blocks.slice(0, breakpoint + 1) });
};

describe("the fixed text's own cache breakpoint", () => {
  it("makes two chats' first requests, in different projects with different messages and preferences, the same up to it", async () => {
    const first = await requestsOfAChat({ project, kept: [SWUNG], question: "write me some drums" });
    const firstRequest = first.provider.requests[0];
    cleanup();
    const second = await requestsOfAChat({ project: ANOTHER_PROJECT, kept: [SWUNG, DARK], question: "a bass line please" });
    const secondRequest = second.provider.requests[0];

    expect(upToTheFixedTextsBreakpoint(secondRequest)).toBe(upToTheFixedTextsBreakpoint(firstRequest));
    expect(systemBlocksOf(firstRequest)[0]).toEqual({ type: "text", text: SYSTEM_PROMPT, cache_control: { type: "ephemeral", ttl: "1h" } });
    expect(systemBlocksOf(secondRequest)[1]).not.toEqual(systemBlocksOf(firstRequest)[1]);
    expect(builtFor(secondRequest).messages).not.toEqual(builtFor(firstRequest).messages);
  });

  it("sends the system prompt's words, joined up, as systemFor writes them", async () => {
    const { provider } = await requestsOfAChat({ project, kept: [SWUNG], question: "write me some drums" });
    const sent = systemBlocksOf(provider.requests[0]);

    expect(sent.map((block) => block.text).join("")).toBe(systemFor({ now: "on", kept: [SWUNG] }));
  });

  it("leaves the conversation's breakpoint to follow the last message as a chat goes on", async () => {
    const { provider, user } = await requestsOfAChat({ project, kept: [SWUNG], question: "write me some drums" }, says("Done."));
    await user.keyboard("and a bass{Enter}");
    await screen.findByText("Done.");
    const [earlier, later] = provider.requests.map(builtFor);

    expect(later.messages.slice(0, earlier.messages.length)).toEqual(earlier.messages);
    expect(later.messages.length).toBeGreaterThan(earlier.messages.length);
    expect(later.cache_control).toEqual({ type: "ephemeral", ttl: "1h" });
    expect(later.system).toEqual(earlier.system);
  });
});
