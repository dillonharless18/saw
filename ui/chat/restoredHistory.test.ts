import { describe, expect, it } from "vitest";

import type { ChatSummary, SavedChatEntry } from "../bridge";
import type { ModelMessage } from "../model/provider";
import {
  entryInWords,
  fallsBackToSummary,
  RECENT_TOKENS,
  RESTORED_TOKEN_LIMIT,
  restoredHistory,
  restoring,
  summaryRequestText,
  tokensAbout,
  WHOLE_TOKEN_LIMIT,
  whatClaudeHas,
} from "./restoredHistory";

const user = (text: string): SavedChatEntry => ({ from: "user", text });
const claude = (text: string, more: Partial<SavedChatEntry> = {}): SavedChatEntry => ({ from: "claude", text, ...more });

const textOf = (history: readonly ModelMessage[]) => history.map((message) => (message.role === "user" ? message.text : "")).join("");

const aboutTokens = (tokens: number, said: string) => `${said} ${"la ".repeat(tokens)}`;

describe("the earlier conversation as Claude gets it back", () => {
  it("is nothing when nothing was said", () => {
    expect(restoring([], null, "summary")).toEqual({ now: "ready", history: [], summarised: false });
  });

  it("is one message holding everything said, in order, as one earlier conversation", () => {
    const saved = [user("Write a bass line in D minor"), claude("Here is a bass line."), { from: "notice", text: "Claude stopped." } as const];

    const ready = restoring(saved, null, "summary");

    expect(ready.now).toBe("ready");
    const history = ready.now === "ready" ? ready.history : [];
    expect(history).toHaveLength(1);
    expect(history[0].role).toBe("user");
    const text = textOf(history);
    expect(text).toMatch(/^<earlier_conversation>[\s\S]*<\/earlier_conversation>$/);
    expect(text.indexOf("User: Write a bass line in D minor")).toBeLessThan(text.indexOf("You: Here is a bass line."));
    expect(text.indexOf("You: Here is a bass line.")).toBeLessThan(text.indexOf("SAW: Claude stopped."));
  });

  it("says in words what each tool call did and how each card ended, and names pictures without sending them", () => {
    const entry = claude("Done.", {
      steps: ["Wrote notes on Bass, bars 1–4", "Set the tempo to 96"],
      proposal: { outcome: "accepted", variation: null, added: 12, undone: true, tracks: [{ name: "Bass", notes: 12, kinds: [], summary: "a walking line" }] },
      settings: [{ changes: ["Tempo 90 → 96"], undone: false }],
      checklist: { title: "Verse", steps: [{ step: "Drums", state: "done" }, { step: "Bass", state: "not_started" }] },
      lyrics: [3],
      pictures: [{ mediaType: "image/png", data: "AAAA" }],
      app: "Cursor",
    });

    const words = entryInWords(entry);

    expect(words).toContain("You (from Cursor): Done.");
    expect(words).toContain("[Did: Wrote notes on Bass, bars 1–4]");
    expect(words).toContain("[Did: Set the tempo to 96]");
    expect(words).toContain("accepted, then undone: 12 notes. Bass: a walking line.");
    expect(words).toContain("Settings changed: Tempo 90 → 96.");
    expect(words).toContain('Checklist "Verse": Drums (done); Bass (not started).');
    expect(words).toContain("Lyrics card(s) 3 were shown.");
    expect(words).toContain("1 picture(s) were attached");
    expect(words).not.toContain("AAAA");
  });

  it("names a set-aside and a discarded proposal", () => {
    expect(entryInWords(claude("a", { proposal: { outcome: "setaside", id: 4 } }))).toContain("set aside");
    expect(entryInWords(claude("b", { proposal: { outcome: "discarded" } }))).toContain("discarded");
  });

  it("goes whole while it is within the limit", () => {
    const saved = [user(aboutTokens(RESTORED_TOKEN_LIMIT / 2, "first")), claude("second")];

    const ready = restoring(saved, null, "summary");

    expect(ready).toMatchObject({ now: "ready", summarised: false });
    expect(tokensAbout(textOf(ready.now === "ready" ? ready.history : []))).toBeLessThanOrEqual(RESTORED_TOKEN_LIMIT);
  });

  it("past the limit, asks for the older part to be summarised and keeps the newest turns that fit in full", () => {
    const saved = [user(aboutTokens(RESTORED_TOKEN_LIMIT, "oldest")), claude(aboutTokens((RECENT_TOKENS * 2) / 3, "older")), user(aboutTokens(RECENT_TOKENS / 2, "recent")), claude("newest")];

    expect(restoring(saved, null, "summary")).toEqual({ now: "summarise", before: null, older: saved.slice(0, 2), covers: 2 });
  });

  it("with a summary, sends the summary and only what came after it in full, under the limit", () => {
    const saved = [user(aboutTokens(RESTORED_TOKEN_LIMIT, "oldest")), claude("older"), user("recent"), claude("newest")];
    const summary: ChatSummary = { text: "They asked for a long intro.", covers: 2 };

    const ready = restoring(saved, summary, "summary");

    expect(ready).toMatchObject({ now: "ready", summarised: true });
    const text = textOf(ready.now === "ready" ? ready.history : []);
    expect(text).toContain("They asked for a long intro.");
    expect(text).toContain("User: recent");
    expect(text).not.toContain("oldest");
    expect(text).not.toContain("You: older");
    expect(tokensAbout(text)).toBeLessThanOrEqual(RESTORED_TOKEN_LIMIT);
  });

  it("asks again, from the saved summary on, when what came after it has grown past the limit", () => {
    const saved = [user("old"), claude(aboutTokens(RESTORED_TOKEN_LIMIT, "middle")), user("recent")];
    const before: ChatSummary = { text: "Earlier.", covers: 1 };

    expect(restoring(saved, before, "summary")).toEqual({ now: "summarise", before, older: [saved[1]], covers: 2 });
  });

  it("leaves out a summary that stands for more than was saved, as after Clear chat", () => {
    const summary: ChatSummary = { text: "Gone.", covers: 5 };

    expect(restoring([user("hi")], summary, "summary")).toMatchObject({ now: "ready", summarised: false });
    expect(textOf(restoredHistory([user("hi")], summary))).not.toContain("Gone.");
  });

  it("asks for a summary of the older part together with the summary before it", () => {
    const text = summaryRequestText({ text: "Before.", covers: 1 }, [user("then this")]);

    expect(text.indexOf("Before.")).toBeLessThan(text.indexOf("User: then this"));
  });
});

