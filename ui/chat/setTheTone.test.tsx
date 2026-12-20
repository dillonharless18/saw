import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { KeptTone, ProjectView } from "../bridge";
import type { ModelRequest, ToolCall } from "../model/provider";
import { NO_TONE_KEPT, TONE_BUSY, TONE_CANCELLED, toneBlock } from "../model/tone";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";
import { anExample, aReading } from "../testing/toneFixture";
import { smallJobsProfile, type CreateProvider } from "../model/askingAsKept";
import { LENS_SYSTEM } from "../model/lensSuggestion";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const reading = aReading({
  examples: 2,
  tempo: [{ bpm: 92, group: 0, fold: "asRead", examples: [0, 1], drums: null }],
  tempoSelected: 0,
  key: [{ root: 9, minor: true, examples: [0, 1], strength: 1.5, relativeRoot: 0 }],
  keySelected: 0,
});
const examples = [anExample(92), anExample(93)];
const kept: KeptTone = { examples, swing: null, reading };

const LENS_SUGGESTED = says('{"lenses": ["jazz", "rnb-gospel"], "why": "Swung 16ths."}');

async function renderApp(start: ProjectView, scripts: Script[], lensReplies: Script[] = [LENS_SUGGESTED]) {
  const bridge = createFakeBridge(start);
  bridge.pickedExamples = { pick: 1, names: ["Song A.mp3", "Song B.m4a"] };
  bridge.measuredExamples = examples;
  bridge.readingOf = () => reading;
  const provider = createScriptedProvider(...scripts);
  const aside = createScriptedProvider(...lensReplies);
  const createProvider: CreateProvider = (_apiKey, readProfile) => (readProfile === smallJobsProfile ? aside : provider);
  await renderLoaded(<App bridge={bridge} createProvider={createProvider} />);
  return { bridge, provider, aside, user: userEvent.setup() };
}

const toolResultsOf = (request: ModelRequest) => {
  const told = request.messages.at(-1);
  return told && "results" in told ? told.results : [];
};

const userText = (request: ModelRequest): string => {
  const message = request.messages.filter((each) => each.role === "user").at(-1);
  return message && "text" in message ? message.text : "";
};

const setTheTone = (operation: "start" | "again"): ToolCall => ({ id: `t-${operation}`, name: "set_the_tone", input: { operation } });

const theCard = () => screen.queryByRole("region", { name: "The tone" });

