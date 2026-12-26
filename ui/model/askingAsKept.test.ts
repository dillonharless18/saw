import { describe, expect, it } from "vitest";

import { summaryOf } from "../chat/summariseEarlier";
import { SUMMARY_SYSTEM } from "../chat/restoredHistory";
import { chatProfile, claudeAskingAsKept, smallJobsProfile, type KeptAsking } from "./askingAsKept";
import { BRAIN_AS_BUILT, type Brain } from "./brain";
import type { ClaudeProviderOptions } from "./claudeProvider";
import { HAIKU_REPLY, TEXT_REPLY } from "./fixtures/handWrittenClaudeStreams";
import { oneTurnOf } from "./oneTurn";
import { ModelError, type ModelEvent, type ModelProvider, type ModelRequest } from "./provider";
import { costOf } from "./usage";
import { STRESS_SYSTEM, stressRequest } from "./wordStress/claude";

const OPUS_5_5_REQUEST_BEFORE_5_6 =
  '{"model":"claude-opus-5-5","max_tokens":64000,"fallbacks":"default","thinking":{"type":"adaptive"},"output_config":{"effort":"medium"},' +
  '"cache_control":{"type":"ephemeral","ttl":"1h"},"system":[{"type":"text","text":"You read music.","cache_control":{"type":"ephemeral","ttl":"1h"}}],"tools":[],"messages":[{"role":"user","content":"what is in bar 1?"}],"stream":true}';

const CLAUDES_REQUEST = OPUS_5_5_REQUEST_BEFORE_5_6.replace("claude-opus-5-5", "claude-opus-5-6");

const OPUS_AT_MEDIUM_UNCACHED = '{"model":"claude-opus-5-6","max_tokens":64000,"fallbacks":"default","thinking":{"type":"adaptive"},"output_config":{"effort":"medium"},';

const HAIKU_AT_LOW_UNCACHED = '{"model":"claude-haiku-5-5","max_tokens":64000,"thinking":{"type":"adaptive"},"output_config":{"effort":"low"},';

const STRESS_LOOKUP_BODY = `"system":${JSON.stringify(STRESS_SYSTEM)},"tools":[],"messages":[{"role":"user","content":"Language: English.\\nWords: [\\"glimmerous\\"]"}],"stream":true}`;

const SUMMARY_BODY =
  `"system":${JSON.stringify(SUMMARY_SYSTEM)},"tools":[],` +
  '"messages":[{"role":"user","content":"<conversation>\\nUser: Write a waltz.\\n</conversation>\\n\\nSummarise this conversation."}],"stream":true}';

const REQUEST: ModelRequest = { system: "You read music.", tools: [], messages: [{ role: "user", text: "what is in bar 1?" }] };

interface Sent {
  rawBody: string;
  body: Record<string, unknown>;
  beta: string | null;
}

const recordingInto =
  (sent: Sent[], reply = TEXT_REPLY): ClaudeProviderOptions["fetch"] =>
  async (_url, init) => {
    const headers = new Headers(Object.fromEntries(init?.headers as Iterable<[string, string]>));
    sent.push({ rawBody: String(init?.body), body: JSON.parse(String(init?.body)), beta: headers.get("anthropic-beta") });
    return new Response(reply, { status: 200, headers: { "content-type": "text/event-stream" } });
  };

function askingWith(kept: KeptAsking) {
  const sent: Sent[] = [];
  const createProvider = claudeAskingAsKept(kept, recordingInto(sent));
  return { provider: createProvider("sk-test", chatProfile), sent };
}

const keeping = (brain: Brain, smallJobsCheaper = true): KeptAsking => ({ brain: async () => brain, smallJobsCheaper: async () => smallJobsCheaper });

async function ask(events: AsyncIterable<ModelEvent>) {
  for await (const _ of events);
}

