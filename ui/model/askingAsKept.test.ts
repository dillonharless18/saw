import { describe, expect, it } from "vitest";

import { summaryOf } from "../chat/summariseEarlier";
import { SUMMARY_SYSTEM } from "../chat/restoredHistory";
import { claudeAskingAsKept } from "./askingAsKept";
import { BRAIN_AS_BUILT, profileOf, smallJobsProfileOf, type Brain } from "./brain";
import type { ClaudeProviderOptions } from "./claudeProvider";
import { TEXT_REPLY } from "./fixtures/claudeStreams";
import { oneTurnOf } from "./oneTurn";
import { ModelError, type ModelEvent, type ModelRequest } from "./provider";
import { STRESS_SYSTEM, stressRequest } from "./wordStress/claude";

const CLAUDES_REQUEST_BEFORE_PROFILES =
  '{"model":"claude-opus-5-5","max_tokens":64000,"fallbacks":"default","thinking":{"type":"adaptive"},"output_config":{"effort":"medium"},' +
  '"cache_control":{"type":"ephemeral","ttl":"1h"},"system":"You read music.","tools":[],"messages":[{"role":"user","content":"what is in bar 1?"}],"stream":true}';

const WORD_STRESS_LOOKUP =
  '{"model":"claude-opus-5-5","max_tokens":64000,"fallbacks":"default","thinking":{"type":"adaptive"},"output_config":{"effort":"medium"},' +
  `"system":${JSON.stringify(STRESS_SYSTEM)},"tools":[],"messages":[{"role":"user","content":"Language: English.\\nWords: [\\"glimmerous\\"]"}],"stream":true}`;

const SUMMARY_OF_THE_EARLIER_CHAT =
  '{"model":"claude-opus-5-5","max_tokens":64000,"fallbacks":"default","thinking":{"type":"adaptive"},"output_config":{"effort":"medium"},' +
  `"system":${JSON.stringify(SUMMARY_SYSTEM)},"tools":[],` +
  '"messages":[{"role":"user","content":"<conversation>\\nUser: Write a waltz.\\n</conversation>\\n\\nSummarise this conversation."}],"stream":true}';

const REQUEST: ModelRequest = { system: "You read music.", tools: [], messages: [{ role: "user", text: "what is in bar 1?" }] };

interface Sent {
  rawBody: string;
  body: Record<string, unknown>;
  beta: string | null;
}

const recordingInto =
  (sent: Sent[]): ClaudeProviderOptions["fetch"] =>
  async (_url, init) => {
    const headers = new Headers(Object.fromEntries(init?.headers as Iterable<[string, string]>));
    sent.push({ rawBody: String(init?.body), body: JSON.parse(String(init?.body)), beta: headers.get("anthropic-beta") });
    return new Response(TEXT_REPLY, { status: 200, headers: { "content-type": "text/event-stream" } });
  };

function askingWith(kept: { brain(): Promise<Brain> }) {
  const sent: Sent[] = [];
  const createProvider = claudeAskingAsKept(kept, recordingInto(sent));
  return { provider: createProvider("sk-test", profileOf), sent };
}

const keeping = (brain: Brain) => ({ brain: async () => brain });

async function ask(events: AsyncIterable<ModelEvent>) {
  for await (const _ of events);
}

describe("asking with the model and effort kept in Settings", () => {
  it("sends today's request byte for byte with nothing chosen", async () => {
    const { provider, sent } = askingWith(keeping(BRAIN_AS_BUILT));
    await ask(provider.streamTurn(REQUEST));

    expect(sent[0].rawBody).toBe(CLAUDES_REQUEST_BEFORE_PROFILES);
    expect(sent[0].beta).toBe("server-side-fallback-2026-07-01");
  });

  it("changes only the model and effort the request carries", async () => {
    const { provider, sent } = askingWith(keeping({ provider: "anthropic", model: "claude-sonnet-5-5", effort: "high" }));
    await ask(provider.streamTurn(REQUEST));

    expect(sent[0].body).toEqual({ ...JSON.parse(CLAUDES_REQUEST_BEFORE_PROFILES), model: "claude-sonnet-5-5", output_config: { effort: "high" } });
    expect(sent[0].beta).toBe("server-side-fallback-2026-07-01");
  });

  it("asks Haiku 5.5 without the fallback it does not have", async () => {
    const { provider, sent } = askingWith(keeping({ provider: "anthropic", model: "claude-haiku-5-5", effort: "low" }));
    await ask(provider.streamTurn(REQUEST));

    const { fallbacks: _, ...withoutFallbacks } = JSON.parse(CLAUDES_REQUEST_BEFORE_PROFILES);
    expect(sent[0].body).toEqual({ ...withoutFallbacks, model: "claude-haiku-5-5", output_config: { effort: "low" } });
    expect(sent[0].beta).toBeNull();
  });

  it("reads the setting again for each call, so a change is heard by the next ask", async () => {
    let kept: Brain = BRAIN_AS_BUILT;
    const { provider, sent } = askingWith({ brain: async () => kept });

    await ask(provider.streamTurn(REQUEST));
    kept = { provider: "anthropic", model: "claude-haiku-5-5", effort: "medium" };
    await ask(provider.streamTurn(REQUEST));

    expect(sent.map(({ body }) => body.model)).toEqual(["claude-opus-5-5", "claude-haiku-5-5"]);
  });

  it("says SAW could not read the setting, and asks no model, when the read fails", async () => {
    const { provider, sent } = askingWith({ brain: () => Promise.reject(new Error("disk unreadable")) });

    const asking = ask(provider.streamTurn(REQUEST));

    await expect(asking).rejects.toThrow(ModelError);
    await expect(asking).rejects.toThrow("SAW could not read which Claude model to ask, in Settings ▸ Claude: disk unreadable");
    expect(sent).toEqual([]);
  });
});

describe("asking small one-off jobs, which nothing asks again", () => {
  function askingSmallJobs() {
    const sent: Sent[] = [];
    const provider = claudeAskingAsKept(keeping(BRAIN_AS_BUILT), recordingInto(sent))("sk-test", smallJobsProfileOf);
    return { provider, sent };
  }

  it("looks up a word's stress with no prompt cache to write", async () => {
    const { provider, sent } = askingSmallJobs();
    await oneTurnOf(provider, stressRequest(["glimmerous"], "en"), () => {});

    expect(sent[0].rawBody).toBe(WORD_STRESS_LOOKUP);
    expect(sent[0].beta).toBe("server-side-fallback-2026-07-01");
  });

  it("summarises the earlier chat with no prompt cache to write", async () => {
    const { provider, sent } = askingSmallJobs();
    await summaryOf(provider, { before: null, older: [{ from: "user", text: "Write a waltz." }], covers: 1 }, () => {});

    expect(sent[0].rawBody).toBe(SUMMARY_OF_THE_EARLIER_CHAT);
    expect(sent[0].beta).toBe("server-side-fallback-2026-07-01");
  });
});