describe("Claude's set_the_tone", () => {
  it("start lets the user pick, measures, shows the card and tells Claude what was read, never the files' names", async () => {
    const { bridge, provider, user } = await renderApp(project, [asks(setTheTone("start")), says("The card is up.")]);

    await askClaude(user, "match these songs", "The card is up.");

    expect(bridge.pickExamplesCalls).toBe(1);
    expect(bridge.measureCalls).toHaveLength(2);
    expect(theCard()).not.toBeNull();
    const [result] = toolResultsOf(provider.requests[1]);
    expect(result.isError).toBe(false);
    expect(result.content).toContain("The tone card is showing, measured from 2 examples. Nothing has changed yet");
    expect(result.content).toContain("Selected: tempo 92 bpm (examples 1, 2); key A minor (examples 1, 2)");
    expect(result.content).not.toMatch(/Song A|Song B/);
    expect(bridge.acceptToneCalls).toEqual([]);
    expect(within(screen.getByRole("complementary", { name: "Chat" })).getByText("Measured the example songs you pick for The tone")).toBeTruthy();
  });

  it("start has Claude suggest a lens on the card, on a request of its own", async () => {
    const { aside, provider, user } = await renderApp(project, [asks(setTheTone("start")), says("The card is up.")]);

    await askClaude(user, "match these songs", "The card is up.");

    const card = within(screen.getByRole("region", { name: "The tone" }));
    expect(await card.findByRole("radio", { name: "Jazz, Claude's suggestion" })).toHaveProperty("checked", true);
    expect(aside.requests.map((request) => request.system)).toEqual([LENS_SYSTEM]);
    expect(provider.requests.map((request) => request.system)).not.toContain(LENS_SYSTEM);
  });

  it("again asks for no lens", async () => {
    const { aside, user } = await renderApp({ ...project, tone: kept }, [asks(setTheTone("again")), says("Here it is.")]);

    await askClaude(user, "show me the tone again", "Here it is.");

    expect(aside.requests).toEqual([]);
    expect(within(screen.getByRole("region", { name: "The tone" })).getByRole("combobox", { name: "Lens" })).toBeTruthy();
  });

  it("start says cancelled when the user picks no file, and nothing changes", async () => {
    const { bridge, provider, user } = await renderApp(project, [asks(setTheTone("start")), says("No files, then.")]);
    bridge.pickedExamples = null;

    await askClaude(user, "match these songs", "No files, then.");

    expect(toolResultsOf(provider.requests[1])[0].content).toBe(TONE_CANCELLED);
    expect(theCard()).toBeNull();
    expect(bridge.measureCalls).toEqual([]);
  });

  it("again shows the kept tone's card, its examples numbered, without picking", async () => {
    const { bridge, provider, user } = await renderApp({ ...project, tone: kept }, [asks(setTheTone("again")), says("Here it is.")]);

    await askClaude(user, "show me the tone again", "Here it is.");

    expect(bridge.pickExamplesCalls).toBe(0);
    expect(toolResultsOf(provider.requests[1])[0].content).toContain("The tone card is showing");
    expect(within(screen.getByRole("region", { name: "The tone" })).getAllByRole("listitem").map((item) => item.textContent)).toEqual(["Example 1", "Example 2"]);
  });

  it("again starts from what the project holds, so accepting it untouched sets the same again", async () => {
    const swung = aReading({
      ...reading,
      tempo: [
        { bpm: 92, group: 0, fold: "asRead", examples: [0, 1], drums: null },
        { bpm: 46, group: 0, fold: "half", examples: [0, 1], drums: null },
      ],
      swing: [
        { step: "1/16", percent: 58, low: 58, high: 58, examples: [0] },
        { step: "1/8", percent: 62, low: 62, high: 62, examples: [1] },
      ],
      swingSelected: null,
    });
    const held = { ...project, tempoBpm: 46, key: { root: 0, scale: "major", pitchClasses: [] }, tone: { examples, swing: { step: "1/8", percent: 62 }, reading: swung } } as ProjectView;
    const { bridge, user } = await renderApp(held, [asks(setTheTone("again")), says("Here it is.")]);
    bridge.readingOf = () => swung;

    await askClaude(user, "show me the tone again", "Here it is.");
    await user.click(within(screen.getByRole("region", { name: "The tone" })).getByRole("button", { name: "Accept" }));

    expect(bridge.acceptToneCalls).toEqual([{ tempoBpm: 46, key: { root: 0, scale: "major" }, lensChanged: false, lens: null, examples, swing: { step: "1/8", percent: 62 } }]);
  });

  it("start says SAW is busy while another file panel is up, and picks nothing", async () => {
    const { bridge, provider, user } = await renderApp(project, [asks(setTheTone("start")), says("Busy, then.")]);
    bridge.examplesPanelGate = new Promise(() => {});
    bridge.chooseFromFileMenu("setTheTone");

    await askClaude(user, "match these songs", "Busy, then.");

    expect(toolResultsOf(provider.requests[1])[0].content).toBe(TONE_BUSY);
    expect(bridge.pickExamplesCalls).toBe(1);
  });

  it("again with no tone kept says so", async () => {
    const { provider, user } = await renderApp(project, [asks(setTheTone("again")), says("There is none.")]);

    await askClaude(user, "show me the tone again", "There is none.");

    const [result] = toolResultsOf(provider.requests[1]);
    expect(result.isError).toBe(true);
    expect(result.content).toContain(NO_TONE_KEPT);
    expect(theCard()).toBeNull();
  });
});

describe("The <tone> block in the chat", () => {
  it("goes with the first message of a project that keeps a tone, and not again while it is unchanged", async () => {
    const { provider, user } = await renderApp({ ...project, tone: kept }, [says("One."), says("Two.")]);

    await askClaude(user, "first", "One.");
    await askClaude(user, "second", "Two.");

    expect(userText(provider.requests[0])).toContain(toneBlock(kept, project.tempoBpm));
    expect(userText(provider.requests[1])).not.toContain("<tone");
  });

  it("is not sent at all in a project with no tone", async () => {
    const { provider, user } = await renderApp(project, [says("One.")]);

    await askClaude(user, "first", "One.");

    expect(userText(provider.requests[0])).not.toContain("<tone");
  });

  it("goes again once the user accepts a new tone", async () => {
    const { provider, user } = await renderApp(project, [asks(setTheTone("start")), says("The card is up."), says("Two.")]);
    await askClaude(user, "match these songs", "The card is up.");

    await user.click(within(screen.getByRole("region", { name: "The tone" })).getByRole("button", { name: "Accept" }));
    await askClaude(user, "write a beat in it", "Two.");

    expect(userText(provider.requests[2])).toContain('<tone examples="2">');
  });
});
