import { cleanup, screen, waitFor, within } from "@testing-library/react";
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

  it("steps a mark through strong, a bit hard and weak, one click each, re-checking the line each time", async () => {
    const { bridge, user } = await checked();
    const theMark = (stress: string) => screen.getByRole("button", { name: `Stress of "the", syllable 1 of 1: ${stress}, as you marked it` });
    await user.click(screen.getByRole("button", { name: 'Stress of "the", syllable 1 of 1: weak' }));
    await waitFor(() => expect(markedInTheRoll()).toBe(0));
    expect(theMark("strong").textContent).toBe("´");

    await user.click(theMark("strong"));
    await waitFor(() => expect(theMark("a bit hard").textContent).toBe("`"));
    expect(markedInTheRoll()).toBe(0);
    expect(theMark("a bit hard").title).toContain("Click to make it weak for the whole song; ⌥-click (or ⌥-Return) to make it weak here only. Marks: ´ strong, ` a bit hard, ˘ weak.");

    await user.click(theMark("a bit hard"));
    await waitFor(() => expect(markedInTheRoll()).toBe(1));
    expect(theMark("weak").textContent).toBe("˘");
    expect(bridge.stressOverrideCalls.map(({ stresses }) => stresses)).toEqual(["1", "2", "0"]);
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

describe("a click on a word clipped with an apostrophe", () => {
  const cominMarkedBare: ProjectView = { ...project, notes: [sung(1, "co", 0, BEAT), sung(2, "min'", BEAT, BEAT)], stressOverrides: { en: { comin: "10" } } };
  const checkComin: ToolCall = { id: "s1", name: "check_lyric_stress", input: { track: "Synth", start_bar: 0, end_bar: 0, language: "en", words: "comin'" } };

  it("changes the old bare-word mark it is judged by, so the Lyrics list keeps one mark, and clearing it leaves the dictionary", async () => {
    const provider = createScriptedProvider(asks(checkComin), says("Checked."));
    const bridge = createFakeBridge(cominMarkedBare);
    await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
    const user = userEvent.setup();
    await askClaude(user, "check my words", "Checked.");

    await user.click(await screen.findByRole("button", { name: `Stress of "comin'", syllable 2 of 2: weak, as you marked it` }));

    expect(bridge.stressOverrideCalls).toEqual([{ language: "en", word: "comin", stresses: "01" }]);
    await user.click(screen.getByRole("button", { name: "Lyrics" }));
    await waitFor(() => expect(within(screen.getByRole("list", { name: "Every stress mark" })).getAllByRole("listitem")).toHaveLength(1));
    await user.click(screen.getByRole("button", { name: 'Clear the mark on "comin"' }));
    await waitFor(() => expect(screen.queryByRole("list", { name: "Every stress mark" })).toBeNull());
  });
});

describe("Claude's stress marks", () => {
  it("sets a mark the user asked for, and the line's marks follow", async () => {
    const mark: ToolCall = { id: "m1", name: "mark_word_stress", input: { action: "set", language: "en", word: "The", stresses: "1", place: "" } };
    const { provider, bridge, user } = await checked([asks(mark), says("Marked.")]);

    await askClaude(user, "I say 'the' strong here", "Marked.");

    expect(bridge.stressOverrideCalls).toEqual([{ language: "en", word: "the", stresses: "1" }]);
    expect(toolResultOf(provider.requests.at(-1)!)).toContain('Marked "the" (en) as 1: 1 syllable, stressed on the 1st.');
    await waitFor(() => expect(markedInTheRoll()).toBe(0));
  });

  it("clears a mark, and the line's marks follow", async () => {
    const clear: ToolCall = { id: "m1", name: "mark_word_stress", input: { action: "clear", language: "en", word: "the", stresses: "", place: "" } };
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

const SKY_SPLIT = { language: "en", word: "sky", syllables: "sk-y" };

describe("a word's typed syllables", () => {
  const SKY_STRONG = 'Stress of "sky", syllable 1 of 1: strong';

  async function skyMarked(scripts: Script[] = []) {
    const app = await checked(scripts);
    await app.user.click(screen.getByRole("button", { name: SKY_STRONG }));
    await waitFor(() => expect(screen.getByRole("button", { name: 'Stress of "sky", syllable 1 of 1: a bit hard, as you marked it' })).toBeTruthy());
    await app.user.click(screen.getByRole("button", { name: "Lyrics" }));
    return app;
  }

  it("are typed in the word's entry under Lyrics, and a split the notes don't match can't be clicked in the roll", async () => {
    const { bridge, user } = await skyMarked();
    expect(screen.getByRole("list", { name: "Every stress mark" }).textContent).toContain("sky (English): a bit hard; syllables from the notes");

    await user.type(screen.getByRole("textbox", { name: 'Syllables of "sky", split by hyphens' }), "Sk-y");
    await user.click(screen.getByRole("button", { name: 'Type the syllables of "sky"' }));

    expect(bridge.syllableSplitCalls).toEqual([{ language: "en", word: "sky", syllables: "sk-y" }]);
    await waitFor(() => expect(screen.getByRole("list", { name: "Every stress mark" }).textContent).toContain("sky (English): a bit hard; syllables typed sk-y"));
    const mark = await screen.findByRole("button", { name: /^Stress of "sky", syllable 1 of 1: typed as sk-y, 2 syllables, not the 1 notes/ });
    expect((mark as HTMLButtonElement).disabled).toBe(true);
  });

  it("are kept on Return in the word's entry, and the keyboard stays in its field", async () => {
    const { bridge, user } = await skyMarked();
    const field = () => screen.getByRole("textbox", { name: 'Syllables of "sky", split by hyphens' }) as HTMLInputElement;

    await user.type(field(), "Sk-y{Enter}");

    expect(bridge.syllableSplitCalls).toEqual([SKY_SPLIT]);
    await waitFor(() => expect(field().value).toBe("sk-y"));
    expect(document.activeElement).toBe(field());
  });

  it("switch back to the notes, and the roll's mark can be clicked again", async () => {
    const { bridge, user } = await skyMarked();
    await user.type(screen.getByRole("textbox", { name: 'Syllables of "sky", split by hyphens' }), "sk-y");
    await user.click(screen.getByRole("button", { name: 'Type the syllables of "sky"' }));
    await screen.findByRole("button", { name: /typed as sk-y/ });

    await user.click(screen.getByRole("button", { name: 'Take the syllables of "sky" from the notes' }));

    expect(bridge.syllableSplitCalls.at(-1)).toEqual({ language: "en", word: "sky", syllables: "" });
    await screen.findByRole("button", { name: 'Stress of "sky", syllable 1 of 1: a bit hard, as you marked it' });
  });

  it("that don't spell the word are refused in place, and nothing is set", async () => {
    const { bridge, user } = await skyMarked();
    await user.type(screen.getByRole("textbox", { name: 'Syllables of "sky", split by hyphens' }), "sc-y");
    await user.click(screen.getByRole("button", { name: 'Type the syllables of "sky"' }));

    expect(screen.getByRole("alert").textContent).toContain('"sc-y" is not "sky" split by hyphens');
    expect(bridge.syllableSplitCalls).toEqual([]);
  });

  it("Claude typed for a word with no mark show in the list with no Clear, and go once taken from the notes", async () => {
    const split: ToolCall = { id: "p1", name: "mark_word_stress", input: { action: "split", language: "en", word: "sky", stresses: "", syllables: "sk-y" } };
    const { user } = await checked([asks(split), says("Typed.")]);
    await askClaude(user, "I sing sky as sk-y", "Typed.");
    await user.click(screen.getByRole("button", { name: "Lyrics" }));

    expect(screen.getByRole("list", { name: "Every stress mark" }).textContent).toContain("sky (English): no stress mark; syllables typed sk-y");
    expect(screen.queryByRole("button", { name: 'Clear the mark on "sky"' })).toBeNull();
    await user.click(screen.getByRole("button", { name: 'Take the syllables of "sky" from the notes' }));

    await waitFor(() => expect(screen.queryByRole("list", { name: "Every stress mark" })).toBeNull());
  });

  it("are typed by Claude too, and Claude's next check says plainly that the split and the notes don't match", async () => {
    const split: ToolCall = { id: "p1", name: "mark_word_stress", input: { action: "split", language: "en", word: "sky", stresses: "", syllables: "sk-y" } };
    const again: ToolCall = { ...check, id: "s2" };
    const { provider, bridge, user } = await checked([asks(split), says("Typed."), asks(again), says("They don't match.")]);
    await askClaude(user, "I sing sky as sk-y", "Typed.");
    await screen.findByRole("button", { name: /typed as sk-y/ });

    await askClaude(user, "check the line again", "They don't match.");

    expect(bridge.syllableSplitCalls).toEqual([SKY_SPLIT]);
    expect(toolResultOf(provider.requests.at(-3)!)).toContain('"sky" (en) has the syllables sk-y now');
    expect(toolResultOf(provider.requests.at(-1)!)).toContain(
      'Typed syllables that don\'t match the notes they are sung on, not judged: "sky" typed sk-y, 2 syllables, but sung on 1 note (sky).',
    );
  });
});

describe("a word's syllables typed by hand with no mark on it", () => {
  const newSplit = () => screen.getByRole("textbox", { name: "Any word's syllables, split by hyphens" }) as HTMLInputElement;
  const language = () => screen.getByRole("combobox", { name: "The word's language" }) as HTMLSelectElement;
  const everyMark = () => screen.queryByRole("list", { name: "Every stress mark" });

  async function typedUnderLyrics(user: ReturnType<typeof userEvent.setup>, typed: string) {
    await user.type(newSplit(), typed);
    await user.click(screen.getByRole("button", { name: "Set" }));
  }

  async function lyricsOpen(scripts: Script[] = []) {
    const app = await renderApp(scripts);
    await app.user.click(screen.getByRole("button", { name: "Lyrics" }));
    return app;
  }

  it("reach the core by the call Claude's split makes, before any check, and Claude's check then counts them", async () => {
    const { provider, bridge, user } = await lyricsOpen([asks(check), says("They don't match.")]);
    expect(everyMark()).toBeNull();

    await typedUnderLyrics(user, "Sk-y");

    expect(bridge.syllableSplitCalls).toEqual([SKY_SPLIT]);
    await waitFor(() => expect(everyMark()?.textContent).toContain("sky (English): no stress mark; syllables typed sk-y"));
    expect(newSplit().value).toBe("");
    await user.click(screen.getByRole("button", { name: "Back to chat" }));
    await askClaude(user, "do my words sit right?", "They don't match.");
    expect(toolResultOf(provider.requests.at(-1)!)).toContain(
      'Typed syllables that don\'t match the notes they are sung on, not judged: "sky" typed sk-y, 2 syllables, but sung on 1 note (sky).',
    );
  });

  it("are kept on Return too, and the keyboard stays in the emptied field for the next word", async () => {
    const { bridge, user } = await lyricsOpen();

    await user.type(newSplit(), "sk-y{Enter}");

    expect(bridge.syllableSplitCalls).toEqual([SKY_SPLIT]);
    await waitFor(() => expect(newSplit().value).toBe(""));
    expect(document.activeElement).toBe(newSplit());
  });

  it("go back to the notes from the word's entry, and the word leaves the list", async () => {
    const { bridge, user } = await lyricsOpen();
    await typedUnderLyrics(user, "sk-y");
    await waitFor(() => expect(everyMark()).toBeTruthy());

    await user.click(screen.getByRole("button", { name: 'Take the syllables of "sky" from the notes' }));

    expect(bridge.syllableSplitCalls.at(-1)).toEqual({ language: "en", word: "sky", syllables: "" });
    await waitFor(() => expect(everyMark()).toBeNull());
  });

  it("are refused in place when they are not one word, keeping what was typed and setting nothing", async () => {
    const { bridge, user } = await lyricsOpen();

    await typedUnderLyrics(user, "the sky");

    expect(screen.getByRole("alert").textContent).toBe('Type one word split by hyphens, such as "to-mor-row".');
    expect(newSplit().value).toBe("the sky");
    expect(bridge.syllableSplitCalls).toEqual([]);
  });

  it("replace the split a word already has, and typing the kept split again empties the field too", async () => {
    const { bridge, user } = await lyricsOpen();
    await typedUnderLyrics(user, "sk-y");
    await waitFor(() => expect(everyMark()?.textContent).toContain("syllables typed sk-y"));

    await typedUnderLyrics(user, "s-ky");
    await waitFor(() => expect(everyMark()?.textContent).toContain("sky (English): no stress mark; syllables typed s-ky"));
    expect(newSplit().value).toBe("");

    await typedUnderLyrics(user, "S-ky");
    await waitFor(() => expect(newSplit().value).toBe(""));
    expect(bridge.syllableSplitCalls.map(({ syllables }) => syllables)).toEqual(["sk-y", "s-ky", "s-ky"]);
  });

  it("stay in the field, half typed, when another word goes back to its notes", async () => {
    const { user } = await lyricsOpen();
    await typedUnderLyrics(user, "sk-y");
    await waitFor(() => expect(everyMark()).toBeTruthy());

    await user.type(newSplit(), "the");
    await user.click(screen.getByRole("button", { name: 'Take the syllables of "sky" from the notes' }));

    await waitFor(() => expect(everyMark()).toBeNull());
    expect(newSplit().value).toBe("the");
  });

  it("stay in the field when SAW's core refuses them, and the refusal is said in the notice line", async () => {
    const { bridge, user } = await lyricsOpen();
    bridge.setSyllableSplit = async () => Promise.reject(new Error("no more than 5000 words can have typed syllables"));

    await typedUnderLyrics(user, "sk-y");

    await screen.findByText('The syllables of "sky" were not typed: no more than 5000 words can have typed syllables');
    expect(newSplit().value).toBe("sk-y");
    expect(everyMark()).toBeNull();
  });

  it("are kept in the language picked, which stays picked for the next word", async () => {
    const { bridge, user } = await lyricsOpen();
    expect(language().value).toBe("en");
    await typedUnderLyrics(user, "sk-y");
    await waitFor(() => expect(everyMark()).toBeTruthy());

    await user.selectOptions(language(), "Spanish");
    await typedUnderLyrics(user, "ma-ña-na");

    expect(bridge.syllableSplitCalls.at(-1)).toEqual({ language: "es", word: "mañana", syllables: "ma-ña-na" });
    await waitFor(() => expect(everyMark()?.textContent).toContain("mañana (Spanish): no stress mark; syllables typed ma-ña-na"));
    expect(language().value).toBe("es");
  });
});

describe("which way a word is said", () => {
  const RECORD_NOUN = { language: "en", word: "record", sounds: "R EH1 K ER0 D" };
  const BAR = project.ticksPerBar;
  const recordSung: ProjectView = { ...project, notes: [sung(1, "my", 0, BEAT), sung(2, "rec", BAR, 2 * BEAT), sung(3, "ord", BAR + 2 * BEAT, BEAT)] };
  const checkRecord: ToolCall = { id: "r1", name: "check_lyric_stress", input: { track: "Synth", start_bar: 0, end_bar: 0, language: "en", words: "my record" } };
  const said = () => screen.getByRole("combobox", { name: 'How "record" is said' }) as HTMLSelectElement;

  async function recordChecked(scripts: Script[] = []) {
    const provider = createScriptedProvider(asks(checkRecord), says("REC-ord is sung against its stress."), ...scripts);
    const bridge = createFakeBridge(recordSung);
    await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
    const user = userEvent.setup();
    await askClaude(user, "do my words sit right?", "REC-ord is sung against its stress.");
    await waitFor(() => expect(markedInTheRoll()).toBe(2));
    return { provider, bridge, user };
  }

  it("is judged by the first way until one is chosen, and the check names the ways for Claude", async () => {
    const { provider } = await recordChecked();
    const told = toolResultOf(provider.requests.at(-1)!);
    expect(told).toContain('"record": said rec-ORD, sung REC-ord');
    expect(told).toContain('Said more than one way, none chosen, judged by the first: "record" 1 ruh-KORD, 2 REK-erd, 3 ri-KORD.');
  });

  it("is chosen in the word's entry under Lyrics, a check having found a choice, and the finding goes", async () => {
    const { bridge, user } = await recordChecked();
    await user.click(screen.getByRole("button", { name: "Lyrics" }));
    expect(screen.getByRole("list", { name: "Every stress mark" }).textContent).toContain("record (English): no stress mark; syllables from the notes");
    await waitFor(() => expect([...said().options].map((option) => option.text)).toEqual(["Not chosen (ruh-KORD)", "ruh-KORD", "REK-erd", "ri-KORD"]));

    await user.selectOptions(said(), "REK-erd");

    expect(bridge.wordWayCalls).toEqual([RECORD_NOUN]);
    await waitFor(() => expect(markedInTheRoll()).toBe(0));
    expect(said().value).toBe(RECORD_NOUN.sounds);
  });

  it("is forgotten by Not chosen, and the finding comes back", async () => {
    const { bridge, user } = await recordChecked();
    await user.click(screen.getByRole("button", { name: "Lyrics" }));
    await waitFor(() => expect(said().options.length).toBe(4));
    await user.selectOptions(said(), "REK-erd");
    await waitFor(() => expect(markedInTheRoll()).toBe(0));

    await user.selectOptions(said(), "Not chosen (ruh-KORD)");

    expect(bridge.wordWayCalls.at(-1)).toEqual({ ...RECORD_NOUN, sounds: "" });
    await waitFor(() => expect(said().value).toBe(""));
    expect(document.activeElement).toBe(said());
    await waitFor(() => expect(markedInTheRoll()).toBe(2));
    expect(document.activeElement).toBe(said());
  });

  it("is chosen by Claude too, by its number, through the call the entry makes, and the next check judges the word that way", async () => {
    const way: ToolCall = { id: "w1", name: "mark_word_stress", input: { action: "way", language: "en", word: "record", stresses: "", syllables: "", way: "2" } };
    const again: ToolCall = { ...checkRecord, id: "r2" };
    const { provider, bridge, user } = await recordChecked([asks(way), says("Chosen."), asks(again), says("It sits right now.")]);

    await askClaude(user, "I mean the noun, REC-ord", "Chosen.");
    await waitFor(() => expect(markedInTheRoll()).toBe(0));
    await askClaude(user, "check it again", "It sits right now.");

    expect(bridge.wordWayCalls).toEqual([RECORD_NOUN]);
    expect(toolResultOf(provider.requests.at(-3)!)).toContain('"record" (en) is said REK-erd now, and checks judge it that way.');
    expect(toolResultOf(provider.requests.at(-1)!)).toContain('no stress mismatches');
    expect(toolResultOf(provider.requests.at(-1)!)).toContain('Said the way the user chose: "record" REK-erd.');
  });

  it("lists a word's ways for Claude without changing anything", async () => {
    const ways: ToolCall = { id: "w1", name: "mark_word_stress", input: { action: "way", language: "en", word: "record", stresses: "", syllables: "", way: "" } };
    const { provider, bridge, user } = await recordChecked([asks(ways), says("Three ways.")]);

    await askClaude(user, "how can record be said?", "Three ways.");

    expect(bridge.wordWayCalls).toEqual([]);
    expect(toolResultOf(provider.requests.at(-1)!)).toBe('"record" (en) is said 1 ruh-KORD, 2 REK-erd, 3 ri-KORD; none chosen, so checks judge it by 1.');
  });
});

describe("the way of a word clipped with an apostrophe", () => {
  const RECORD_NOUN = "R EH1 K ER0 D";
  const BAR = project.ticksPerBar;
  const clippedSung: ProjectView = {
    ...project,
    wordWays: { en: { record: RECORD_NOUN } },
    notes: [sung(1, "my", 0, BEAT), sung(2, "rec", BAR, 2 * BEAT), sung(3, "ord'", BAR + 2 * BEAT, BEAT)],
  };
  const checkClipped: ToolCall = { id: "r1", name: "check_lyric_stress", input: { track: "Synth", start_bar: 0, end_bar: 0, language: "en", words: "my record'" } };
  const said = () => screen.getByRole("combobox", { name: 'How "record\'" is said' }) as HTMLSelectElement;

  async function clippedChecked(scripts: Script[] = []) {
    const provider = createScriptedProvider(asks(checkClipped), says("It sits right."), ...scripts);
    const bridge = createFakeBridge(clippedSung);
    await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
    const user = userEvent.setup();
    await askClaude(user, "do my words sit right?", "It sits right.");
    return { provider, bridge, user };
  }

  it("shows in the word's entry the bare word's way, the one it is judged by", async () => {
    const { user } = await clippedChecked();
    await user.click(screen.getByRole("button", { name: "Lyrics" }));

    await waitFor(() => expect(said().options.length).toBe(4));
    expect(said().value).toBe(RECORD_NOUN);
  });

  it("is chosen in the word's entry by changing the bare word's way, so the word keeps one way, and Not chosen leaves it none", async () => {
    const { bridge, user } = await clippedChecked();
    await user.click(screen.getByRole("button", { name: "Lyrics" }));
    await waitFor(() => expect(said().options.length).toBe(4));

    await user.selectOptions(said(), "ruh-KORD");
    await waitFor(() => expect(said().value).not.toBe(RECORD_NOUN));
    await user.selectOptions(said(), "Not chosen (ruh-KORD)");

    expect(bridge.wordWayCalls.map(({ word, sounds }) => [word, sounds === ""])).toEqual([
      ["record", false],
      ["record", true],
    ]);
    await waitFor(() => expect(said().value).toBe(""));
  });

  it("is chosen by Claude the same way, by changing the bare word's way", async () => {
    const wayAsked = (id: string, way: string): ToolCall => ({ id, name: "mark_word_stress", input: { action: "way", language: "en", word: "record'", stresses: "", syllables: "", way } });
    const [way, forget] = [wayAsked("w1", "1"), wayAsked("w2", "0")];
    const { provider, bridge, user } = await clippedChecked([asks(way), says("Chosen."), asks(forget), says("Forgotten.")]);

    await askClaude(user, "I mean ruh-KORD", "Chosen.");
    expect(toolResultOf(provider.requests.at(-1)!)).toContain('"record\'" (en) is said ruh-KORD now, and checks judge it that way.');
    await askClaude(user, "forget that", "Forgotten.");

    expect(bridge.wordWayCalls.map(({ word, sounds }) => [word, sounds === ""])).toEqual([
      ["record", false],
      ["record", true],
    ]);
    expect(toolResultOf(provider.requests.at(-1)!)).toContain('"record\'" (en) has no way chosen now');
  });
});

describe("the Lyrics entry of a word clipped with an apostrophe", () => {
  const BAR = project.ticksPerBar;
  const entries = () => screen.getByRole("list", { name: "Every stress mark" });
  const entryOf = (word: string) => within(entries()).getAllByRole("listitem").find((item) => item.textContent?.startsWith(`${word} (English)`))!;

  async function lyricsOf(sung: ProjectView, words: string) {
    const checkClipped: ToolCall = { id: "c1", name: "check_lyric_stress", input: { track: "Synth", start_bar: 0, end_bar: 0, language: "en", words } };
    const provider = createScriptedProvider(asks(checkClipped), says("Checked."));
    const bridge = createFakeBridge(sung);
    await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
    const user = userEvent.setup();
    await askClaude(user, "check my words", "Checked.");
    await user.click(screen.getByRole("button", { name: "Lyrics" }));
    return { bridge, user };
  }

  it("takes typed syllables under the bare word, the split it is judged by, and takes them from the notes again", async () => {
    const cominMarked: ProjectView = { ...project, notes: [sung(1, "co", 0, BEAT), sung(2, "min'", BEAT, BEAT)], stressOverrides: { en: { "comin'": "10" } } };
    const { bridge, user } = await lyricsOf(cominMarked, "comin'");

    await user.type(screen.getByRole("textbox", { name: 'Syllables of "comin\'", split by hyphens' }), "co-min");
    await user.click(screen.getByRole("button", { name: 'Type the syllables of "comin\'"' }));

    expect(bridge.syllableSplitCalls).toEqual([{ language: "en", word: "comin", syllables: "co-min" }]);
    await waitFor(() => expect(entryOf("comin'").textContent).toContain("comin' (English): STRONG · weak; syllables typed co-min"));
    expect(screen.queryByText(/were not typed/)).toBeNull();
    await user.click(screen.getByRole("button", { name: 'Take the syllables of "comin\'" from the notes' }));

    expect(bridge.syllableSplitCalls.at(-1)).toEqual({ language: "en", word: "comin", syllables: "" });
    await waitFor(() => expect(entryOf("comin'").textContent).toContain("syllables from the notes"));
  });

  it("shows the bare word's mark and syllables, the ones it is judged by, and clearing the mark clears the bare word's", async () => {
    const recordMarked: ProjectView = {
      ...project,
      wordWays: { en: { record: "R EH1 K ER0 D" } },
      stressOverrides: { en: { record: "10" } },
      syllableSplits: { en: { record: "rec-ord" } },
      placeStresses: [{ trackId: 1, clipId: 1, noteId: 2, language: "en", word: "record'", stresses: "01" }],
      notes: [sung(1, "my", 0, BEAT), sung(2, "rec", BAR, 2 * BEAT), sung(3, "ord'", BAR + 2 * BEAT, BEAT)],
    };
    const { bridge, user } = await lyricsOf(recordMarked, "my record'");

    await waitFor(() => expect(entryOf("record'").textContent).toContain("record' (English): STRONG · weak; syllables typed rec-ord"));
    await user.click(screen.getByRole("button", { name: 'Clear the mark on "record\'"' }));

    expect(bridge.stressOverrideCalls).toEqual([{ language: "en", word: "record", stresses: "" }]);
    await waitFor(() => expect(entryOf("record'").textContent).toContain("record' (English): no stress mark; syllables typed rec-ord"));
  });
});

describe("a stress mark at one place in the song", () => {
  const BAR = project.ticksPerBar;
  const theSkyTwice: ProjectView = {
    ...project,
    notes: [sung(1, "the", 0, 2 * BEAT), sung(2, "sky", 2 * BEAT, BEAT), sung(3, "the", BAR, 2 * BEAT), sung(4, "sky", BAR + 2 * BEAT, BEAT)],
  };
  const checkTwice: ToolCall = { ...check, input: { track: "Synth", start_bar: 0, end_bar: 0, language: "en", words: "the sky the sky" } };
  const AT_THE_SECOND = { place: { trackId: 1, clipId: 1, noteId: 3 }, language: "en", word: "the", stresses: "1" };
  const theMarks = () => screen.getAllByRole("button", { name: /^Stress of "the"/ });

  async function checkedTwice(scripts: Script[] = []) {
    const provider = createScriptedProvider(asks(checkTwice), says("'the' lands on beat 1 twice."), ...scripts);
    const bridge = createFakeBridge(theSkyTwice);
    await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
    const user = userEvent.setup();
    await askClaude(user, "do my words sit right?", "'the' lands on beat 1 twice.");
    await waitFor(() => expect(markedInTheRoll()).toBe(2));
    return { provider, bridge, user };
  }

  async function optionClicked(user: ReturnType<typeof userEvent.setup>, mark: HTMLElement) {
    await user.keyboard("{Alt>}");
    await user.click(mark);
    await user.keyboard("{/Alt}");
  }

  it("is set by an option-click on a roll mark: that place's finding goes, the other stays, and the mark is framed as here only", async () => {
    const { bridge, user } = await checkedTwice();

    await optionClicked(user, theMarks()[1]);

    expect(bridge.placeStressCalls).toEqual([AT_THE_SECOND]);
    expect(bridge.stressOverrideCalls).toEqual([]);
    await waitFor(() => expect(markedInTheRoll()).toBe(1));
    const [first, second] = theMarks();
    expect(first.getAttribute("aria-label")).toBe('Stress of "the", syllable 1 of 1: weak');
    expect(second.getAttribute("aria-label")).toBe('Stress of "the", syllable 1 of 1: strong, marked here only');
    expect(second.className).toContain("is-here");
    expect(second.title).toContain("Click to make it the word's strong syllable for the whole song; ⌥-click (or ⌥-Return) to make it a bit hard here only; clear it here under Lyrics");
  });

  it("is set from the keyboard by option-Return on a focused roll mark", async () => {
    const { bridge, user } = await checkedTwice();

    theMarks()[1].focus();
    await user.keyboard("{Alt>}{Enter}{/Alt}");

    expect(bridge.placeStressCalls).toEqual([AT_THE_SECOND]);
    expect(bridge.stressOverrideCalls).toEqual([]);
    expect(theMarks()[1].getAttribute("aria-keyshortcuts")).toBe("Alt+Enter");
  });

  it("is set by Claude through the call an option-click makes, naming where the word starts", async () => {
    const byHand = await checkedTwice();
    await optionClicked(byHand.user, theMarks()[1]);
    const handCalls = [...byHand.bridge.placeStressCalls];
    cleanup();
    const mark: ToolCall = { id: "m1", name: "mark_word_stress", input: { action: "set", language: "en", word: "the", stresses: "1", syllables: "", way: "", place: "bar 2 beat 1 on Synth" } };
    const byClaude = await checkedTwice([asks(mark), says("Marked there.")]);

    await askClaude(byClaude.user, "I sing 'the' strong in bar 2 on purpose", "Marked there.");

    expect(byClaude.bridge.placeStressCalls).toEqual(handCalls);
    expect(toolResultOf(byClaude.provider.requests.at(-1)!)).toContain('Marked "the" (en) as 1 at bar 2 beat 1 on Synth only: 1 syllable, stressed on the 1st. Elsewhere the word keeps its mark.');
    expect(toolResultOf(byClaude.provider.requests.at(-1)!)).toContain('The user\'s marks at one place, which win there over the word\'s mark:\nen "the" at bar 2 beat 1 on Synth: 1');
    await waitFor(() => expect(markedInTheRoll()).toBe(1));
  });

  it("is refused for Claude where no syllable of the word starts, and nothing is set", async () => {
    const mark: ToolCall = { id: "m1", name: "mark_word_stress", input: { action: "set", language: "en", word: "the", stresses: "1", syllables: "", way: "", place: "bar 2 beat 2 on Synth" } };
    const { provider, bridge, user } = await checkedTwice([asks(mark), says("Not there.")]);

    await askClaude(user, "mark 'the' in bar 2", "Not there.");

    expect(bridge.placeStressCalls).toEqual([]);
    expect(toolResultOf(provider.requests.at(-1)!)).toContain('"the" is not sung starting at bar 2 beat 2 on Synth');
  });

  it("is listed under its word in Lyrics with where it is, and Clear there brings the finding back", async () => {
    const { bridge, user } = await checkedTwice();
    await optionClicked(user, theMarks()[1]);
    await waitFor(() => expect(markedInTheRoll()).toBe(1));

    await user.click(screen.getByRole("button", { name: "Lyrics" }));
    const places = screen.getByRole("list", { name: '"the" marked at one place' });
    expect(places.textContent).toContain("At bar 2 beat 1 on Synth only: STRONG");
    expect(screen.getByRole("list", { name: "Every stress mark" }).textContent).toContain("the (English): no stress mark");
    await user.click(within(places).getByRole("button", { name: 'Clear the mark on "the" at bar 2 beat 1 on Synth' }));

    expect(bridge.placeStressCalls.at(-1)).toEqual({ ...AT_THE_SECOND, stresses: "" });
    await waitFor(() => expect(markedInTheRoll()).toBe(2));
    expect(screen.queryByRole("list", { name: '"the" marked at one place' })).toBeNull();
  });

  it("wins at its place over the word's mark for the whole song, which a plain click still sets", async () => {
    const { bridge, user } = await checkedTwice();
    await optionClicked(user, theMarks()[1]);
    await waitFor(() => expect(markedInTheRoll()).toBe(1));

    await user.click(theMarks()[0]);

    expect(bridge.stressOverrideCalls).toEqual([{ language: "en", word: "the", stresses: "1" }]);
    await waitFor(() => expect(markedInTheRoll()).toBe(0));
    await user.click(theMarks()[0]);
    await waitFor(() => expect(theMarks()[0].getAttribute("aria-label")).toBe('Stress of "the", syllable 1 of 1: a bit hard, as you marked it'));
    expect(theMarks()[1].getAttribute("aria-label")).toBe('Stress of "the", syllable 1 of 1: strong, marked here only');
  });
});
