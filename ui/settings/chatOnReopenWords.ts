import type { ChatOnReopen } from "../model/chatOnReopen";
import type { ChoiceWords } from "./ChoiceGroup";

export const CHAT_ON_REOPEN_LEGEND = "When a Project Reopens";

export const CHAT_ON_REOPEN_WORDS: Record<ChatOnReopen, ChoiceWords> = {
  whole: {
    label: "Whole conversation",
    line: "Claude is sent every earlier message, never summarised: more on every message once a chat is long. One too long for Claude to read at once comes back as a summary.",
  },
  summary: {
    label: "Summary",
    line: "A short chat comes back whole; a long one as the recent turns in full and a summary of the rest, so Claude keeps only the gist of the older part.",
  },
  nothing: {
    label: "Nothing",
    line: "Claude starts fresh and forgets the earlier chat, which stays on screen for you.",
  },
};

export const CHAT_ON_REOPEN_HINT = "What Claude is given of a project's earlier chat. A change applies the next time a project opens.";
