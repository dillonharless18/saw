# 33. Claude is reached through a provider-neutral seam

## Context

The chat (`ui/model/chat.ts`) runs an exchange: it asks the model for a
turn, runs the tools the turn asks for, and asks again until the model
answers, stops or gives up. Claude answers today, through Anthropic's
SDK, whose messages, stream events, stop reasons and errors are its
own. Another model, or one running on the user's machine, should be
able to answer later without the chat, the tools or the chat panel
changing.

## Decision

- **`ui/model/provider.ts` is the seam, and nothing in it is
  Anthropic's.** `ModelProvider`, `ModelRequest`, `ModelMessage`,
  `ModelTurn`, `ModelEvent`, `ToolSpec`, `ToolCall`, `ToolResult`,
  `StopReason` and `ModelError` are SAW's own types. Only an adapter
  (today `ui/model/claudeProvider.ts`) imports a provider's SDK, and
  another or a local model sits behind the same `ModelProvider`.
- **An adapter builds its request from a profile, and the profile is
  the adapter's, not the seam's.** `ui/model/providerProfile.ts` holds
  `ProviderProfile`: the model, its output limit, and which of the
  Anthropic Messages API's own options (betas, fallbacks, the prompt
  cache, effort, thinking, strict tools, streamed tool input) a request
  carries. The Claude adapter's pure `paramsOf(request, profile)` leaves
  out what the profile does not send. A local server that speaks the
  same API (api-cost spike 02) would be another profile on the same
  adapter. The file imports no SDK, so a setting can name a model or
  effort without reaching the adapter.
- **Each kind of request picks its profile from the user's brain.** A
  `CreateProvider` takes the API key and a `ReadProfile`, which reads
  what it needs of the kept settings for each request and hands it to a
  pure function. The chat's, `chatProfile`, reads only the brain, so a
  setting for side requests can never stop the chat. The one-off side
  requests, the word-stress lookup and the summary of an earlier
  conversation, use `smallJobsProfile`, which also reads the Cheaper
  Model for Small Jobs switch: no prompt cache, since nothing reads a
  cache they write and writing it costs more input, and, with the switch
  on and a Claude brain, Haiku 5.5 at effort low (api-cost ticket 11).
  A brain that is not Claude's is never moved to Haiku: small jobs go
  to that brain itself.
- **One `streamTurn` call is one model turn.** It yields a
  `MoreReplyText` event (`type: "text"`) as each piece of the reply's
  text arrives, and a `FinishedTurn` event (`type: "turn"`) with the
  finished turn, always last. A `RestartedTurn` event (`type:
  "restart"`) says the text streamed so far in this turn is void
  because the turn started over: the chat drops what it gathered and
  the panel clears what it showed. The Claude adapter restarts when a
  fallback model takes over partway, and when a tool call's input
  arrives as broken JSON and it asks again (at most twice running).
- **A turn's `raw` is the provider's own record of it,** opaque to
  everything but the adapter that made it. The chat keeps it in the
  history and it goes back unchanged in later requests; the Claude
  adapter replays its content exactly as it arrived.
- **A turn says why it ended** in a `StopReason`: the model finished
  (`end`), wants tools run (`tools`), ran out of output (`truncated`),
  declined (`refused`), or something else (`other`). The chat runs the
  tools only for `tools` with at least one call, reports `truncated`
  and `refused` as such without acting on the turn, and takes `end`,
  `other` and a `tools` stop with no calls as the answer.
- **`streamTurn` fails only with a `ModelError`,** whose `kind` (`auth`,
  `rateLimit`, `network` or `other`) says what went wrong and whose
  message is fit to show the user. The adapter turns every failure of
  its SDK into one.
- **When the `signal` passed to `streamTurn` fires, the request is
  dropped and the stream throws,** and no request is made again. The
  chat takes the throw after a stop as the stop, keeping the text the
  user saw.

## Consequences

- A new provider is one module that implements `ModelProvider` and
  keeps these rules: its own words for its failures, a restart whenever
  text it already streamed stops counting, the finished turn last, and
  its own record of the turn in `raw`.
- The chat's tests and the page's tests play the model through fake
  providers (`ui/testing/scriptedProvider.ts` and the ones written in
  `ui/chat/*.test.tsx`), so they never reach Anthropic; `ui/model/claudeProvider.test.ts`
  pins what the Claude adapter sends and what it makes of the replies.
- What one provider can say that the seam has no word for (its own
  stop reasons, its stream's other events) is dropped at the adapter or
  folded into `other`.
