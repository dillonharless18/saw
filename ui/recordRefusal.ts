import type { KeyboardName } from "./bridge";

export type RecordInput = "keys" | "voice";

export interface RecordingAsked {
  proposalOpen: boolean;
  audio: boolean;
  drums: boolean;
  input: RecordInput;
  keyboards: readonly KeyboardName[] | null;
}

export const PROPOSAL_OPEN = "Accept or reject the proposal first";
export const RECORDING_AUDIO = "Audio recording isn't built yet: show an instrument or drum track";
export const NO_KEYBOARD = "No MIDI keyboard is connected";
export const RECORDING_REFUSALS = [PROPOSAL_OPEN, RECORDING_AUDIO, NO_KEYBOARD];

const recordsKeys = ({ drums, input }: RecordingAsked) => drums || input === "keys";

const noKeyboard = ({ keyboards }: RecordingAsked) => keyboards !== null && keyboards.length === 0;

export function whyRecordingIsRefused(asked: RecordingAsked): string | null {
  if (asked.proposalOpen) return PROPOSAL_OPEN;
  if (asked.audio) return RECORDING_AUDIO;
  if (recordsKeys(asked) && noKeyboard(asked)) return NO_KEYBOARD;
  return null;
}
