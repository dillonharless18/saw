// Server-sent event streams in the Messages API's wire format, replayed
// through the SDK's `fetch` option so tests never call the API.
//
// HAND-WRITTEN from the documented wire format, not recorded from the API.
// Replace with real recordings once the app has been run against the API.

type Json = Record<string, unknown>;

function sse(events: Json[]): string {
  return events.map((e) => `event: ${e.type}\ndata: ${JSON.stringify(e)}\n\n`).join("");
}

const STARTING_USAGE: Json = {
  input_tokens: 12,
  cache_creation_input_tokens: 45_000,
  cache_read_input_tokens: 0,
  cache_creation: { ephemeral_5m_input_tokens: 0, ephemeral_1h_input_tokens: 45_000 },
  output_tokens: 1,
};

const FINISHED_USAGE: Json = { output_tokens: 250 };

const WARM_USAGE: Json = {
  input_tokens: 30,
  cache_creation_input_tokens: 600,
  cache_read_input_tokens: 45_000,
  cache_creation: { ephemeral_5m_input_tokens: 0, ephemeral_1h_input_tokens: 600 },
  output_tokens: 1,
};

const TOOL_CALL_FINISHED_USAGE: Json = { output_tokens: 120 };

const DECLINED_ATTEMPT: Json = {
  type: "message",
  model: "claude-opus-5-5",
  input_tokens: 12,
  cache_creation_input_tokens: 45_000,
  cache_read_input_tokens: 0,
  cache_creation: { ephemeral_5m_input_tokens: 0, ephemeral_1h_input_tokens: 45_000 },
  output_tokens: 40,
};

const FALLBACK_ATTEMPT: Json = {
  type: "fallback_message",
  model: "claude-opus-5",
  input_tokens: 15,
  cache_creation_input_tokens: 45_000,
  cache_read_input_tokens: 0,
  cache_creation: { ephemeral_5m_input_tokens: 0, ephemeral_1h_input_tokens: 45_000 },
  output_tokens: 60,
};

const FALLBACK_FINISHED_USAGE: Json = {
  input_tokens: 15,
  cache_creation_input_tokens: 45_000,
  cache_read_input_tokens: 0,
  output_tokens: 60,
  iterations: [DECLINED_ATTEMPT, FALLBACK_ATTEMPT],
};

const UNSPLIT_WRITE_USAGE: Json = { input_tokens: 12, cache_creation_input_tokens: 900, cache_read_input_tokens: 0, output_tokens: 1 };

const FIVE_MINUTE_WRITE_USAGE: Json = {
  input_tokens: 12,
  cache_creation_input_tokens: 900,
  cache_read_input_tokens: 0,
  cache_creation: { ephemeral_5m_input_tokens: 300, ephemeral_1h_input_tokens: 600 },
  output_tokens: 1,
};

function messageStart(model: string, usage: Json = STARTING_USAGE): Json {
  return {
    type: "message_start",
    message: {
      id: "msg_fixture",
      type: "message",
      role: "assistant",
      model,
      content: [],
      stop_reason: null,
      stop_sequence: null,
      usage,
    },
  };
}

function messageEnd(stopReason: string, usage: Json = FINISHED_USAGE, stopDetails: Json = {}): Json[] {
  return [
    { type: "message_delta", delta: { stop_reason: stopReason, stop_sequence: null, ...stopDetails }, usage },
    { type: "message_stop" },
  ];
}

function textBlock(index: number, ...pieces: string[]): Json[] {
  return [
    { type: "content_block_start", index, content_block: { type: "text", text: "" } },
    ...pieces.map((text) => ({ type: "content_block_delta", index, delta: { type: "text_delta", text } })),
    { type: "content_block_stop", index },
  ];
}

const thinkingBlock: Json[] = [
  { type: "content_block_start", index: 0, content_block: { type: "thinking", thinking: "", signature: "" } },
  { type: "content_block_delta", index: 0, delta: { type: "signature_delta", signature: "sig-fixture" } },
  { type: "content_block_stop", index: 0 },
];

/** Thinks, then answers in three pieces. */
export const TEXT_REPLY = sse([
  messageStart("claude-opus-5-5"),
  ...thinkingBlock,
  ...textBlock(1, "Bar 1 holds ", "a C major ", "arpeggio."),
  ...messageEnd("end_turn"),
]);

