import type { Bridge, NamedProject, ProjectView } from "../bridge";
import type { CreateProvider } from "../model/askingAsKept";
import { CLAUDE_MODELS, type ClaudeModel } from "../model/brain";
import type { Effort } from "../model/providerProfile";
import { NO_TOKENS, type TokenUse } from "../model/usage";
import { failureOf, type PictureSize } from "./checkRun";
import type { Check, Seen, Verdict } from "./judging";
import { type CallRecord, dollarsOf, LIMIT_REACHED, type Recorder, recorder } from "./recordingProvider";
import { LAYOUT_ASKED, REQUESTS, type Request } from "./requests";
import { reportPage } from "./requestsReport";
import { type Snapshot, snapshotOf } from "./snapshot";
import { START_SONG, songForRequests } from "./songForRequests";
import { edited, sure } from "./steps";

export const REQUESTS_SCRIPT = "requests";
export const PLAN = "requests-plan";
export const REPORT_PAGE = "report";
export const START_KEPT = "start";
export const UNKNOWN_BUILD = "unknown-build";
export const REPLY_MS = 5 * 60_000;
const REPLY_STARTS_WITHIN_MS = 10_000;
const SETTLED_FOR_MS = 1_500;
const CARD_SETTLES_WITHIN_MS = 10_000;
const MOST_CARDS = 6;
const OPENS_WITHIN_MS = 60_000;
const DRAWN_AFTER_OPENING_MS = 2_000;
const LOOK_EVERY_MS = 100;

export interface RequestsPlan {
  runId: string;
  models: ClaudeModel[];
  effort: Effort;
  limitDollars: number;
}

export interface KeptResult {
  kind: "result";
  commit: string;
  model: string;
  effort: string;
  number: number;
  words: string;
  finished: boolean;
  verdict: Verdict;
  checks: Check[];
  answer: string;
  calls: CallRecord[];
  earlierCalls: CallRecord[];
  dollars: number;
  tokens: TokenUse;
  cardsAccepted: number;
  songAfter: string | null;
  picture: string | null;
  standIn: string | null;
  ms: number;
}

export interface KeptStart {
  kind: "start";
  song: string;
  snapshot: Snapshot;
}

export type Kept = KeptResult | KeptStart;

export interface RequestsCore {
  key: () => Promise<string | null>;
  plan: () => Promise<string | null>;
  kept: () => Promise<string[]>;
  keep: (name: string, text: string) => Promise<void>;
  writePage: (name: string, page: string) => Promise<void>;
  songs: () => Promise<string[]>;
  save: (name: string) => Promise<NamedProject>;
  keepPicture: (name: string) => Promise<PictureSize>;
  done: () => Promise<void>;
}

export interface RequestsPage {
  isDrawn: () => boolean;
  busy: () => boolean;
  send: (words: string) => void;
  accept: () => boolean;
  reload: () => void;
}

export interface Next {
  model: ClaudeModel;
  request: Request;
  earlierCalls: CallRecord[];
}

export type Life =
  | { kind: "makeTheSong" }
  | { kind: "request"; plan: RequestsPlan; next: Next; spentBefore: number; key: string | null; commit: string }
  | { kind: "finished"; why: string; kept: Kept[]; commit: string };

const isModel = (model: unknown): model is ClaudeModel => CLAUDE_MODELS.includes(model as ClaudeModel);
const EFFORTS: readonly Effort[] = ["low", "medium", "high"];

export function planOf(text: string | null): RequestsPlan {
  sure(text !== null, `there is no ${PLAN}.json in the folder: run SAW Check's requests through scripts/run-claude-requests.sh`);
  const plan = JSON.parse(text) as Partial<RequestsPlan>;
  sure(typeof plan.runId === "string" && plan.runId !== "", "the plan names no run");
  sure(Array.isArray(plan.models) && plan.models.length > 0 && plan.models.every(isModel), `the plan's models must be among ${CLAUDE_MODELS.join(", ")}`);
  sure(EFFORTS.includes(plan.effort as Effort), `the plan's effort must be one of ${EFFORTS.join(", ")}`);
  sure(typeof plan.limitDollars === "number" && plan.limitDollars > 0, "the plan's limit must be a number of dollars above 0");
  return plan as RequestsPlan;
}

