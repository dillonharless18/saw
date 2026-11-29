import { EARLIER_CONVERSATION_NOTE } from "./systemPrompt";

export interface WhatTheAppKnows {
  told: string;
  grid: string;
  inView: string | null;
  earlierOnScreen: boolean;
}

export function questionContext({ told, grid, inView, earlierOnScreen }: WhatTheAppKnows): string {
  const looking = inView === null ? "" : ` Their editor has ${inView} in view.`;
  const facts = `${told.trimEnd()}\nThe user's Grid step is ${grid}.${looking}`;
  return earlierOnScreen ? `${facts}\n${EARLIER_CONVERSATION_NOTE}` : facts;
}