/** Thinks, says a word, then calls `read_region` with its input split across deltas. */
export const TOOL_CALL = sse([
  messageStart("claude-opus-5-5", WARM_USAGE),
  ...thinkingBlock,
  ...textBlock(1, "Let me look."),
  {
    type: "content_block_start",
    index: 2,
    content_block: { type: "tool_use", id: "toolu_fixture", name: "read_region", input: {} },
  },
  { type: "content_block_delta", index: 2, delta: { type: "input_json_delta", partial_json: '{"start_bar": 1, "end' } },
  { type: "content_block_delta", index: 2, delta: { type: "input_json_delta", partial_json: '_bar": 2}' } },
  { type: "content_block_stop", index: 2 },
  ...messageEnd("tool_use", TOOL_CALL_FINISHED_USAGE),
]);

export const HAIKU_REPLY = sse([messageStart("claude-haiku-5-5"), ...textBlock(0, "Done."), ...messageEnd("end_turn")]);

/** Declines before writing anything. */
export const REFUSAL = sse([messageStart("claude-opus-5-5"), ...messageEnd("refusal")]);

/** Starts answering, declines, and a fallback model answers instead. */
export const FALLBACK_REPLY = sse([
  messageStart("claude-opus-5-5"),
  ...textBlock(0, "Abandoned start"),
  {
    type: "content_block_start",
    index: 1,
    content_block: {
      type: "fallback",
      from: { model: "claude-opus-5-5" },
      to: { model: "claude-opus-5" },
      trigger: { type: "refusal", category: null },
    },
  },
  { type: "content_block_stop", index: 1 },
  ...textBlock(2, "The fallback's ", "answer."),
  ...messageEnd("end_turn", FALLBACK_FINISHED_USAGE),
]);

/** Runs out of output partway through an answer. */
export const CUT_OFF = sse([messageStart("claude-opus-5-5"), ...textBlock(0, "This goes on"), ...messageEnd("max_tokens")]);

/** A tool call whose input is not JSON at all. */
export const GARBLED_TOOL_INPUT = sse([
  messageStart("claude-opus-5-5", WARM_USAGE),
  ...textBlock(0, "Looking."),
  {
    type: "content_block_start",
    index: 1,
    content_block: { type: "tool_use", id: "toolu_garbled", name: "read_region", input: {} },
  },
  { type: "content_block_delta", index: 1, delta: { type: "input_json_delta", partial_json: '{"start_bar": ]]' } },
  { type: "content_block_stop", index: 1 },
  ...messageEnd("tool_use"),
]);

export const UNSPLIT_CACHE_WRITE = sse([messageStart("claude-opus-5-5", UNSPLIT_WRITE_USAGE), ...textBlock(0, "Done."), ...messageEnd("end_turn")]);

export const BOTH_CACHE_WRITES = sse([messageStart("claude-opus-5-5", FIVE_MINUTE_WRITE_USAGE), ...textBlock(0, "Done."), ...messageEnd("end_turn")]);

export const STARTED_ANSWERING = sse([messageStart("claude-opus-5-5"), { type: "content_block_start", index: 0, content_block: { type: "text", text: "" } }, { type: "content_block_delta", index: 0, delta: { type: "text_delta", text: "Bar 1 " } }]);

export const TOOL_CALL_THAT_FAILED_ITS_SCHEMA = sse([
  messageStart("claude-opus-5-6", WARM_USAGE),
  ...thinkingBlock,
  ...textBlock(1, "Writing it."),
  {
    type: "content_block_start",
    index: 2,
    content_block: { type: "tool_use", id: "toolu_unfitted", name: "read_region", input: {} },
  },
  { type: "content_block_delta", index: 2, delta: { type: "input_json_delta", partial_json: '{"start_bar": 1}' } },
  { type: "content_block_stop", index: 2 },
  ...messageEnd("schema_enforcement_failed"),
]);

export function fallingBack(asked: string, answered: string): string {
  const declined = { ...DECLINED_ATTEMPT, model: asked };
  const answering = { ...FALLBACK_ATTEMPT, model: answered };
  return sse([
    messageStart(asked),
    ...textBlock(0, "Abandoned start"),
    {
      type: "content_block_start",
      index: 1,
      content_block: { type: "fallback", from: { model: asked }, to: { model: answered }, trigger: { type: "refusal", category: "bio" } },
    },
    { type: "content_block_stop", index: 1 },
    ...textBlock(2, "The fallback's answer."),
    ...messageEnd("end_turn", { ...FALLBACK_FINISHED_USAGE, iterations: [declined, answering] }),
  ]);
}

