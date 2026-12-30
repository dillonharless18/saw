import type { TokenUse } from "../model/usage";
import type { Verdict } from "./judging";
import { REQUESTS } from "./requests";
import type { Kept, KeptResult, KeptStart } from "./requestsRun";

const ANSWER_SHOWN = 2_000;

interface Column {
  commit: string;
  model: string;
  effort: string;
}

const columnKey = ({ commit, model, effort }: Column) => `${commit} ${model} ${effort}`;

const escaped = (text: string) => text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

export const dollars = (amount: number) => `$${amount.toFixed(amount < 1 ? 3 : 2)}`;

function columnsOf(results: readonly KeptResult[]): Column[] {
  const seen = new Map<string, Column>();
  for (const { commit, model, effort } of results) seen.set(columnKey({ commit, model, effort }), { commit, model, effort });
  return [...seen.values()];
}

const VERDICT_CLASS: Record<Verdict, string> = {
  passed: "passed",
  failed: "failed",
  "listen to this one": "yours",
  "read this one": "yours",
  "look at this one": "yours",
  "left for you": "left",
  "stopped at the limit": "left",
  "did not finish": "failed",
};

const songLink = (song: string | null, words: string) => (song === null ? "" : ` <a href="songs/${escaped(song)}.saw">${words}</a>`);

const pictureLink = (picture: string | null) => (picture === null ? "" : ` <a href="pictures/${escaped(picture)}.png">picture</a>`);

function cell(result: KeptResult | undefined): string {
  if (result === undefined) return `<td class="notrun">not run</td>`;
  const cost = result.dollars > 0 ? ` <span class="cost">${dollars(result.dollars)}</span>` : "";
  return `<td class="${VERDICT_CLASS[result.verdict]}"><a href="#${anchorOf(result)}">${escaped(result.verdict)}</a>${cost}${songLink(result.songAfter, "after")}</td>`;
}

const anchorOf = ({ commit, model, effort, number }: Pick<KeptResult, "commit" | "model" | "effort" | "number">) => `r-${commit}-${model}-${effort}-${number}`;

const matching = (results: readonly KeptResult[], column: Column, number: number) =>
  results.find((result) => columnKey(result) === columnKey(column) && result.number === number);

function totalsRow(results: readonly KeptResult[], columns: readonly Column[]): string {
  const cells = columns.map((column) => {
    const ofColumn = results.filter((result) => columnKey(result) === columnKey(column));
    const count = (verdict: Verdict) => ofColumn.filter((result) => result.verdict === verdict).length;
    const yours = ofColumn.filter((result) => VERDICT_CLASS[result.verdict] === "yours").length;
    const total = ofColumn.reduce((sum, result) => sum + result.dollars, 0);
    return `<td><strong>${dollars(total)}</strong><br>${count("passed")} passed, ${count("failed") + count("did not finish")} failed, ${yours} for you to judge</td>`;
  });
  return `<tr class="totals"><th>Total</th>${cells.join("")}</tr>`;
}

function table(results: readonly KeptResult[], columns: readonly Column[]): string {
  const head = columns.map(({ commit, model, effort }) => `<th>${escaped(model)}<br><small>effort ${escaped(effort)}, build ${escaped(commit)}</small></th>`).join("");
  const rows = REQUESTS.map((request) => {
    const cells = columns.map((column) => cell(matching(results, column, request.number))).join("");
    return `<tr><th class="request">${request.number}. ${escaped(request.firstly === undefined ? request.words : `${request.firstly} … then: ${request.words}`)}</th>${cells}</tr>`;
  });
  return `<table><thead><tr><th>Request</th>${head}</tr></thead><tbody>${rows.join("")}${totalsRow(results, columns)}</tbody></table>`;
}

const TOKEN_WORDS: Record<keyof TokenUse, string> = {
  input: "sent fresh",
  cacheWritten5m: "written to the 5-minute cache",
  cacheWritten1h: "written to the 1-hour cache",
  cacheRead: "read from the cache",
  output: "written and thought by Claude",
};

const tokensInWords = (tokens: TokenUse) =>
  (Object.keys(TOKEN_WORDS) as (keyof TokenUse)[]).map((kind) => `${tokens[kind].toLocaleString("en-US")} ${TOKEN_WORDS[kind]}`).join(", ");

const callsInWords = (result: KeptResult) =>
  result.calls
    .flatMap((call) => call.toolCalls.map((tool) => tool.name))
    .map(escaped)
    .join(", ") || "none";

function details(result: KeptResult): string {
  const checks = result.checks.map(({ what, held }) => `<li class="${held ? "held" : "missed"}">${held ? "✓" : "✗"} ${escaped(what)}</li>`).join("");
  const answer = result.answer.length > ANSWER_SHOWN ? `${result.answer.slice(0, ANSWER_SHOWN)}…` : result.answer;
  const standIn = result.standIn === null ? "" : `<p><em>Stand-in:</em> ${escaped(result.standIn)}</p>`;
  return `<section id="${anchorOf(result)}"><h3>${result.number}. ${escaped(result.words)} <small>${escaped(result.model)}, build ${escaped(result.commit)}</small></h3>
<p><strong>${escaped(result.verdict)}</strong>, ${dollars(result.dollars)}, ${(result.ms / 1000).toFixed(0)} s, ${result.cardsAccepted} card(s) accepted.${songLink(result.songAfter, "Song after")}${pictureLink(result.picture)}</p>${standIn}
<ul>${checks}</ul>
<p><em>Tools Claude called:</em> ${callsInWords(result)}</p>
<p><em>Tokens:</em> ${tokensInWords(result.tokens)}</p>
<details><summary>Claude's answer</summary><pre>${escaped(answer)}</pre></details></section>`;
}

const STYLE = `body{font:15px/1.45 -apple-system,system-ui,sans-serif;margin:2em;max-width:80em}table{border-collapse:collapse}th,td{border:1px solid #ccc;padding:.35em .5em;vertical-align:top;text-align:left}th.request{font-weight:normal;max-width:28em}.passed{background:#e6f4e6}.failed{background:#fbe3e3}.yours{background:#fff6d6}.left,.notrun{background:#eee;color:#555}.cost{color:#555}.totals td{background:#f6f6f6}li.missed{color:#a00}pre{white-space:pre-wrap}`;

const startOf = (kept: readonly Kept[]) => kept.find((each): each is KeptStart => each.kind === "start");

export function reportPage(kept: readonly Kept[], why: string): string {
  const results = kept.filter((each): each is KeptResult => each.kind === "result").sort((a, b) => a.number - b.number);
  const columns = columnsOf(results);
  const start = startOf(kept);
  const before = start === undefined ? "" : `<p>Every request started from the same song: <a href="songs/${escaped(start.song)}.saw">${escaped(start.song)}</a>. Open it, or any song after, in SAW with File ▸ Open; they are in this folder's <code>songs</code>.</p>`;
  return `<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>The 20 requests</title><style>${STYLE}</style></head><body>
<h1>The 20 requests</h1>
<p>The run ended because ${escaped(why)}. Each request was sent on a fresh chat, on a fresh copy of the song. "Passed" and "failed" are what SAW Check could check by itself; it never judges whether the music is good, so a musical request that passed its checks says "listen to this one".</p>
${before}
${table(results, columns)}
<h2>Each request</h2>
${results.map(details).join("\n")}
</body></html>
`;
}