describe("asking with the model and effort kept in Settings", () => {
  it("asks Opus 5.6 at effort medium with nothing chosen, the request otherwise as before", async () => {
    const { provider, sent } = askingWith(keeping(BRAIN_AS_BUILT));
    await ask(provider.streamTurn(REQUEST));

    expect(sent[0].rawBody).toBe(CLAUDES_REQUEST);
    expect(sent[0].beta).toBe("server-side-fallback-2026-07-01");
  });

  it("sends Opus 5.5's request byte for byte as it was before Opus 5.6, with Opus 5.5 kept", async () => {
    const { provider, sent } = askingWith(keeping({ provider: "anthropic", model: "claude-opus-5-5", effort: "medium" }));
    await ask(provider.streamTurn(REQUEST));

    expect(sent[0].rawBody).toBe(OPUS_5_5_REQUEST_BEFORE_5_6);
    expect(sent[0].beta).toBe("server-side-fallback-2026-07-01");
  });

  it.each(["claude-opus-5-6", "claude-sonnet-5-6"] as const)("asks %s with the refusal fallback and its beta", async (model) => {
    const { provider, sent } = askingWith(keeping({ provider: "anthropic", model, effort: "medium" }));
    await ask(provider.streamTurn(REQUEST));

    expect(sent[0].body).toEqual({ ...JSON.parse(CLAUDES_REQUEST), model });
    expect(sent[0].beta).toBe("server-side-fallback-2026-07-01");
  });

  it("changes only the model and effort the request carries", async () => {
    const { provider, sent } = askingWith(keeping({ provider: "anthropic", model: "claude-sonnet-5-5", effort: "high" }));
    await ask(provider.streamTurn(REQUEST));

    expect(sent[0].body).toEqual({ ...JSON.parse(CLAUDES_REQUEST), model: "claude-sonnet-5-5", output_config: { effort: "high" } });
    expect(sent[0].beta).toBe("server-side-fallback-2026-07-01");
  });

  it("asks Haiku 5.5 without the fallback it does not have", async () => {
    const { provider, sent } = askingWith(keeping({ provider: "anthropic", model: "claude-haiku-5-5", effort: "low" }));
    await ask(provider.streamTurn(REQUEST));

    const { fallbacks: _, ...withoutFallbacks } = JSON.parse(CLAUDES_REQUEST);
    expect(sent[0].body).toEqual({ ...withoutFallbacks, model: "claude-haiku-5-5", output_config: { effort: "low" } });
    expect(sent[0].beta).toBeNull();
  });

  it("reads the setting again for each call, so a change is heard by the next ask", async () => {
    let kept: Brain = BRAIN_AS_BUILT;
    const { provider, sent } = askingWith({ brain: async () => kept, smallJobsCheaper: async () => true });

    await ask(provider.streamTurn(REQUEST));
    kept = { provider: "anthropic", model: "claude-haiku-5-5", effort: "medium" };
    await ask(provider.streamTurn(REQUEST));

    expect(sent.map(({ body }) => body.model)).toEqual(["claude-opus-5-6", "claude-haiku-5-5"]);
  });

  it("says SAW could not read the setting, and asks no model, when the read fails", async () => {
    const { provider, sent } = askingWith({ brain: () => Promise.reject(new Error("disk unreadable")), smallJobsCheaper: async () => true });

    const asking = ask(provider.streamTurn(REQUEST));

    await expect(asking).rejects.toThrow(ModelError);
    await expect(asking).rejects.toThrow("SAW could not read which Claude model to ask, in Settings ▸ Claude: disk unreadable");
    expect(sent).toEqual([]);
  });

  it("asks the chat's own question even when the small jobs' switch cannot be read", async () => {
    const { provider, sent } = askingWith({ brain: async () => BRAIN_AS_BUILT, smallJobsCheaper: () => Promise.reject(new Error("disk unreadable")) });
    await ask(provider.streamTurn(REQUEST));

    expect(sent[0].rawBody).toBe(CLAUDES_REQUEST);
  });
});

describe("asking small one-off jobs, which nothing asks again", () => {
  function askingSmallJobs(kept: KeptAsking, reply = TEXT_REPLY) {
    const sent: Sent[] = [];
    const provider = claudeAskingAsKept(kept, recordingInto(sent, reply))("sk-test", smallJobsProfile);
    return { provider, sent };
  }

  const lookUpStress = (provider: ModelProvider) => oneTurnOf(provider, stressRequest(["glimmerous"], "en"), () => {});
  const summarise = (provider: ModelProvider) => summaryOf(provider, { before: null, older: [{ from: "user", text: "Write a waltz." }], covers: 1 }, () => {});

  describe.each([
    ["looks up a word's stress", lookUpStress, STRESS_LOOKUP_BODY],
    ["summarises the earlier chat", summarise, SUMMARY_BODY],
  ] as const)("%s", (_, job, body) => {
    it("on Haiku 5.5 at effort low, with no cache mark and no fallbacks, with the switch on", async () => {
      const { provider, sent } = askingSmallJobs(keeping({ provider: "anthropic", model: "claude-sonnet-5-5", effort: "high" }));
      await job(provider);

      expect(sent[0].rawBody).toBe(HAIKU_AT_LOW_UNCACHED + body);
      expect(sent[0].beta).toBeNull();
    });

    it("on the brain's own model and effort, with no cache mark, with the switch off", async () => {
      const { provider, sent } = askingSmallJobs(keeping(BRAIN_AS_BUILT, false));
      await job(provider);

      expect(sent[0].rawBody).toBe(OPUS_AT_MEDIUM_UNCACHED + body);
      expect(sent[0].beta).toBe("server-side-fallback-2026-07-01");
    });
  });

  it("reads the switch again for each job, so a change is heard by the next one", async () => {
    let cheaper = true;
    const { provider, sent } = askingSmallJobs({ brain: async () => BRAIN_AS_BUILT, smallJobsCheaper: async () => cheaper });

    await lookUpStress(provider);
    cheaper = false;
    await lookUpStress(provider);

    expect(sent.map(({ body }) => body.model)).toEqual(["claude-haiku-5-5", "claude-opus-5-6"]);
  });

  it("says SAW could not read the switch, and asks no model, when the read fails", async () => {
    const { provider, sent } = askingSmallJobs({ brain: async () => BRAIN_AS_BUILT, smallJobsCheaper: () => Promise.reject(new Error("disk unreadable")) });

    const asking = lookUpStress(provider);

    await expect(asking).rejects.toThrow("SAW could not read whether small jobs use a cheaper model, in Settings ▸ Claude: disk unreadable");
    expect(sent).toEqual([]);
  });

  it("counts a helper's call at Haiku 5.5's prices", async () => {
    const { provider, sent } = askingSmallJobs(keeping(BRAIN_AS_BUILT), HAIKU_REPLY);
    const turn = await lookUpStress(provider);

    expect(sent[0].body.model).toBe("claude-haiku-5-5");

    const [call, ...others] = turn?.usage ?? [];
    expect(others).toEqual([]);
    expect(call.model).toBe("claude-haiku-5-5");
    expect(costOf(call)).toBeCloseTo(costOf({ ...call, model: "claude-opus-5-5" })! / 40);
  });
});
