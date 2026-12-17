import type { ChatSummary, PastProposal, SavedChatEntry, TrackRow } from "../bridge";
import type { Checklist } from "../model/checklist";
import type { ChatOnReopen } from "../model/chatOnReopen";
import type { ModelMessage } from "../model/provider";

export const RESTORED_TOKEN_LIMIT = 24_000;
export const WHOLE_TOKEN_LIMIT = 100_000;
export const RECENT_TOKENS = 12_000;
const CHARACTERS_PER_TOKEN_AT_MOST = 3;

export const tokensAbout = (text: string) => Math.ceil(text.length / CHARACTERS_PER_TOKEN_AT_MOST);

const SPEAKERS: Record<SavedChatEntry["from"], string> = { user: "User", claude: "You", notice: "SAW" };

const tracksLine = (tracks: readonly TrackRow[]) =>
  tracks.map(({ name, notes, summary }) => `${name}: ${summary || `${notes} notes`}`).join("; ");

function proposalLine(proposal: PastProposal): string {
  if (proposal.outcome === "setaside") return "Your proposal was set aside; the user can still bring it back.";
  if (proposal.outcome === "discarded") return "Your proposal was discarded.";
  const how = proposal.undone ? "accepted, then undone" : "accepted";
  const variation = proposal.variation ? ` (variation ${proposal.variation})` : "";
  const tracks = proposal.tracks && proposal.tracks.length > 0 ? ` ${tracksLine(proposal.tracks)}.` : "";
  return `Your proposal was ${how}${variation}: ${proposal.added} notes.${tracks}`;
}

const checklistLine = ({ title, steps }: Checklist) =>
  `Checklist "${title}": ${steps.map(({ step, state }) => `${step} (${state.replace("_", " ")})`).join("; ")}.`;

function notesUnder(entry: SavedChatEntry): string[] {
  const settings = (entry.settings ?? []).map(({ changes, undone }) => `Settings changed${undone ? ", then undone" : ""}: ${changes.join("; ")}.`);
  return [
    ...(entry.pictures && entry.pictures.length > 0 ? [`${entry.pictures.length} picture(s) were attached; they are not sent again.`] : []),
    ...(entry.steps ?? []).map((step) => `Did: ${step}`),
    ...(entry.proposal ? [proposalLine(entry.proposal)] : []),
    ...settings,
    ...(entry.checklist ? [checklistLine(entry.checklist)] : []),
    ...(entry.lyrics && entry.lyrics.length > 0 ? [`Lyrics card(s) ${entry.lyrics.join(", ")} were shown.`] : []),
  ];
}

export function entryInWords(entry: SavedChatEntry): string {
  const speaker = entry.app ? `${SPEAKERS[entry.from]} (from ${entry.app})` : SPEAKERS[entry.from];
  const notes = notesUnder(entry).map((note) => `  [${note}]`);
  return [`${speaker}: ${entry.text}`, ...notes].join("\n");
}

const RESTORED_OPENING =
  "This project was reopened. Below is the conversation you and the user had about it before, in order, as the user still sees it. " +
  "Carry on from it. What your tool calls did is given in words; the project may have changed since, so check it with your tools before relying on it.";

const SUMMARY_OPENING = "The older part of it, summarised:";

const RECENT_OPENING = "Then, in full:";

function restoredText(summary: ChatSummary | null, entries: readonly SavedChatEntry[]): string {
  const said = entries.map(entryInWords).join("\n\n");
  const summarised = summary ? [`${SUMMARY_OPENING}\n${summary.text.trim()}`, ...(entries.length > 0 ? [`${RECENT_OPENING}\n\n${said}`] : [])] : [said];
  return `<earlier_conversation>\n${RESTORED_OPENING}\n\n${summarised.join("\n\n")}\n</earlier_conversation>`;
}

const restoredMessages = (summary: ChatSummary | null, entries: readonly SavedChatEntry[]): ModelMessage[] =>
  summary === null && entries.length === 0 ? [] : [{ role: "user", text: restoredText(summary, entries) }];