export const commitOf = (builtFrom: string) => (/^[0-9a-f]{7,40}$/.test(builtFrom) ? builtFrom : UNKNOWN_BUILD);

const twoDigits = (number: number) => String(number).padStart(2, "0");

export const resultName = (commit: string, model: string, effort: string, number: number) => `${commit}_${model}_${effort}_${twoDigits(number)}`;

export const keptOf = (texts: readonly string[]): Kept[] => texts.map((text) => JSON.parse(text) as Kept);

export const resultsIn = (kept: readonly Kept[]): KeptResult[] => kept.filter((each): each is KeptResult => each.kind === "result");

const resultFor = (results: readonly KeptResult[], commit: string, model: string, effort: string, number: number) =>
  results.find((result) => result.commit === commit && result.model === model && result.effort === effort && result.number === number);

export function nextToRun(plan: RequestsPlan, commit: string, results: readonly KeptResult[]): Next | null {
  for (const model of plan.models) {
    for (const request of REQUESTS) {
      const kept = resultFor(results, commit, model, plan.effort, request.number);
      if (kept?.finished === true) continue;
      return { model, request, earlierCalls: kept === undefined ? [] : [...kept.earlierCalls, ...kept.calls] };
    }
  }
  return null;
}

export const spentInRun = (results: readonly KeptResult[], runId: string) =>
  dollarsOf(results.flatMap((result) => [...result.earlierCalls, ...result.calls]).filter((call) => call.runId === runId));

export async function lifeOf(core: RequestsCore, builtFrom: string): Promise<Life> {
  const commit = commitOf(builtFrom);
  const plan = planOf(await core.plan());
  if (!(await core.songs()).includes(START_SONG)) return { kind: "makeTheSong" };
  const kept = keptOf(await core.kept());
  const results = resultsIn(kept);
  const next = nextToRun(plan, commit, results);
  if (next === null) return { kind: "finished", why: "every request has run on every model", kept, commit };
  const spentBefore = spentInRun(results, plan.runId);
  if (spentBefore >= plan.limitDollars) return { kind: "finished", why: `the limit of $${plan.limitDollars} is reached`, kept, commit };
  return { kind: "request", plan, next, spentBefore, key: await core.key(), commit };
}

export interface RequestsShell {
  core: RequestsCore;
  page: RequestsPage;
  bridge: Bridge;
  show: (project: ProjectView) => void;
  wait: (ms: number) => Promise<void>;
  now: () => number;
  opened: Promise<void>;
}

async function waitFor(shell: RequestsShell, what: string, test: () => boolean, ms: number): Promise<boolean> {
  for (let waited = 0; waited < ms; waited += LOOK_EVERY_MS) {
    if (test()) return true;
    await shell.wait(LOOK_EVERY_MS);
  }
  if (test()) return true;
  throw new Error(`${what}: not within ${ms / 1000} s`);
}

async function settled(shell: RequestsShell, recorder: Recorder, callsAtSend: number): Promise<void> {
  const started = () => shell.page.busy() || recorder.calls().length > callsAtSend;
  await waitFor(shell, "Claude started answering", started, REPLY_STARTS_WITHIN_MS);
  const quiet = () => !shell.page.busy() && recorder.inFlight() === 0;
  let quietFor = 0;
  for (let waited = 0; waited < REPLY_MS; waited += LOOK_EVERY_MS) {
    quietFor = quiet() ? quietFor + LOOK_EVERY_MS : 0;
    if (quietFor >= SETTLED_FOR_MS) return;
    await shell.wait(LOOK_EVERY_MS);
  }
  throw new Error(`Claude had not finished within ${REPLY_MS / 60_000} minutes`);
}

async function answer(shell: RequestsShell, recorder: Recorder, words: string): Promise<void> {
  const callsAtSend = recorder.calls().length;
  shell.page.send(words);
  await settled(shell, recorder, callsAtSend);
}

async function snapshotNow(shell: RequestsShell): Promise<Snapshot> {
  const [project, click] = await Promise.all([shell.bridge.getProject(), shell.bridge.clickSound()]);
  return snapshotOf(project, click.volume);
}

