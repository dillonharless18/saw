export interface DraftKeyPress {
  key: string;
  shiftKey: boolean;
  repeat: boolean;
  composing: boolean;
}

export interface DraftState {
  typed: boolean;
  proposalOpen: boolean;
  answering: boolean;
  dictating: boolean;
}

export type DraftKeyAction = "stopDictation" | "send" | "acceptProposal" | "nothingToSend" | "stopClaude" | "rejectProposal" | "leaveBox" | "none";

function onEnter(press: DraftKeyPress, { typed, proposalOpen, answering }: DraftState): DraftKeyAction {
  if (typed) return "send";
  if (proposalOpen && !answering && !press.repeat) return "acceptProposal";
  return "nothingToSend";
}

function onEscape({ typed, proposalOpen, answering, dictating }: DraftState): DraftKeyAction {
  if (dictating) return "stopDictation";
  if (answering) return "stopClaude";
  if (proposalOpen && !typed) return "rejectProposal";
  return "leaveBox";
}

export function draftKey(press: DraftKeyPress, state: DraftState): DraftKeyAction {
  if (press.composing) return "none";
  if (press.key === "Enter" && !press.shiftKey) return onEnter(press, state);
  if (press.key === "Escape") return onEscape(state);
  return "none";
}

const ENTER_ACTIONS: ReadonlySet<DraftKeyAction> = new Set(["send", "acceptProposal", "nothingToSend"]);

export const keepsEnterOutOfTheBox = (action: DraftKeyAction) => ENTER_ACTIONS.has(action);

export function draftPlaceholder(selected: number): string {
  if (selected === 0) return "Ask about the clip, or ask for a change";
  return `Ask about the ${selected === 1 ? "selected note" : `${selected} selected notes`}`;
}
