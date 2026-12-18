import { cleanup, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { NoteView, ProjectView } from "../bridge";
import type { ModelRequest, ToolCall } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";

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

const theSky: ProjectView = { ...project, notes: [sung(1, "the", 0, 2 * BEAT), sung(2, "sky", 2 * BEAT, BEAT)] };

const check: ToolCall = { id: "s1", name: "check_lyric_stress", input: { track: "Synth", start_bar: 0, end_bar: 0, language: "en", words: "the sky" } };

async function renderApp(scripts: Script[]) {
  const provider = createScriptedProvider(...scripts);
  const bridge = createFakeBridge(theSky);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  const user = userEvent.setup();
  return { provider, bridge, user };
}

const markedInTheRoll = () => Number(screen.getByLabelText("Piano roll").getAttribute("data-marked-notes"));

const toolResultOf = (request: ModelRequest) => {
  const told = request.messages.at(-1);
  return told && "results" in told ? String(told.results[0].content) : "";
};

async function checked(scripts: Script[] = []) {
  const app = await renderApp([asks(check), says("'the' lands on beat 1."), ...scripts]);
  await askClaude(app.user, "do my words sit right?", "'the' lands on beat 1.");
  await waitFor(() => expect(markedInTheRoll()).toBe(1));
  return app;
}

describe("marking a syllable's stress by hand", () => {
  it("draws a mark over each checked syllable once Claude has checked the words", async () => {
    expect(screen.queryByRole("button", { name: /^Stress of/ })).toBeNull();
    await checked();
    expect(screen.getByRole("button", { name: 'Stress of "the", syllable 1 of 1: weak' })).toBeTruthy();
    expect(screen.getByRole("button", { name: 'Stress of "sky", syllable 1 of 1: strong' })).toBeTruthy();
  });

  it("re-checks the line when a mark is clicked, and the mismatch it answers goes", async () => {
    const { bridge, user } = await checked();

    await user.click(screen.getByRole("button", { name: 'Stress of "the", syllable 1 of 1: weak' }));

    expect(bridge.stressOverrideCalls).toEqual([{ language: "en", word: "the", stresses: "1" }]);
    await waitFor(() => expect(markedInTheRoll()).toBe(0));
    expect(screen.getByRole("button", { name: 'Stress of "the", syllable 1 of 1: strong, as you marked it' })).toBeTruthy();
  });

  it("lists the marks under Lyrics, and clearing one brings the dictionary's stress and its mismatch back", async () => {
    const { bridge, user } = await checked();
    await user.click(screen.getByRole("button", { name: 'Stress of "the", syllable 1 of 1: weak' }));
    await waitFor(() => expect(markedInTheRoll()).toBe(0));

    await user.click(screen.getByRole("button", { name: "Lyrics" }));
    expect(screen.getByRole("list", { name: "Every stress mark" }).textContent).toContain("the (English): STRONG");
    await user.click(screen.getByRole("button", { name: 'Clear the mark on "the"' }));

    expect(bridge.stressOverrideCalls.at(-1)).toEqual({ language: "en", word: "the", stresses: "" });
    await waitFor(() => expect(markedInTheRoll()).toBe(1));
    expect(screen.queryByRole("list", { name: "Every stress mark" })).toBeNull();
    expect(screen.getByRole("button", { name: 'Stress of "the", syllable 1 of 1: weak' })).toBeTruthy();
  });
});

describe("Claude's stress marks", () => {
  it("sets a mark the user asked for, and the line's marks follow", async () => {
    const mark: ToolCall = { id: "m1", name: "mark_word_stress", input: { action: "set", language: "en", word: "The", stresses: "1" } };
    const { provider, bridge, user } = await checked([asks(mark), says("Marked.")]);

    await askClaude(user, "I say 'the' strong here", "Marked.");

    expect(bridge.stressOverrideCalls).toEqual([{ language: "en", word: "the", stresses: "1" }]);
    expect(toolResultOf(provider.requests.at(-1)!)).toContain('Marked "the" (en) as 1: 1 syllable, stressed on the 1st.');
    await waitFor(() => expect(markedInTheRoll()).toBe(0));
  });

  it("clears a mark, and the line's marks follow", async () => {
    const clear: ToolCall = { id: "m1", name: "mark_word_stress", input: { action: "clear", language: "en", word: "the", stresses: "" } };
    const { provider, bridge, user } = await checked([asks(clear), says("Cleared.")]);
    await user.click(screen.getByRole("button", { name: 'Stress of "the", syllable 1 of 1: weak' }));
    await waitFor(() => expect(markedInTheRoll()).toBe(0));

    await askClaude(user, "forget how I said 'the'", "Cleared.");

    expect(bridge.stressOverrideCalls.at(-1)).toEqual({ language: "en", word: "the", stresses: "" });
    expect(toolResultOf(provider.requests.at(-1)!)).toContain('"the" (en) has no mark now; the dictionaries judge it.');
    await waitFor(() => expect(markedInTheRoll()).toBe(1));
  });

  it("lists the marks, and a later check judges a marked word by its mark", async () => {
    const list: ToolCall = { id: "m1", name: "mark_word_stress", input: { action: "list", language: "en", word: "", stresses: "" } };
    const again: ToolCall = { ...check, id: "s2" };
    const { provider, user } = await checked([asks(list), asks(again), says("All fine now.")]);
    await user.click(screen.getByRole("button", { name: 'Stress of "the", syllable 1 of 1: weak' }));
    await waitFor(() => expect(markedInTheRoll()).toBe(0));

    await askClaude(user, "what have I marked?", "All fine now.");

    expect(toolResultOf(provider.requests.at(-2)!)).toContain('The user\'s stress marks in this project:\nen "the": 1');
    expect(toolResultOf(provider.requests.at(-1)!)).toContain("no stress mismatches");
    expect(toolResultOf(provider.requests.at(-1)!)).toContain("Stressed as the user marked them by hand, which wins over any dictionary: the.");
  });
});
