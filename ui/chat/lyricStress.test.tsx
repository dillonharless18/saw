import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { NoteView, ProjectView } from "../bridge";
import type { ModelRequest, ToolCall } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { BRAIN_UNCACHED, CHAT_AS_BUILT, HAIKU_AT_LOW_UNCACHED, providingWithProfilesNoted } from "../testing/profilesNoted";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, callOn, createScriptedProvider, says, spends, type Script } from "../testing/scriptedProvider";
import { NOTHING_SPENT, spentAfter } from "../model/usage";
import { spentSummary } from "./spentWords";
import { STRESS_SYSTEM } from "../model/wordStress/claude";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BEAT = project.ticksPerBeat;
const sung = (noteId: number, lyric: string, startTick: number, durationTicks: number): NoteView => ({
  clipId: 1,
  noteId,
  trackId: 1,
  pitch: 64,
  startTick,
  durationTicks,
  velocity: 100,
  lyric,
});

const theSkyIsGlimmerous: ProjectView = {
  ...project,
  notes: [sung(1, "the", 0, 2 * BEAT), sung(2, "sky", 2 * BEAT, BEAT), sung(3, "glimmerousish", 3 * BEAT, BEAT)],
};

const WHOLE_TRACK = { track: "Synth", start_bar: 0, end_bar: 0, language: "en", words: "the sky glimmerousish" };
const check: ToolCall = { id: "s1", name: "check_lyric_stress", input: WHOLE_TRACK };

async function renderApp(scripts: Script[], song: ProjectView = theSkyIsGlimmerous, keptInSaw: Record<string, Record<string, string>> = {}, smallJobsCheaper = true) {
  const provider = createScriptedProvider(...scripts);
  const bridge = createFakeBridge(song);
  bridge.wordStresses = keptInSaw;
  bridge.keptSmallJobsCheaper = smallJobsCheaper;
  const { createProvider, profiles } = providingWithProfilesNoted(provider, bridge);
  await renderLoaded(<App bridge={bridge} createProvider={createProvider} />);
  return { provider, profiles, bridge, user: userEvent.setup() };
}

const toolResultOf = (request: ModelRequest) => {
  const told = request.messages.at(-1);
  return told && "results" in told ? String(told.results[0].content) : "";
};

const isStressAsk = (request: ModelRequest) => request.system === STRESS_SYSTEM;

const markedInTheRoll = () => Number(screen.getByLabelText("Piano roll").getAttribute("data-marked-notes"));

describe("Claude's lyric stress check", () => {
  it("tells Claude each mismatch and each unknown word, and marks the mismatched notes in the piano roll", async () => {
    const { provider, user } = await renderApp([asks(check), says('{"glimmerousish": "?"}'), says("The word 'the' lands on beat 1.")]);
    expect(markedInTheRoll()).toBe(0);

    await askClaude(user, "do my words sit right?", "The word 'the' lands on beat 1.");

    const told = provider.requests[2].messages.at(-1);
    expect(told).toMatchObject({ role: "toolResults", results: [{ callId: "s1", isError: false }] });
    const content = told && "results" in told ? String(told.results[0].content) : "";
    expect(content).toContain(`bar 1 beat 1 "the": weak word on the bar's first beat, held 2 beats, outweighing the stressed syllables beside it`);
    expect(content).toContain("Unknown words, not judged: glimmerousish.");
    await waitFor(() => expect(markedInTheRoll()).toBe(1));
  });

  it("is refused for a track that isn't there, and marks nothing", async () => {
    const elsewhere: ToolCall = { ...check, input: { ...WHOLE_TRACK, track: "Choir" } };
    const { provider, user } = await renderApp([asks(elsewhere), says("There is no Choir track.")]);

    await askClaude(user, "check the choir", "There is no Choir track.");

    expect(provider.requests[1].messages.at(-1)).toMatchObject({ role: "toolResults", results: [{ callId: "s1", isError: true }] });
    expect(markedInTheRoll()).toBe(0);
  });
});

