import type { PhraseEnded, TeachingAnswer } from "../../bridge";
import { MIC_REFUSED, NO_MICROPHONE } from "../../voiceNotices";

export const NOTHING_TAUGHT =
  'Nothing taught yet: SAW uses its starting guesses, a low chest "boom" or a short lip kick on the kick, a click on the rim, a "k" or "psh" on the snare, a "ts" on the closed hat, a long "tsss" on the open hat and a long "kssshhh" on the crash.';

const ANSWERED: Record<TeachingAnswer, string | null> = {
  listening: null,
  noMicrophone: NO_MICROPHONE,
  recording: "Stop recording first: the mic is taking a take",
};

const ENDED: Record<PhraseEnded, string | null> = {
  taught: null,
  noHits: "SAW heard no hits: beatbox a little louder or nearer the mic, then try again",
  micRefused: MIC_REFUSED,
  notListening: null,
};

export function teachingAnswerWords(answer: TeachingAnswer): string | null {
  return ANSWERED[answer];
}

export function phraseEndedWords(ended: PhraseEnded): string | null {
  return ENDED[ended];
}

export function padShown(pad: string): string {
  return pad.charAt(0).toUpperCase() + pad.slice(1);
}

export function padTitled(pad: string): string {
  return pad.split(" ").map(padShown).join(" ");
}
