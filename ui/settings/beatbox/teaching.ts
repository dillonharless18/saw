import type { PhraseEnded, TeachingAnswer } from "../../bridge";
import { MIC_REFUSED, NO_MICROPHONE } from "../../voiceNotices";

export const NOTHING_TAUGHT =
  'Nothing taught yet: SAW uses its starting guesses, a low "boom" on the kick, a "k" or "psh" on the snare, a "ts" on the closed hat and a long "tsss" on the open hat.';

const ANSWERED: Record<TeachingAnswer, string | null> = {
  listening: null,
  noMicrophone: NO_MICROPHONE,
  recording: "Stop recording first: the mic is taking a take",
};

const ENDED: Record<PhraseEnded, string | null> = {
  taught: null,
  noHits: "SAW heard no hits: beatbox a little louder or nearer the mic, then try again",
  micRefused: MIC_REFUSED,
  soundGone: "That sound was deleted, so nothing was added",
  notListening: null,
};

export function teachingAnswerWords(answer: TeachingAnswer): string | null {
  return ANSWERED[answer];
}

export function phraseEndedWords(ended: PhraseEnded): string | null {
  return ENDED[ended];
}

export function soundName(place: number): string {
  return `Sound ${place + 1}`;
}

export function padShown(pad: string): string {
  return pad.charAt(0).toUpperCase() + pad.slice(1);
}

export function examplesShown(examples: number): string {
  return examples === 1 ? "1 example" : `${examples} examples`;
}