describe("SAW's word stress list, as changed by hand in Settings", () => {
  it("takes a word added in Settings into the next check", async () => {
    const { provider, bridge, user } = await renderApp([asks(check), says('{"glimmerousish": "1000"}'), says("All good.")]);
    act(() => bridge.chooseSettingsFromMenu());
    const settings = await screen.findByRole("dialog", { name: "Settings" });
    await user.click(within(settings).getByRole("tab", { name: "Word Stresses" }));
    await user.type(await within(settings).findByRole("textbox", { name: "English word to add" }), "The");
    await user.type(within(settings).getByRole("textbox", { name: "Stress of the English word to add" }), "1");
    await user.click(within(settings).getAllByRole("button", { name: "Add" })[0]);
    await within(settings).findByText("1 word");
    await user.click(within(settings).getByRole("button", { name: "Done" }));

    await askClaude(user, "do my words sit right?", "All good.");

    expect(toolResultOf(provider.requests[2])).toContain("Checked 3 sung words");
    expect(toolResultOf(provider.requests[2])).not.toContain(`"the": weak word`);
  });

  it.each([
    ["the dictionary's weak", {}, 1],
    ["the list's strong", { the: "1" }, 0],
  ])("judges a word again by %s once its mark is cleared", async (_, listed: Record<string, string>, markedAfter) => {
    const marked: ProjectView = { ...theSkyIsGlimmerous, stressOverrides: { en: { the: "1" } } };
    const clear: ToolCall = { id: "m1", name: "mark_word_stress", input: { action: "clear", language: "en", word: "the", stresses: "", syllables: "", way: "", place: "" } };
    const { user } = await renderApp([asks(check), says("All good."), asks(clear), says("Cleared.")], marked, { en: { glimmerousish: "1000", ...listed } });
    await askClaude(user, "do my words sit right?", "All good.");
    expect(markedInTheRoll()).toBe(0);

    await askClaude(user, "forget my mark on the", "Cleared.");

    if (markedAfter === 1) await waitFor(() => expect(markedInTheRoll()).toBe(1));
    else {
      await new Promise((settled) => setTimeout(settled, 300));
      expect(markedInTheRoll()).toBe(0);
    }
  });

  it("is what the check uses, ahead of the dictionary, for a word the dictionary also knows", async () => {
    const { provider, user } = await renderApp([asks(check), says("All good.")], theSkyIsGlimmerous, { en: { the: "1", glimmerousish: "1000" } });

    await askClaude(user, "do my words sit right?", "All good.");

    expect(provider.requests.map(isStressAsk)).toEqual([false, false]);
    const told = toolResultOf(provider.requests[1]);
    expect(told).toContain("Checked 3 sung words");
    expect(told).not.toContain(`"the": weak word`);
  });
});

