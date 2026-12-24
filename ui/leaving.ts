import type { ConversationSaved } from "./chat/savedConversation";
import { afterSavingToLeave, SOMETHING_CHANGED_WHILE_SAVING } from "./leavingAfterSave";

export const ANOTHER_SAVE_UNDER_WAY = "Another save or open has not finished yet. Try again in a moment.";

export type LeavingFor = "new" | "open" | "revert" | "quit" | AlreadyChosen;

export type AlreadyChosen = "newChosen" | "openChosen";

export type LeavingTheProjectFor = Exclude<LeavingFor, "quit">;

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
  | { readonly kind: "asked"; readonly for: LeavingTheProjectFor; readonly unsaved: boolean }
  | { readonly kind: "quitRequested" }
  | { readonly kind: "dontSave" }
  | { readonly kind: "cancelled" }
  | { readonly kind: "saveAsked"; readonly anotherUnderWay: boolean }
  | { readonly kind: "musicSaveEnded"; readonly outcome: MusicSaveOutcome }
  | { readonly kind: "quitIfSavedAnswered"; readonly quitting: boolean | { readonly failed: string } }
  | {
      readonly kind: "conversationSaved";
      readonly startedFor: Asking | null;
      readonly musicStillUnsaved: boolean;
      readonly conversation: ConversationSaved;
    };

export type LeavingAction =
  | { readonly kind: "none" }
  | { readonly kind: "goAhead"; readonly for: LeavingFor; readonly unsavedLetGo: boolean }
  | { readonly kind: "callOffQuit" }
  | { readonly kind: "quitIfSaved" }
  | { readonly kind: "saveMusic" }
  | { readonly kind: "reloadProject" };

export interface LeavingStep {
  readonly next: Leaving;
  readonly action: LeavingAction;
}

const NOTHING: LeavingAction = { kind: "none" };

const leadsTo = (next: Leaving, action: LeavingAction = NOTHING): LeavingStep => ({ next, action });

const goAhead = (state: Leaving, asking: Asking, { unsavedLetGo }: { readonly unsavedLetGo: boolean }): LeavingStep => ({
  next: { ...state, asking: null },
  action: { kind: "goAhead", for: asking.for, unsavedLetGo },
});

export function leavingStep(state: Leaving, event: LeavingEvent): LeavingStep {
  switch (event.kind) {
    case "asked":
      return askedToLeave(state, event);
    case "quitRequested":
      return leadsTo({ ...state, asking: { for: "quit" }, error: null });
    case "dontSave":
      return state.asking ? goAhead(state, state.asking, { unsavedLetGo: true }) : leadsTo(state);
    case "cancelled":
      return state.asking ? cancelled(state, state.asking) : leadsTo(state);
    case "saveAsked":
      return state.asking ? saveAsked(state, event) : leadsTo(state);
    case "musicSaveEnded":
      return leadsTo({ ...state, saving: false, error: "failed" in event.outcome ? event.outcome.failed : state.error });
    case "conversationSaved":
      return afterTheConversationSaved(state, event);
    case "quitIfSavedAnswered":
      return quitIfSavedAnswered(state, event);
  }
}

function askedToLeave(state: Leaving, { for: leavingFor, unsaved }: Extract<LeavingEvent, { kind: "asked" }>): LeavingStep {
  if (!unsaved) return leadsTo(state, { kind: "goAhead", for: leavingFor, unsavedLetGo: false });
  return leadsTo({ ...state, asking: state.asking ?? { for: leavingFor }, error: null });
}

function cancelled(state: Leaving, asking: Asking): LeavingStep {
  return leadsTo({ ...state, asking: null }, asking.for === "quit" ? { kind: "callOffQuit" } : NOTHING);
}

function saveAsked(state: Leaving, { anotherUnderWay }: Extract<LeavingEvent, { kind: "saveAsked" }>): LeavingStep {
  if (anotherUnderWay) return leadsTo({ ...state, error: ANOTHER_SAVE_UNDER_WAY });
  return leadsTo({ ...state, saving: true, error: null }, { kind: "saveMusic" });
}

function afterTheConversationSaved(
  state: Leaving,
  { startedFor, musicStillUnsaved, conversation }: Extract<LeavingEvent, { kind: "conversationSaved" }>,
): LeavingStep {
  const after = afterSavingToLeave(musicStillUnsaved, conversation);
  if (after === "goAhead") return state.asking && state.asking === startedFor ? goAheadOnceSaved(state, state.asking) : leadsTo(state);
  if (after === "somethingChanged") return somethingChanged(state);
  return leadsTo({ ...state, error: after.failed });
}

function goAheadOnceSaved(state: Leaving, asking: Asking): LeavingStep {
  if (asking.for === "quit") return leadsTo({ ...state, saving: true }, { kind: "quitIfSaved" });
  return goAhead(state, asking, { unsavedLetGo: false });
}

function quitIfSavedAnswered(state: Leaving, { quitting }: Extract<LeavingEvent, { kind: "quitIfSavedAnswered" }>): LeavingStep {
  if (!state.asking) return leadsTo(state);
  if (typeof quitting === "object") return leadsTo({ ...state, saving: false, error: quitting.failed });
  return quitting ? leadsTo({ ...state, asking: null, saving: false }) : somethingChanged(state);
}

const somethingChanged = (state: Leaving): LeavingStep =>
  leadsTo({ ...state, saving: false, error: SOMETHING_CHANGED_WHILE_SAVING }, { kind: "reloadProject" });

export const tellsTheShellWhenShown = (leavingFor: LeavingFor): boolean => leavingFor === "quit";
