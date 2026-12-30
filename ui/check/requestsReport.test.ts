import { describe, expect, it } from "vitest";

import { NO_TOKENS } from "../model/usage";
import type { KeptResult } from "./requestsRun";
import { reportPage } from "./requestsReport";

const result = (more: Partial<KeptResult>): KeptResult => ({
  kind: "result",
  commit: "aaaaaaa",
  model: "claude-sonnet-5-6",
  effort: "medium",
  number: 1,
  words: "make the bass a bit quieter",
  finished: true,
  verdict: "passed",
  checks: [{ what: "the Bass fader went down", held: true }],
  answer: "I turned the Bass down.",
  calls: [],
  earlierCalls: [],
  dollars: 0.1234,
  tokens: NO_TOKENS,
  cardsAccepted: 0,
  songAfter: "aaaaaaa_claude-sonnet-5-6_medium_01-after",
  picture: "aaaaaaa_claude-sonnet-5-6_medium_01",
  standIn: null,
  ms: 12_000,
  ...more,
});

describe("the report page", () => {
  it("puts each request on a row and each build and model in a column, with the verdict, the cost and the song after", () => {
    const page = reportPage([result({}), result({ commit: "bbbbbbb", dollars: 0.05, verdict: "failed" })], "every request has run on every model");

    expect(page).toContain("<th>claude-sonnet-5-6<br><small>effort medium, build aaaaaaa</small></th>");
    expect(page).toContain("<th>claude-sonnet-5-6<br><small>effort medium, build bbbbbbb</small></th>");
    expect(page).toContain(`href="songs/aaaaaaa_claude-sonnet-5-6_medium_01-after.saw"`);
    expect(page).toContain("$0.123");
    expect(page).toContain("1 passed, 0 failed");
    expect(page).toContain("0 passed, 1 failed");
  });

  it("shows a request a column never ran as not run", () => {
    expect(reportPage([result({})], "the limit of $1 is reached")).toContain(`<td class="notrun">not run</td>`);
  });

  it("writes Claude's words as text, never as part of the page", () => {
    const page = reportPage([result({ answer: "<script>alert(1)</script>", checks: [{ what: "<b>", held: false }] })], "done");

    expect(page).not.toContain("<script>alert");
    expect(page).toContain("&lt;script&gt;");
  });

  it("speaks of requests and velocity, as the user does", () => {
    const page = reportPage([result({})], "done");

    expect(page).not.toMatch(/\bprompt|\bloudness|\basks?\b/i);
  });
});
