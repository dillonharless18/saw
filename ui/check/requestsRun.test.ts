import { describe, expect, it } from "vitest";

import type { CreateProvider } from "../model/askingAsKept";
import { CLAUDE_HAIKU_5_5, CLAUDE_SONNET_5_6 } from "../model/claudeModels";
import type { ModelProvider } from "../model/provider";
import { createFakeBridge } from "../testing/fakeBridge";
import { project } from "../testing/rollFixture";
import { callOn, spends } from "../testing/scriptedProvider";
import { createCheckProvider } from "./checkCopy";
import type { CallRecord } from "./recordingProvider";
import { REQUESTS } from "./requests";
import { type Kept, type KeptResult, oneLife, type PageMaker, REPORT_PAGE, type RequestsCore, type RequestsPlan, resultName, START_KEPT } from "./requestsRun";
import { START_SONG } from "./songForRequests";

const KEY = "sk-ant-made-up-for-this-test-0123456789";
const BUILD_BEFORE = "aaaaaaa1111";
const BUILD_AFTER = "bbbbbbb2222";
const A_CALL_COSTS = 0.02;

const planOf = (more: Partial<RequestsPlan> = {}): RequestsPlan => ({ runId: "run-1", models: [CLAUDE_HAIKU_5_5], effort: "low", limitDollars: 100, ...more });

function fakeFolder(plan: RequestsPlan, key: string | null) {
  const files = new Map<string, string>();
  const folder = {
    files,
    plan,
    doneCalls: 0,
    happened: [] as string[],
    keptNamed: (name: string) => JSON.parse(files.get(`kept/${name}`) ?? "null") as Kept | null,
    results: () => [...files].filter(([name]) => name.startsWith("kept/")).map(([, text]) => JSON.parse(text) as Kept).filter((kept): kept is KeptResult => kept.kind === "result"),
  };
  const core: RequestsCore = {
    key: async () => key,
    plan: async () => JSON.stringify(folder.plan),
    kept: async () => [...files].filter(([name]) => name.startsWith("kept/")).sort(([a], [b]) => a.localeCompare(b)).map(([, text]) => text),
    keep: async (name, text) => void files.set(`kept/${name}`, text),
    writePage: async (name, page) => void files.set(`page/${name}`, page),
    songs: async () => [...files.keys()].filter((name) => name.startsWith("song/")).map((name) => name.slice("song/".length)),
    save: async (name) => {
      folder.happened.push(`saved ${name}`);
      const project = await bridge.getProject();
      files.set(`song/${name}`, JSON.stringify({ project, chats: bridge.chatSaves }));
      return { project, name };
    },
    keepPicture: async (name) => {
      files.set(`picture/${name}`, "png");
      return { width: 1, height: 1 };
    },
    done: async () => void (folder.doneCalls += 1),
  };
  const bridge = createFakeBridge(project);
  bridge.pluginsView = { scanning: false, found: [{ id: "au:aumu:dls :appl", name: "DLSMusicDevice", maker: "Apple" }], effects: [], notRunning: [] };
  return { folder, core, bridge };
}

type Folder = ReturnType<typeof fakeFolder>;

const readProfile = async () => {
  throw new Error("not read in this test");
};

function chattingPage(given: { key: string | null; createProvider: CreateProvider }) {
  let busy = false;
  return {
    isDrawn: () => true,
    busy: () => busy,
    accept: () => false,
    reload: () => {},
    send: (words: string) => {
      busy = true;
      const provider = given.createProvider(given.key ?? "", readProfile);
      void (async () => {
        const events = provider.streamTurn({ system: "the system prompt", tools: [], messages: [{ role: "user", text: words }] });
        for await (const event of events) if (event.type === "turn") return;
      })()
        .catch(() => {})
        .finally(() => (busy = false));
    },
  };
}

function noted(page: ReturnType<typeof chattingPage>, happened: string[]): ReturnType<typeof chattingPage> {
  return {
    ...page,
    send: (words) => {
      happened.push(`sent ${words}`);
      page.send(words);
    },
  };
}

const claudeSpending: (keysSeen: string[]) => CreateProvider = (keysSeen) => (apiKey) => {
  keysSeen.push(apiKey);
  const provider: ModelProvider = {
    async *streamTurn() {
      yield* spends([callOn({ cacheRead: 100_000, output: 1_000 }, CLAUDE_SONNET_5_6)], "Here is what I did: 1 5 6m 4.");
    },
  };
  return provider;
};

