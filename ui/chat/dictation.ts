import type { DictationAnswer, DictationEnded } from "../bridge";
import { MIC_REFUSED, NO_MICROPHONE } from "../voiceNotices";

export const SILENCE_ENDS_DICTATION_MS = 60_000;

export const SPEECH_REFUSED = "SAW can't recognise speech: allow it in System Settings, Privacy & Security, Speech Recognition";
export const NOT_ON_DEVICE = "This Mac can't recognise speech on the Mac itself, so dictation is off";
export const NOT_WHILE_RECORDING = "Dictation waits until recording stops";
const DICTATION_STOPPED = "Dictation stopped: ";
export const DICTATION_FAILED = `${DICTATION_STOPPED}the Mac's speech recogniser gave up`;
export const DICTATION_OFF = "Dictation needs macOS Dictation turned on: System Settings, Keyboard, Dictation.";

export interface Dictating {
  before: string;
  heard: string;
  after: string;
}

export interface DraftAndCursor {
  draft: string;
  cursor: number;
}

export function dictatingAt(draft: string, cursor: number): Dictating {
  const at = Math.max(0, Math.min(cursor, draft.length));
  return { before: draft.slice(0, at), heard: "", after: draft.slice(at) };
}

export const heardInto = (dictating: Dictating, words: string): Dictating => ({ ...dictating, heard: words.trim() });

const needsASpaceBetween = (left: string, right: string) => left !== "" && right !== "" && !/\s$/.test(left) && !/^\s/.test(right);

export function draftOf({ before, heard, after }: Dictating): DraftAndCursor {
  const lead = needsASpaceBetween(before, heard) ? " " : "";
  const trail = needsASpaceBetween(heard, after) ? " " : "";
  const upToCursor = before + lead + heard;
  return { draft: upToCursor + trail + after, cursor: upToCursor.length };
}

export type DictationRefusal = Exclude<DictationAnswer, "listening"> | DictationEnded;

const NOTICES: Record<Exclude<DictationRefusal, { stopped: string }>, string> = {
  refused: SPEECH_REFUSED,
  notOnDevice: NOT_ON_DEVICE,
  noMicrophone: NO_MICROPHONE,
  recording: NOT_WHILE_RECORDING,
  micRefused: MIC_REFUSED,
  failed: DICTATION_FAILED,
  dictationOff: DICTATION_OFF,
};

export const noticeFor = (why: DictationRefusal): string => (typeof why === "string" ? NOTICES[why] : DICTATION_STOPPED + why.stopped);