async function cardsAccepted(shell: RequestsShell): Promise<number> {
  let accepted = 0;
  while (accepted < MOST_CARDS) {
    const open = (await shell.bridge.getProject()).proposal;
    if (open === null || !shell.page.accept()) return accepted;
    accepted += 1;
    let now: typeof open | null = open;
    for (let waited = 0; waited < CARD_SETTLES_WITHIN_MS && now?.id === open.id; waited += LOOK_EVERY_MS) {
      await shell.wait(LOOK_EVERY_MS);
      now = (await shell.bridge.getProject()).proposal;
    }
  }
  return accepted;
}

async function withoutTracksAdded(shell: RequestsShell, before: Snapshot): Promise<void> {
  const project = await shell.bridge.getProject();
  const kept = new Set(before.tracks.map((track) => track.id));
  for (const track of project.tracks.filter((each) => !kept.has(each.id))) await edited(shell, { type: "removeTrack", trackId: track.id });
}

async function layoutWasSaved(shell: RequestsShell): Promise<boolean> {
  return shell.bridge.deleteLayout(LAYOUT_ASKED).then(
    () => true,
    () => false,
  );
}

const answerOf = (calls: readonly CallRecord[]) =>
  calls
    .map((call) => call.text.trim())
    .filter((text) => text !== "")
    .join("\n\n");

const tokensOf = (calls: readonly CallRecord[]): TokenUse =>
  calls.reduce(
    (total, { tokens }) => ({
      input: total.input + tokens.input,
      cacheWritten5m: total.cacheWritten5m + tokens.cacheWritten5m,
      cacheWritten1h: total.cacheWritten1h + tokens.cacheWritten1h,
      cacheRead: total.cacheRead + tokens.cacheRead,
      output: total.output + tokens.output,
    }),
    NO_TOKENS,
  );

const stoppedAtTheLimit = (calls: readonly CallRecord[]) => calls.some((call) => call.failure === LIMIT_REACHED);

interface Trying {
  commit: string;
  effort: Effort;
  next: Next;
}

export function resultOf({ commit, effort, next }: Trying, calls: readonly CallRecord[], outcome: Partial<KeptResult>): KeptResult {
  const all = [...next.earlierCalls, ...calls];
  return {
    kind: "result",
    commit,
    model: next.model,
    effort,
    number: next.request.number,
    words: next.request.firstly === undefined ? next.request.words : `${next.request.firstly} … then: ${next.request.words}`,
    finished: false,
    verdict: "did not finish",
    checks: [],
    answer: answerOf(calls),
    calls: [...calls],
    earlierCalls: next.earlierCalls,
    dollars: dollarsOf(all),
    tokens: tokensOf(all),
    cardsAccepted: 0,
    songAfter: null,
    picture: null,
    standIn: next.request.standIn ?? null,
    ms: 0,
    ...outcome,
  };
}

const keptText = (kept: Kept) => JSON.stringify(kept, null, 2);

export async function keepTrying(core: RequestsCore, trying: Trying, calls: readonly CallRecord[]): Promise<void> {
  await core.keep(resultName(trying.commit, trying.next.model, trying.effort, trying.next.request.number), keptText(resultOf(trying, calls, {})));
}

async function seenAfter(shell: RequestsShell, recorder: Recorder, request: Request, before: Snapshot): Promise<Seen> {
  await answer(shell, recorder, request.words);
  const answered = await snapshotNow(shell);
  const accepted = await cardsAccepted(shell);
  const after = await snapshotNow(shell);
  const layoutSaved = request.afterwards === "layoutLookedForAndDeleted" && (await layoutWasSaved(shell));
  return { before, answered, after, cardsAccepted: accepted, answer: answerOf(recorder.calls()), layoutSaved };
}

async function putBack(shell: RequestsShell, request: Request, before: Snapshot): Promise<void> {
  if (request.afterwards !== "clickPutBack") return;
  const click = await shell.bridge.clickSound();
  await shell.bridge.setClickSound({ ...click, volume: before.clickVolume });
}

async function beforeTheRequest(shell: RequestsShell, recorder: Recorder, request: Request): Promise<Snapshot> {
  const start = await snapshotNow(shell);
  if (request.firstly === undefined) return start;
  await answer(shell, recorder, request.firstly);
  await cardsAccepted(shell);
  await withoutTracksAdded(shell, start);
  return snapshotNow(shell);
}

