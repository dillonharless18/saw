import type { ConversationSaved } from "./chat/savedConversation";
import { afterSavingToLeave, SOMETHING_CHANGED_WHILE_SAVING } from "./leavingAfterSave";

export const ANOTHER_SAVE_UNDER_WAY = "Another save or open has not finished yet. Try again in a moment.";

export type LeavingFor = "new" | "open" | "quit";

export interface Asking {
  readonly for: LeavingFor;
}

export interface Leaving {
  readonly asking: Asking | null;
  readonly saving: boolean;
  readonly error: string | null;
}

export const NOT_LEAVING: Leaving = { asking: null, saving: false, error: null };

export type MusicSaveOutcome = { readonly saved: boolean } | { readonly failed: string };

export type LeavingEvent =
  | { readonly kind: "asked"; readonly for: "new" | "open"; readonly unsaved: boolean }
  | { readonly kind: "quitRequested" }
  | { readonly kind: "dontSave" }
  | { readonly kind: "cancelled" }
  | { readonly kind: "saveAsked"; readonly anotherUnderWay: boolean }
  | { readonly kind: "musicSaveEnded"; readonly outcome: MusicSaveOutcome }
  | {
      readonly kind: "conversationSaved";
      readonly startedFor: Asking | null;
      readonly musicStillUnsaved: boolean;
      readonly conversation: ConversationSaved;
    };

export type LeavingAction =
  | { readonly kind: "none" }
  | { readonly kind: "goAhead"; readonly for: LeavingFor }
  | { readonly kind: "callOffQuit" }
  | { readonly kind: "saveMusic" }
  | { readonly kind: "reloadProject" };

export interface LeavingStep {
  readonly next: Leaving;
  readonly action: LeavingAction;
}

const NOTHING: LeavingAction = { kind: "none" };

const stay = (next: Leaving, action: LeavingAction = NOTHING): LeavingStep => ({ next, action });

const goAhead = (state: Leaving, asking: Asking): LeavingStep => ({
  next: { ...state, asking: null },
  action: { kind: "goAhead", for: asking.for },
});

export function leavingStep(state: Leaving, event: LeavingEvent): LeavingStep {
  switch (event.kind) {
    case "asked":
      if (!event.unsaved) return stay(state, { kind: "goAhead", for: event.for });
      return stay({ ...state, asking: state.asking ?? { for: event.for }, error: null });
    case "quitRequested":
      return stay({ ...state, asking: { for: "quit" }, error: null });
    case "dontSave":
      return state.asking ? goAhead(state, state.asking) : stay(state);
    case "cancelled":
      if (!state.asking) return stay(state);
      return stay({ ...state, asking: null }, state.asking.for === "quit" ? { kind: "callOffQuit" } : NOTHING);
    case "saveAsked":
      if (!state.asking) return stay(state);
      if (event.anotherUnderWay) return stay({ ...state, error: ANOTHER_SAVE_UNDER_WAY });
      return stay({ ...state, saving: true, error: null }, { kind: "saveMusic" });
    case "musicSaveEnded":
      return stay({ ...state, saving: false, error: "failed" in event.outcome ? event.outcome.failed : state.error });
    case "conversationSaved":
      return afterTheConversationSaved(state, event);
  }
}

function afterTheConversationSaved(
  state: Leaving,
  { startedFor, musicStillUnsaved, conversation }: Extract<LeavingEvent, { kind: "conversationSaved" }>,
): LeavingStep {
  const after = afterSavingToLeave(musicStillUnsaved, conversation);
  if (after === "goAhead") return state.asking && state.asking === startedFor ? goAhead(state, state.asking) : stay(state);
  if (after === "somethingChanged") return stay({ ...state, error: SOMETHING_CHANGED_WHILE_SAVING }, { kind: "reloadProject" });
  return stay({ ...state, error: after.failed });
}

export const tellsTheShellWhenShown = (leavingFor: LeavingFor): boolean => leavingFor === "quit";
