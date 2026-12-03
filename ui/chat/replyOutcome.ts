import { messageOf } from "../errors";
import type { Outcome } from "../model/chat";
import { barsInWords, type TrackWritten, type WorkDone } from "../model/workDone";
import { ModelError } from "../model/provider";

export interface Said {
  from: "claude" | "notice";
  text: string;
  offersCarryOn?: boolean;
  steps?: readonly string[];
}

export const STOPPED_NOTICE = "You stopped this reply.";
export const EMPTY_REPLY = "(Claude sent an empty reply.)";
export const CUT_OFF_NOTICE = "The reply was cut off before it finished. Try asking for less at once.";
export const REFUSED_NOTICE = "Claude declined to answer that.";
export const CARRY_ON = "Carry on from where you stopped.";

const wroteInWords = (written: readonly TrackWritten[]) =>
  written.length === 0 ? "" : ` It wrote ${written.map(({ track, bars }) => `${track}, ${barsInWords(bars)}`).join("; ")}.`;

function namesInWords(names: readonly string[]): string {
  return names.length === 1 ? names[0] : `${names.slice(0, -1).join(", ")} and ${names.at(-1)}`;
}

function emptyInWords(empty: readonly string[]): string {
  if (empty.length === 0) return "";
  return ` ${namesInWords(empty)} ${empty.length === 1 ? "is" : "are"} still empty.`;
}

export function cutOffNotice({ steps, written, empty }: WorkDone): string {
  const done = wroteInWords(written) + emptyInWords(empty);
  return done ? `Claude stopped after ${steps} steps.${done}` : `Claude stopped after ${steps} steps, before it finished.`;
}

const claude = (text: string): Said[] => (text ? [{ from: "claude", text }] : []);
const notice = (text: string): Said => ({ from: "notice", text });

export function outcomeSaid(outcome: Outcome, shown: string): Said[] {
  switch (outcome.status) {
    case "stopped":
      return [...claude(shown), notice(STOPPED_NOTICE)];
    case "answered":
      return claude(outcome.text || EMPTY_REPLY);
    case "truncated":
      return [...claude(outcome.text), notice(CUT_OFF_NOTICE)];
    case "refused":
      return [notice(REFUSED_NOTICE)];
    case "gaveUp":
      return [{ ...notice(cutOffNotice(outcome.work)), offersCarryOn: true }];
  }
}

export interface Failure {
  notice: string;
  askForAnotherKey: boolean;
}

export function failureSaid(error: unknown): Failure {
  if (!(error instanceof ModelError)) return { notice: `Something went wrong: ${messageOf(error)}`, askForAnotherKey: false };
  return { notice: error.message, askForAnotherKey: error.kind === "auth" };
}