async function played(shell: RequestsShell, recorder: Recorder, trying: Trying): Promise<Partial<KeptResult>> {
  const { request } = trying.next;
  if (request.leftForTheUser !== undefined) return { finished: true, verdict: "left for you", checks: [{ what: request.leftForTheUser, held: true }] };
  const before = await beforeTheRequest(shell, recorder, request);
  const seen = await seenAfter(shell, recorder, request, before);
  await putBack(shell, request, before);
  if (stoppedAtTheLimit(recorder.calls())) return { verdict: "stopped at the limit", cardsAccepted: seen.cardsAccepted };
  const judged = request.judge(seen);
  return { finished: true, verdict: judged.verdict, checks: judged.checks, cardsAccepted: seen.cardsAccepted };
}

const songAfterOf = (name: string) => `${name}-after`;

async function keptAfterwards(shell: RequestsShell, name: string): Promise<Partial<KeptResult>> {
  const kept: Partial<KeptResult> = {};
  await shell.core.keepPicture(name).then(
    () => (kept.picture = name),
    () => {},
  );
  await shell.core.save(songAfterOf(name)).then(
    () => (kept.songAfter = songAfterOf(name)),
    () => {},
  );
  return kept;
}

export async function playRequest(shell: RequestsShell, recorder: Recorder, trying: Trying): Promise<KeptResult> {
  const started = shell.now();
  await shell.opened;
  await shell.wait(DRAWN_AFTER_OPENING_MS);
  await waitFor(shell, "the start song open and the chat drawn", shell.page.isDrawn, OPENS_WITHIN_MS);
  await shell.bridge.setBrain({ provider: "anthropic", model: trying.next.model, effort: trying.effort });
  const name = resultName(trying.commit, trying.next.model, trying.effort, trying.next.request.number);
  const sends = trying.next.request.leftForTheUser === undefined;
  if (sends) await shell.core.save(songAfterOf(name));
  const outcome = await played(shell, recorder, trying).catch((error: unknown): Partial<KeptResult> => ({ verdict: "did not finish", checks: [{ what: failureOf(error), held: false }] }));
  const afterwards = sends ? await keptAfterwards(shell, name) : {};
  const result = resultOf(trying, recorder.calls(), { ...outcome, ...afterwards, ms: shell.now() - started });
  await shell.core.keep(name, keptText(result));
  return result;
}

export async function makeTheSong(shell: Pick<RequestsShell, "core" | "bridge" | "show" | "wait">): Promise<void> {
  await songForRequests(shell);
  const [project, click] = await Promise.all([shell.bridge.getProject(), shell.bridge.clickSound()]);
  const start: KeptStart = { kind: "start", song: START_SONG, snapshot: snapshotOf(project, click.volume) };
  await shell.core.save(START_SONG);
  await shell.core.keep(START_KEPT, keptText(start));
}

export async function finish(core: RequestsCore, why: string, kept: readonly Kept[]): Promise<void> {
  try {
    await core.writePage(REPORT_PAGE, reportPage(kept, why));
  } finally {
    await core.done();
  }
}

export interface PageMaker {
  core: RequestsCore;
  builtFrom: string;
  claude: CreateProvider;
  scripted: CreateProvider;
  mount: (key: string | null, createProvider: CreateProvider, opensTheStart: boolean) => RequestsShell;
}

export async function lived(maker: PageMaker, life: Life): Promise<"reload" | "done"> {
  switch (life.kind) {
    case "finished":
      await finish(maker.core, life.why, life.kept);
      return "done";
    case "makeTheSong": {
      const shell = maker.mount(null, maker.scripted, false);
      await shell.opened;
      await makeTheSong(shell);
      return "reload";
    }
    case "request": {
      const trying = { commit: life.commit, effort: life.plan.effort, next: life.next };
      const ledger = { runId: life.plan.runId, limitDollars: life.plan.limitDollars, spentBefore: life.spentBefore };
      const watching = recorder(life.key === null ? maker.scripted : maker.claude, ledger, (calls) => void keepTrying(maker.core, trying, calls).catch(() => {}));
      await playRequest(maker.mount(life.key, watching.createProvider, true), watching, trying);
      return "reload";
    }
  }
}

export async function oneLife(maker: PageMaker): Promise<"reload" | "done"> {
  try {
    return await lived(maker, await lifeOf(maker.core, maker.builtFrom));
  } catch (error) {
    await finish(maker.core, `SAW Check could not run the requests: ${failureOf(error)}`, keptOf(await maker.core.kept().catch(() => [])));
    return "done";
  }
}