export const standsWithin = (summary: ChatSummary | null, saved: readonly SavedChatEntry[]): ChatSummary | null =>
  summary !== null && summary.covers <= saved.length ? summary : null;

interface SummaryAndAfter {
  kept: ChatSummary | null;
  after: SavedChatEntry[];
}

function summaryAndAfter(saved: readonly SavedChatEntry[], summary: ChatSummary | null): SummaryAndAfter {
  const kept = standsWithin(summary, saved);
  return { kept, after: saved.slice(kept?.covers ?? 0) };
}

export const restoredHistory = (saved: readonly SavedChatEntry[], summary: ChatSummary | null): ModelMessage[] => {
  const { kept, after } = summaryAndAfter(saved, summary);
  return restoredMessages(kept, after);
};

export interface Summarising {
  before: ChatSummary | null;
  older: readonly SavedChatEntry[];
  covers: number;
}

export type Restoring = { now: "ready"; history: ModelMessage[]; summarised: boolean } | ({ now: "summarise" } & Summarising);

function recentWithin(entries: readonly SavedChatEntry[], tokens: number): number {
  let used = 0;
  let from = entries.length;
  while (from > 0) {
    const more = tokensAbout(entryInWords(entries[from - 1]));
    if (used + more > tokens) break;
    used += more;
    from -= 1;
  }
  return from;
}

function summarisedRestoring(saved: readonly SavedChatEntry[], summary: ChatSummary | null): Restoring {
  const { kept, after } = summaryAndAfter(saved, summary);
  if (tokensAbout(restoredText(kept, after)) <= RESTORED_TOKEN_LIMIT) {
    return { now: "ready", history: restoredMessages(kept, after), summarised: kept !== null };
  }
  const recentFrom = Math.max(recentWithin(after, RECENT_TOKENS), 1);
  return { now: "summarise", before: kept, older: after.slice(0, recentFrom), covers: (kept?.covers ?? 0) + recentFrom };
}

const NOTHING_BACK: Restoring = { now: "ready", history: [], summarised: false };

const tooLongToReadWhole = (saved: readonly SavedChatEntry[]) => tokensAbout(restoredText(null, saved)) > WHOLE_TOKEN_LIMIT;

export const TOO_LONG_TO_READ_WHOLE =
  "This conversation is too long for Claude to read whole, so Claude has the recent part and a summary of the rest.";

export const fallsBackToSummary = (saved: readonly SavedChatEntry[], choice: ChatOnReopen) => choice === "whole" && tooLongToReadWhole(saved);

export function restoring(saved: readonly SavedChatEntry[], summary: ChatSummary | null, choice: ChatOnReopen): Restoring {
  if (choice === "nothing") return NOTHING_BACK;
  if (choice === "whole" && !fallsBackToSummary(saved, choice)) return { now: "ready", history: restoredMessages(null, saved), summarised: false };
  return summarisedRestoring(saved, summary);
}

export const SUMMARY_SYSTEM =
  "You summarise an earlier conversation between a musician and you, the assistant in SAW, a composing app, so that you can carry on from it later. " +
  "Keep what was decided, what was made and where (tracks, bars, keys, tempos, lyrics), what the user liked and disliked, and anything left to do. " +
  "Write plain prose in the second person for yourself (\"The user asked you…\"), at most 500 words. Reply with the summary only.";

export function summaryRequestText(before: ChatSummary | null, older: readonly SavedChatEntry[]): string {
  const earlier = before ? `A summary of what came before:\n${before.text.trim()}\n\nWhat came after it:\n\n` : "";
  return `<conversation>\n${earlier}${older.map(entryInWords).join("\n\n")}\n</conversation>\n\nSummarise this conversation.`;
}

export type WhatClaudeHas = "all" | "recentAndSummary" | "none";

export function whatClaudeHas(saved: readonly SavedChatEntry[], summary: ChatSummary | null, choice: ChatOnReopen): WhatClaudeHas {
  if (choice === "nothing") return "none";
  const restored = restoring(saved, summary, choice);
  return restored.now === "summarise" || restored.summarised ? "recentAndSummary" : "all";
}
