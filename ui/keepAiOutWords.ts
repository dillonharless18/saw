import type { TrackView } from "./bridge";
import { listed } from "./model/toldWords";

export const KEEP_AI_OUT_WORDS = "Keep AI Out";

export const keepAiOutTitle = ({ name, locked }: Pick<TrackView, "name" | "locked">) =>
  locked
    ? `AI keeps out of ${name}: Claude and other AI apps can read it but not change it. Your own edits work as always. Click to let AI back in. ⌘Z takes it back.`
    : `Keep AI out of ${name}: Claude and other AI apps can read it but not change it. Your own edits work as always. ⌘Z takes it back.`;

export const keptOutLine = (name: string) => `AI keeps out of ${name} · your edits work as always`;

export const keptOutOfProposal = (names: readonly string[]) => `You keep AI out of ${listed(names)}: nothing here can be accepted`;

export const keptOutRow = (name: string) => `${name}: AI kept out, stays as it is`;

export const keptOutTakeTitle = (name: string) => `You keep AI out of ${name}, so its part can't be taken. Switch Keep AI Out off on ${name} to take it.`;
