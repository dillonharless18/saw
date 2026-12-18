import type { ChatEvent } from "./chat";
import { ModelError, type ModelEvent, type ModelProvider, type ModelRequest, type ModelTurn } from "./provider";

async function lastTurnOf(events: AsyncIterable<ModelEvent>): Promise<ModelTurn | null> {
  let last: ModelTurn | null = null;
  for await (const event of events) if (event.type === "turn") last = event.turn;
  return last;
}

export async function oneTurnOf(provider: ModelProvider, request: ModelRequest, onEvent: (event: ChatEvent) => void, signal?: AbortSignal): Promise<ModelTurn | null> {
  try {
    const turn = await lastTurnOf(provider.streamTurn(request, signal));
    if (turn && turn.usage.length > 0) onEvent({ type: "spent", calls: turn.usage });
    return turn;
  } catch (error) {
    if (error instanceof ModelError && error.spent.length > 0) onEvent({ type: "spent", calls: error.spent });
    throw error;
  }
}
