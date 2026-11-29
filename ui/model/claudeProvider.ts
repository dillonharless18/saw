// The Claude adapter: the only `ModelProvider` so far. Everything that knows
// about the Anthropic API lives in this file.

import Anthropic from "@anthropic-ai/sdk";

import { messageOf } from "../errors";
import {
  ModelError,
  type ModelEvent,
  type ModelMessage,
  type ModelProvider,
  type ModelRequest,
  type ModelTurn,
  type StopReason,
} from "./provider";

type BetaMessage = Anthropic.Beta.BetaMessage;
type BetaMessageParam = Anthropic.Beta.BetaMessageParam;

const MODEL = "claude-opus-5-5";
/** Room for thinking plus the reply; streaming makes a high ceiling safe. */
const MAX_TOKENS = 64_000;
/** Lets a declined request be answered by the fallback model Anthropic recommends, in the same call. */
const FALLBACK_BETA = "server-side-fallback-2026-07-01";
/** Times in a row a turn is asked again because a tool call's input was not parseable JSON. */
const MAX_BROKEN_INPUT_RETRIES = 2;

export interface ClaudeProviderOptions {
  apiKey: string;
  /** Replaces the network, for tests that replay recorded streams. */
  fetch?: (url: RequestInfo | URL, init?: RequestInit) => Promise<Response>;
}

function toParam(message: ModelMessage): BetaMessageParam {
  switch (message.role) {
    case "user":
      return { role: "user", content: message.text };
    case "assistant":
      // Sent back exactly as it arrived: thinking blocks must not be altered.
      return {
        role: "assistant",
        content: (message.turn.raw as BetaMessage).content as Anthropic.Beta.BetaContentBlockParam[],
      };
    case "toolResults":
      return {
        role: "user",
        content: message.results.map((r) => ({
          type: "tool_result" as const,
          tool_use_id: r.callId,
          content: r.content,
          is_error: r.isError,
        })),
      };
  }
}

function stopOf(message: BetaMessage): StopReason {
  switch (message.stop_reason) {
    case "end_turn":
    case "stop_sequence":
      return "end";
    case "tool_use":
      return "tools";
    case "max_tokens":
    case "model_context_window_exceeded":
      return "truncated";
    case "refusal":
      return "refused";
    default:
      return "other";
  }
}

function toTurn(message: BetaMessage): ModelTurn {
  // After a fallback, only the model that took over speaks for the turn.
  const handover = message.content.map((block) => block.type).lastIndexOf("fallback");
  const spoken = message.content.slice(handover + 1);
  return {
    text: spoken.flatMap((block) => (block.type === "text" ? [block.text] : [])).join(""),
    toolCalls: spoken.flatMap((block) =>
      block.type === "tool_use" ? [{ id: block.id, name: block.name, input: block.input }] : [],
    ),
    stop: stopOf(message),
    raw: message,
  };
}

export function toModelError(error: unknown): ModelError {
  if (error instanceof ModelError) return error;
  if (error instanceof Anthropic.AuthenticationError || error instanceof Anthropic.PermissionDeniedError) {
    return new ModelError("auth", "Anthropic rejected the API key.");
  }
  if (error instanceof Anthropic.RateLimitError) {
    return new ModelError("rateLimit", "Anthropic's rate limit was reached. Try again in a moment.");
  }
  if (error instanceof Anthropic.APIConnectionError) {
    return new ModelError("network", "Could not reach Anthropic. Check the network connection.");
  }
  if (error instanceof Anthropic.APIError) {
    return new ModelError("other", `Anthropic returned an error (${error.status ?? "no status"}): ${error.message}`);
  }
  return new ModelError("other", messageOf(error));
}

export function createClaudeProvider(options: ClaudeProviderOptions): ModelProvider {
  const client = new Anthropic({
    apiKey: options.apiKey,
    fetch: options.fetch,
    // The UI runs in the app's own webview and the key comes from the user's Keychain.
    dangerouslyAllowBrowser: true,
  });

  async function* streamTurn(request: ModelRequest, signal?: AbortSignal): AsyncIterable<ModelEvent> {
    for (let brokenInputs = 0; ; ) {
      const stream = client.beta.messages.stream({
        model: MODEL,
        max_tokens: MAX_TOKENS,
        betas: [FALLBACK_BETA],
        fallbacks: "default",
        thinking: { type: "adaptive" },
        // Set explicitly: reading and describing notes does not need more.
        output_config: { effort: "medium" },
        // Caches the stable prefix (tools, system, earlier turns) between requests.
        cache_control: { type: "ephemeral" },
        system: request.system,
        // `tool_choice` stays at its default, auto.
        tools: request.tools.map((tool) => ({
          name: tool.name,
          description: tool.description,
          input_schema: tool.inputSchema as Anthropic.Beta.BetaTool.InputSchema,
          strict: true,
          // Inputs stream as written and arrive unvalidated; each tool checks its own.
          eager_input_streaming: true,
        })),
        messages: request.messages.map(toParam),
      },
      // Dropping the request stops the model writing (and the user paying for) the rest.
      { signal });

      let message: BetaMessage;
      try {
        for await (const event of stream) {
          if (event.type === "content_block_delta" && event.delta.type === "text_delta") {
            yield { type: "text", delta: event.delta.text };
          } else if (event.type === "content_block_start" && event.content_block.type === "fallback") {
            // The first model declined partway; what it wrote is void.
            yield { type: "restart" };
          }
        }
        message = await stream.finalMessage();
      } catch (error) {
        // An SDK error that is not an API failure is tool input it could not
        // parse as JSON. The call never completed, so ask for the turn again.
        const brokenInput = error instanceof Anthropic.AnthropicError && !(error instanceof Anthropic.APIError);
        if (!brokenInput || brokenInputs >= MAX_BROKEN_INPUT_RETRIES) throw toModelError(error);
        brokenInputs += 1;
        yield { type: "restart" };
        continue;
      }
      yield { type: "turn", turn: toTurn(message) };
      return;
    }
  }

  return { streamTurn };
}