describe("words the dictionaries don't know", () => {
  it("are asked of Claude in one side request with only those words, and its answers are kept in SAW's own list, leaving the song saved", async () => {
    const { provider, bridge, user } = await renderApp([asks(check), says('{"glimmerousish": "1000"}'), says("All good.")]);

    await askClaude(user, "do my words sit right?", "All good.");

    expect(provider.requests.map(isStressAsk)).toEqual([false, true, false]);
    const stressAsk = provider.requests[1];
    expect(stressAsk.tools).toEqual([]);
    expect(stressAsk.messages).toEqual([{ role: "user", text: 'Language: English.\nWords: ["glimmerousish"]' }]);
    expect(bridge.keepWordStressesCalls).toEqual([{ language: "en", stresses: { glimmerousish: "1000" } }]);
    expect(toolResultOf(provider.requests[2])).not.toContain("Unknown words");
    expect((await bridge.getProject()).unsaved).toBe(false);
  });

  it.each([
    ["Haiku 5.5 at effort low", true, HAIKU_AT_LOW_UNCACHED],
    ["the brain's own model and effort", false, BRAIN_UNCACHED],
  ])("are asked of %s with no prompt cache to write, while the chat keeps its own", async (_, smallJobsCheaper, lookUp) => {
    const { provider, profiles, user } = await renderApp([asks(check), says('{"glimmerousish": "1000"}'), says("All good.")], theSkyIsGlimmerous, {}, smallJobsCheaper);

    await askClaude(user, "do my words sit right?", "All good.");

    expect(provider.requests.map(isStressAsk)).toEqual([false, true, false]);
    expect(profiles).toEqual([CHAT_AS_BUILT, lookUp, CHAT_AS_BUILT]);
  });

  it("are not asked again when Claude answered them for another song", async () => {
    const { provider, bridge, user } = await renderApp([asks(check), says("All good.")], theSkyIsGlimmerous, { en: { glimmerousish: "1000" } });

    await askClaude(user, "do my words sit right?", "All good.");

    expect(provider.requests.map(isStressAsk)).toEqual([false, false]);
    expect(toolResultOf(provider.requests[1])).not.toContain("Unknown words");
    expect(bridge.keepWordStressesCalls).toEqual([]);
  });

  it("are judged by the user's own mark in the song before SAW's list of Claude's answers", async () => {
    const marked: ProjectView = { ...theSkyIsGlimmerous, stressOverrides: { en: { glimmerousish: "0100" } } };
    const { provider, user } = await renderApp([asks(check), says("All good.")], marked, { en: { glimmerousish: "1000" } });

    await askClaude(user, "do my words sit right?", "All good.");

    expect(provider.requests.map(isStressAsk)).toEqual([false, false]);
    expect(toolResultOf(provider.requests[1])).toContain("Stressed as the user marked them by hand, which wins over any dictionary: glimmerousish.");
  });

  it("are judged by the song's own stresses from an older SAW, for that song only: Claude is not asked and nothing joins SAW's list", async () => {
    const olderSong: ProjectView = { ...theSkyIsGlimmerous, songStresses: { en: { glimmerousish: "1000" } } };
    const { provider, bridge, user } = await renderApp([asks(check), says("All good.")], olderSong);

    await askClaude(user, "do my words sit right?", "All good.");

    expect(provider.requests.map(isStressAsk)).toEqual([false, false]);
    expect(toolResultOf(provider.requests[1])).not.toContain("Unknown words");
    expect(bridge.keepWordStressesCalls).toEqual([]);
    expect(bridge.wordStresses).toEqual({});
  });

  it("are not asked again once Claude has answered them in this project", async () => {
    const { provider, user } = await renderApp([asks(check), says('{"glimmerousish": "1000"}'), asks({ ...check, id: "s2" }), says("Checked twice.")]);

    await askClaude(user, "check it twice", "Checked twice.");

    expect(provider.requests.map(isStressAsk)).toEqual([false, true, false, false]);
    expect(toolResultOf(provider.requests[3])).not.toContain("Unknown words");
  });

  it("stay unknown, and the check still runs, when Claude can't be reached for them", async () => {
    const { provider, bridge, user } = await renderApp([asks(check), new Error("Could not reach Anthropic."), says("The word 'the' lands on beat 1.")]);

    await askClaude(user, "do my words sit right?", "The word 'the' lands on beat 1.");

    expect(toolResultOf(provider.requests[2])).toContain("Unknown words, not judged: glimmerousish.");
    expect(bridge.keepWordStressesCalls).toEqual([]);
    await waitFor(() => expect(markedInTheRoll()).toBe(1));
  });

  it("are counted in what the chat cost", async () => {
    const chat = callOn({ input: 40, output: 20 });
    const lookup = callOn({ input: 90, output: 8 });
    const { user } = await renderApp([spends([chat], "", check), spends([lookup], '{"glimmerousish": "1000"}'), spends([chat], "All good.")]);

    await askClaude(user, "do my words sit right?", "All good.");

    const chatCost = () => screen.queryByRole("group", { name: "What this chat cost" })?.querySelector("summary")?.textContent;
    await waitFor(() => expect(chatCost()).toBe(spentSummary("This chat", spentAfter(NOTHING_SPENT, [chat, lookup, chat]))));
  });
});