describe("what Claude gets back, as the user chose", () => {
  const long = [user(aboutTokens(RESTORED_TOKEN_LIMIT, "oldest")), claude(aboutTokens(RECENT_TOKENS, "older")), user("recent"), claude("newest")];
  const summary: ChatSummary = { text: "They asked for a long intro.", covers: 2 };

  it("whole: every saved message, none summarised, even past the summary's limit and with a summary saved", () => {
    const ready = restoring(long, summary, "whole");

    expect(ready).toMatchObject({ now: "ready", summarised: false });
    const text = textOf(ready.now === "ready" ? ready.history : []);
    for (const said of ["User: oldest", "You: older", "User: recent", "You: newest"]) expect(text).toContain(said);
    expect(text).not.toContain("They asked for a long intro.");
    expect(fallsBackToSummary(long, "whole")).toBe(false);
    expect(whatClaudeHas(long, summary, "whole")).toBe("all");
  });

  it("whole, on a chat too long for Claude to read at once: falls back to the summary", () => {
    const tooLong = [user(aboutTokens(WHOLE_TOKEN_LIMIT, "oldest")), claude("older"), user("recent"), claude("newest")];

    expect(fallsBackToSummary(tooLong, "whole")).toBe(true);
    expect(restoring(tooLong, null, "whole")).toEqual(restoring(tooLong, null, "summary"));
    expect(restoring(tooLong, summary, "whole")).toEqual(restoring(tooLong, summary, "summary"));
    expect(whatClaudeHas(tooLong, summary, "whole")).toBe("recentAndSummary");
  });

  it("summary: as before, the recent part and a summary of the rest", () => {
    expect(restoring(long, summary, "summary")).toMatchObject({ now: "ready", summarised: true });
    expect(fallsBackToSummary(long, "summary")).toBe(false);
    expect(whatClaudeHas(long, summary, "summary")).toBe("recentAndSummary");
    expect(whatClaudeHas([user("hi")], null, "summary")).toBe("all");
  });

  it("nothing: none of the earlier messages, and no summary asked for", () => {
    expect(restoring(long, summary, "nothing")).toEqual({ now: "ready", history: [], summarised: false });
    expect(restoring(long, null, "nothing")).toEqual({ now: "ready", history: [], summarised: false });
    expect(fallsBackToSummary(long, "nothing")).toBe(false);
    expect(whatClaudeHas(long, summary, "nothing")).toBe("none");
  });
});