function makerFor({ core, bridge, folder }: Folder, builtFrom: string, claude: CreateProvider = createCheckProvider): PageMaker {
  return {
    core,
    builtFrom,
    claude,
    scripted: createCheckProvider,
    mount: (key, createProvider) => ({
      core,
      page: noted(chattingPage({ key, createProvider }), folder.happened),
      bridge,
      show: () => {},
      wait: () => new Promise((resolve) => setTimeout(resolve, 0)),
      now: () => 0,
      opened: Promise.resolve(),
    }),
  };
}

async function livesUntilDone(maker: PageMaker, most = 200): Promise<number> {
  for (let life = 1; life <= most; life += 1) if ((await oneLife(maker)) === "done") return life;
  throw new Error(`not done after ${most} lives`);
}

describe("SAW Check running the 20 requests", () => {
  it("makes the song first, runs every request on every model on a page of its own, then writes the report and quits", async () => {
    const folder = fakeFolder(planOf({ models: [CLAUDE_HAIKU_5_5, CLAUDE_SONNET_5_6] }), null);

    const lives = await livesUntilDone(makerFor(folder, BUILD_BEFORE));

    expect(lives).toBe(1 + 40 + 1);
    expect(folder.folder.keptNamed(START_KEPT)?.kind).toBe("start");
    expect(folder.folder.results()).toHaveLength(40);
    expect(folder.folder.results().every((result) => result.finished)).toBe(true);
    expect(folder.folder.files.get(`page/${REPORT_PAGE}`)).toContain("every request has run on every model");
    expect(folder.folder.doneCalls).toBe(1);
  }, 60_000);

  it("keeps the song after each request and a picture, for the user to open and look at", async () => {
    const folder = fakeFolder(planOf(), null);

    await livesUntilDone(makerFor(folder, BUILD_BEFORE));
    const first = folder.folder.keptNamed(resultName(BUILD_BEFORE, CLAUDE_HAIKU_5_5, "low", 1)) as KeptResult;

    expect(folder.folder.files.has(`song/${START_SONG}`)).toBe(true);
    expect(first.songAfter).toBe(`${resultName(BUILD_BEFORE, CLAUDE_HAIKU_5_5, "low", 1)}-after`);
    expect(folder.folder.files.has(`song/${first.songAfter}`)).toBe(true);
    expect(folder.folder.files.has(`picture/${first.picture}`)).toBe(true);
  }, 60_000);

  it("puts each request's chat in a song of its own, never in the start song, so every request starts on a fresh chat", async () => {
    const folder = fakeFolder(planOf(), null);

    await livesUntilDone(makerFor(folder, BUILD_BEFORE));
    const savedOrSent = folder.folder.happened;
    const first = resultName(BUILD_BEFORE, CLAUDE_HAIKU_5_5, "low", 1);

    expect(savedOrSent.filter((event) => event === `saved ${START_SONG}`)).toHaveLength(1);
    expect(savedOrSent.slice(1, 4)).toEqual([`saved ${first}-after`, `sent ${REQUESTS[0]!.words}`, `saved ${first}-after`]);
  }, 60_000);

  it("leaves request 9 for the user by name, sending nothing", async () => {
    const folder = fakeFolder(planOf(), null);

    await livesUntilDone(makerFor(folder, BUILD_BEFORE));
    const ninth = folder.folder.keptNamed(resultName(BUILD_BEFORE, CLAUDE_HAIKU_5_5, "low", 9)) as KeptResult;

    expect(ninth.verdict).toBe("left for you");
    expect(ninth.calls).toEqual([]);
  }, 60_000);

  it("an interrupted run keeps what it finished, and the next run goes on from there, counting what the broken-off request had spent", async () => {
    const folder = fakeFolder(planOf(), KEY);
    const keysSeen: string[] = [];
    const maker = makerFor(folder, BUILD_BEFORE, claudeSpending(keysSeen));
    for (let life = 0; life < 4; life += 1) await oneLife(maker);
    const brokenOff: CallRecord = { runId: "run-1", toolResultsSent: [], toolCalls: [], text: "", stop: "tools", failure: null, usage: [], tokens: { input: 0, cacheWritten5m: 0, cacheWritten1h: 0, cacheRead: 0, output: 0 }, dollars: 0.5 };
    await folder.core.keep(resultName(BUILD_BEFORE, CLAUDE_HAIKU_5_5, "low", 4), JSON.stringify({ ...(folder.folder.keptNamed(resultName(BUILD_BEFORE, CLAUDE_HAIKU_5_5, "low", 3)) as KeptResult), number: 4, finished: false, calls: [brokenOff], earlierCalls: [] }));
    const askedBefore = keysSeen.length;

    await livesUntilDone(makerFor(folder, BUILD_BEFORE, claudeSpending(keysSeen)));
    const fourth = folder.folder.keptNamed(resultName(BUILD_BEFORE, CLAUDE_HAIKU_5_5, "low", 4)) as KeptResult;

    expect(askedBefore).toBe(4);
    expect(keysSeen.length - askedBefore).toBe(REQUESTS.length - 3 - 1);
    expect(fourth.finished).toBe(true);
    expect(fourth.earlierCalls).toEqual([brokenOff]);
    expect(fourth.dollars).toBeCloseTo(0.5 + A_CALL_COSTS, 5);
  }, 60_000);

  it("stops at the limit the user gave, and the report says so", async () => {
    const folder = fakeFolder(planOf({ limitDollars: 0.05 }), KEY);

    await livesUntilDone(makerFor(folder, BUILD_BEFORE, claudeSpending([])));
    const ran = folder.folder.results();

    expect(ran.map((result) => result.number)).toEqual([1, 2, 3]);
    expect(ran.map((result) => result.verdict).at(-1)).toBe("stopped at the limit");
    expect(ran.at(-1)?.finished).toBe(false);
    expect(folder.folder.files.get(`page/${REPORT_PAGE}`)).toContain("the limit of $0.05 is reached");
  }, 60_000);

  it("hands the key to Claude alone: it is in no file the run writes", async () => {
    const folder = fakeFolder(planOf(), KEY);
    const keysSeen: string[] = [];

    await livesUntilDone(makerFor(folder, BUILD_BEFORE, claudeSpending(keysSeen)));

    expect(keysSeen.length).toBeGreaterThan(0);
    expect(keysSeen.every((key) => key === KEY)).toBe(true);
    expect(folder.folder.files.size).toBeGreaterThan(40);
    for (const [name, text] of folder.folder.files) expect(text.includes(KEY), name).toBe(false);
  }, 60_000);

  it("names the build each result came from, so a run on a second build lies beside the first in the report", async () => {
    const folder = fakeFolder(planOf(), null);

    await livesUntilDone(makerFor(folder, BUILD_BEFORE));
    await livesUntilDone(makerFor(folder, BUILD_AFTER));
    const page = folder.folder.files.get(`page/${REPORT_PAGE}`) ?? "";

    expect(new Set(folder.folder.results().map((result) => result.commit))).toEqual(new Set([BUILD_BEFORE, BUILD_AFTER]));
    expect(page).toContain(`build ${BUILD_BEFORE}`);
    expect(page).toContain(`build ${BUILD_AFTER}`);
  }, 120_000);

  it("prices each request from what Claude reported, by kind of token", async () => {
    const folder = fakeFolder(planOf(), KEY);

    await livesUntilDone(makerFor(folder, BUILD_BEFORE, claudeSpending([])));
    const first = folder.folder.keptNamed(resultName(BUILD_BEFORE, CLAUDE_HAIKU_5_5, "low", 1)) as KeptResult;

    expect(first.tokens).toEqual({ input: 0, cacheWritten5m: 0, cacheWritten1h: 0, cacheRead: 100_000, output: 1_000 });
    expect(first.dollars).toBeCloseTo(A_CALL_COSTS, 5);
  }, 60_000);

  it("refuses a run with no plan, writing a report that says why", async () => {
    const folder = fakeFolder(planOf(), null);
    folder.core.plan = async () => null;

    await livesUntilDone(makerFor(folder, BUILD_BEFORE));

    expect(folder.folder.files.get(`page/${REPORT_PAGE}`)).toContain("run-claude-requests.sh");
    expect(folder.folder.doneCalls).toBe(1);
  });
});
