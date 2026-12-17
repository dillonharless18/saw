import type { ChatOnReopen } from "../model/chatOnReopen";
import type { ChoiceWords } from "./brainWords";

export const CHAT_ON_REOPEN_LEGEND = "When a Project Reopens";

export const CHAT_ON_REOPEN_WORDS: Record<ChatOnReopen, ChoiceWords> = {
  whole: {
    label: "Whole conversation",
    line: "Claude is sent every earlier message, never summarised: more on every message once a chat is long. One too long for Claude to read at once comes back as a summary.",
  },
  summary: {
    label: "Summary",
    line: "A short chat comes back whole; a long one as a summary of the older part and the recent turns in full.",
  },
  nothing: {
    label: "Nothing",
    line: "Claude starts fresh and forgets the earlier chat, which stays on screen for you.",
  },
};

export const CHAT_ON_REOPEN_HINT = "What Claude is given of a project's earlier chat. A change is heard the next time a project opens.";
