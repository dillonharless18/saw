import type { ModelEvent, ModelProvider } from "../model/provider";
import { createScriptedProvider, says, type Script } from "../testing/scriptedProvider";

export const FURTHER_REPLY = "This is SAW's browser preview: Claude's replies here are scripted, so there is nothing more to say.";

async function* furtherReply(): AsyncIterable<ModelEvent> {
  yield* says(FURTHER_REPLY);
}

export function createPreviewProvider(scripts: readonly Script[]): ModelProvider {
  const scripted = createScriptedProvider(...scripts);
  let scriptedTurnsLeft = scripts.length;
  return {
    streamTurn(request, signal) {
      if (scriptedTurnsLeft === 0) return furtherReply();
      scriptedTurnsLeft -= 1;
      return scripted.streamTurn(request, signal);
    },
  };
}