const BOUND_TO_A_DIFFERENT_CONVERSATION =
  "messages.1.content.0: Invalid `signature` in `thinking` block. The block is bound to a different conversation. Remove the block, or set `thinking.block_binding.prefix_mismatch_behavior` to \"drop_block\".";

export const boundToADifferentConversation = () =>
  new Response(JSON.stringify({ type: "error", error: { type: "invalid_request_error", message: BOUND_TO_A_DIFFERENT_CONVERSATION } }), {
    status: 400,
    headers: { "content-type": "application/json" },
  });

const refusalDetails = (category: string | null): Json => ({ stop_details: { type: "refusal", category, explanation: null } });

const fallbackBlock = (index: number, from: string, to: string, category: string | null): Json[] => [
  { type: "content_block_start", index, content_block: { type: "fallback", from: { model: from }, to: { model: to }, trigger: { type: "refusal", category } } },
  { type: "content_block_stop", index },
];

const beforeAnyOutput = (attempt: Json): Json => ({ ...attempt, output_tokens: 0 });

export function refusedBeforeAnyOutput(category: string | null): string {
  return sse([messageStart("claude-opus-5-5"), ...messageEnd("refusal", { output_tokens: 0 }, refusalDetails(category))]);
}

export const REFUSED_BEFORE_ANY_OUTPUT_WITHOUT_DETAILS = sse([messageStart("claude-opus-5-5"), ...messageEnd("refusal", { output_tokens: 0 })]);

export function refusedOnTheStickyFallback(category: string | null): string {
  const sticky = { ...FALLBACK_ATTEMPT, output_tokens: 0 };
  return sse([messageStart("claude-opus-5"), ...messageEnd("refusal", { ...sticky, iterations: [sticky] }, refusalDetails(category))]);
}

export function handedOverWithoutIterations(category: string | null): string {
  return sse([
    messageStart("claude-opus-5"),
    ...fallbackBlock(0, "claude-opus-5-5", "claude-opus-5", category),
    ...messageEnd("refusal", { output_tokens: 0 }, refusalDetails(category)),
  ]);
}

export function fallingBackBeforeAnyOutput(category: string | null, answering: Json = FALLBACK_ATTEMPT): string {
  return fallingBackAfter([beforeAnyOutput(DECLINED_ATTEMPT)], category, answering);
}

export const fallingBackAfterAServerTool = (category: string | null) =>
  fallingBackAfter([DECLINED_ATTEMPT, beforeAnyOutput(DECLINED_ATTEMPT)], category, FALLBACK_ATTEMPT);

function fallingBackAfter(declined: Json[], category: string | null, answering: Json): string {
  return sse([
    messageStart("claude-opus-5"),
    ...fallbackBlock(0, "claude-opus-5-5", "claude-opus-5", category),
    ...textBlock(1, "The fallback's answer."),
    ...messageEnd("end_turn", { ...FALLBACK_FINISHED_USAGE, iterations: [...declined, answering] }),
  ]);
}

export const CREDITED_FALLBACK = fallingBackBeforeAnyOutput("bio", {
  ...FALLBACK_ATTEMPT,
  cache_creation_input_tokens: 0,
  cache_read_input_tokens: 45_000,
  cache_creation: { ephemeral_5m_input_tokens: 0, ephemeral_1h_input_tokens: 0 },
});

export function fallingBackTwice(first: string | null, second: string | null): string {
  const declinedAgain = { ...beforeAnyOutput(DECLINED_ATTEMPT), model: "claude-opus-5" };
  const answering = { ...FALLBACK_ATTEMPT, model: "claude-opus-4-8" };
  return sse([
    messageStart("claude-opus-4-8"),
    ...fallbackBlock(0, "claude-opus-5-5", "claude-opus-5", first),
    ...fallbackBlock(1, "claude-opus-5", "claude-opus-4-8", second),
    ...textBlock(2, "The fallback's answer."),
    ...messageEnd("end_turn", { ...FALLBACK_FINISHED_USAGE, iterations: [beforeAnyOutput(DECLINED_ATTEMPT), declinedAgain, answering] }),
  ]);
}
