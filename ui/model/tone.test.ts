import { describe, expect, it } from "vitest";

import type { KeptTone, ToneReading } from "../bridge";
import { emptyProject } from "../testing/fakeBridge";
import { anExample, aReading, drumsAt } from "../testing/toneFixture";
import type { ModelMessage } from "./provider";
import { brightnessWords, cardAsHeld, cardGroove, drumsShown, exampleNames, firstChoices, keptCardAsHeld, loudnessWords, toneAccepted, toneBlock, toneCard, toneShownWords, toneToSend } from "./tone";

const disagreeing: ToneReading = aReading({
  examples: 5,
  tempo: [
    { bpm: 92, group: 0, fold: "asRead", examples: [0, 1, 3], drums: drumsAt(16, [0, 1, 3]) },
    { bpm: 46, group: 0, fold: "half", examples: [0, 1, 3], drums: null },
    { bpm: 184, group: 0, fold: "double", examples: [0, 1, 3], drums: null },
    { bpm: 140, group: 1, fold: "asRead", examples: [2, 4], drums: null },
    { bpm: 70, group: 1, fold: "half", examples: [2, 4], drums: null },
    { bpm: 280, group: 1, fold: "double", examples: [2, 4], drums: null },
  ],
  tempoSelected: 0,
  key: [
    { root: 9, minor: true, examples: [0, 1, 2], strength: 2.1, relativeRoot: 0 },
    { root: 0, minor: false, examples: [3, 4], strength: 1.4, relativeRoot: 9 },
  ],
  keySelected: 0,
  swing: [{ step: "1/16", percent: 58.2, low: 56, high: 61, examples: [0, 1, 2] }],
  swingSelected: 0,
});

const tied = aReading({
  examples: 2,
  tempo: [
    { bpm: 92, group: 0, fold: "asRead", examples: [0], drums: null },
    { bpm: 140, group: 1, fold: "asRead", examples: [1], drums: null },
  ],
  tempoSelected: null,
  key: [
    { root: 9, minor: true, examples: [0], strength: 0.7, relativeRoot: 0 },
    { root: 4, minor: false, examples: [1], strength: 0.6, relativeRoot: 1 },
  ],
  keySelected: null,
});

const fiveExamples = [92, 93, 140, 91, 141].map(anExample);

describe("The tone card's rows", () => {
  it("offers each tempo the examples read with its half and double, the larger group selected", () => {
    const card = toneCard(disagreeing, fiveExamples, []);

    expect(card.tempo.choices.map(({ words }) => words)).toEqual([
      "92 bpm (examples 1, 2, 4)",
      "46 bpm, half of 92",
      "184 bpm, double 92",
      "140 bpm (examples 3, 5)",
      "70 bpm, half of 140",
      "280 bpm, double 140",
    ]);
    expect(card.tempo.selected).toBe(0);
  });

  it("offers each key read and its relative once, the larger group selected", () => {
    const card = toneCard(disagreeing, fiveExamples, []);

    expect(card.key.choices.map(({ words }) => words)).toEqual(["A minor (examples 1, 2, 3)", "C major (examples 4, 5)"]);
    expect(card.key.selected).toBe(0);

    const alone = toneCard(aReading({ examples: 1, key: [{ root: 4, minor: false, examples: [0], strength: 0.8, relativeRoot: 1 }], keySelected: 0 }), [anExample(92)], []);
    expect(alone.key.choices.map(({ words }) => words)).toEqual(["E major (example 1)", "C# minor, the relative minor of E major"]);
  });

  it("ticks every row that has a choice selected and none where the examples tie, and the lens unticked", () => {
    expect(firstChoices(toneCard(disagreeing, fiveExamples, []))).toEqual({
      tempo: { ticked: true, chosen: 0 },
      key: { ticked: true, chosen: 0 },
      swing: { ticked: true, chosen: 0 },
      lens: { ticked: false, id: null },
      groove: false,
    });
    expect(firstChoices(toneCard(tied, [anExample(92), anExample(140)], []))).toMatchObject({ tempo: { ticked: false, chosen: null }, key: { ticked: false, chosen: null } });
  });

  it("numbers the examples, with their names only while the card has them", () => {
    expect(exampleNames(toneCard(tied, [anExample(92), anExample(140)], ["one.mp3", "two.m4a"]))).toEqual(["1. one.mp3", "2. two.m4a"]);
    expect(exampleNames(toneCard(tied, [anExample(92), anExample(140)], []))).toEqual(["Example 1", "Example 2"]);
  });

  it("words loudness and brightness as information", () => {
    expect(loudnessWords(disagreeing)).toBe("−9 LUFS integrated (−10 to −8), crest 8 dB");
    expect(brightnessWords(disagreeing)).toBe("centroid 1.9 kHz; most energy in the 63 Hz octave");
  });

  it("words what was read and leaves out what was not, the first of equally loud octaves named", () => {
    const quietBands = [null, -30, -20, null, -20, -40, null, null, null, null];
    const silent = Array.from({ length: 10 }, () => null);

    expect(loudnessWords(aReading({ examples: 1, integratedLufs: null }))).toBeNull();
    expect(loudnessWords(aReading({ examples: 1, integratedLufs: { median: -9, low: -9, high: -9 }, crestDb: null }))).toBe("−9 LUFS integrated");
    expect(brightnessWords(aReading({ examples: 1, centroidHz: null, bandsDb: quietBands }))).toBe("most energy in the 125 Hz octave");
    expect(brightnessWords(aReading({ examples: 1, centroidHz: null, bandsDb: silent }))).toBeNull();
    expect(brightnessWords(aReading({ examples: 1, centroidHz: { median: 949.6, low: 900, high: 1_000 }, bandsDb: silent }))).toBe("centroid 950 Hz");
  });
});

describe("A card shown again", () => {
  it("selects what the project holds: its tempo, its key and the tone's swing, none where nothing matches", () => {
    const card = cardAsHeld(toneCard(disagreeing, fiveExamples, []), { tempoBpm: 46, key: { root: 0, scale: "major" }, swing: null });

    expect([card.tempo.selected, card.key.selected, card.swing.selected]).toEqual([1, 1, null]);
  });

  it("is shown from the tone the project keeps, as the project holds it, and not without one", () => {
    const tone: KeptTone = { examples: fiveExamples, swing: { step: "1/16", percent: 58.2 }, swingOn: true, reading: disagreeing };
    const card = keptCardAsHeld({ ...emptyProject, tempoBpm: 140, key: null, tone });

    expect([card?.tempo.selected, card?.key.selected, card?.swing.selected, card?.names]).toEqual([3, null, 0, []]);
    expect(keptCardAsHeld({ ...emptyProject, tone: null })).toBeNull();
    expect(keptCardAsHeld(null)).toBeNull();
  });

  it("shows no drums for a tempo picked that has none, rather than another tempo's", () => {

    expect(drumsShown(disagreeing, 2)).toBeNull();
    expect(drumsShown(disagreeing, null)).toBe(disagreeing.tempo[0].drums);
  });
});

describe("Accepting the tone card", () => {
  it("asks for the ticked rows' chosen values, the lens only when picked and ticked, with every example and no name", () => {
    const card = toneCard(disagreeing, fiveExamples, ["Secret Song.mp3"]);
    const choices = { ...firstChoices(card), tempo: { ticked: true, chosen: 1 }, key: { ticked: true, chosen: 1 }, lens: { ticked: true, id: "jazz" } };

    const accepted = toneAccepted(card, choices, { lensChanged: true, lens: "jazz" });

    expect(accepted).toEqual({ tempoBpm: 46, key: { root: 0, scale: "major" }, lensChanged: true, lens: "jazz", examples: fiveExamples, swing: { step: "1/16", percent: 58.2 } });
    expect(JSON.stringify(accepted)).not.toContain("Secret");
  });

  it("leaves unticked rows and an unpicked lens as they are, and still keeps the tone", () => {
    const card = toneCard(disagreeing, fiveExamples, []);
    const none = { tempo: { ticked: false, chosen: 0 }, key: { ticked: false, chosen: 0 }, swing: { ticked: false, chosen: 0 }, lens: { ticked: true, id: null }, groove: false };

    expect(toneAccepted(card, none, { lensChanged: false, lens: null })).toEqual({ tempoBpm: null, key: null, lensChanged: false, lens: null, examples: fiveExamples, swing: null });
  });

  it("asks for a blend the card's groove made", () => {
    const card = toneCard(disagreeing, fiveExamples, []);
    const blend = { name: "Jazz harmony, Hip-hop groove & drums", parts: ["jazz.harmony", "hip-hop.groove"] };

    expect(toneAccepted(card, { ...firstChoices(card), groove: true }, { lensChanged: true, lens: blend })).toMatchObject({ lensChanged: true, lens: blend });
  });
});

describe("the groove the tone card suggests", () => {
  it("follows the tempo and swing chosen on the card, ticked or not", () => {
    const card = toneCard(disagreeing, fiveExamples, []);
    const tempos = card.tempo.choices.map((choice) => choice.value);
    const at = (bpm: number) => ({ ...firstChoices(card), tempo: { ticked: false, chosen: tempos.indexOf(bpm) } });

    expect(tempos).toContain(92);
    expect(cardGroove(card, at(92), null)?.part).toBe("hip-hop.groove");
    expect(cardGroove(card, at(184), null)?.part).toBe("metal.groove");
    expect(cardGroove(card, at(92), { lens: "rnb-gospel", why: "The clap on 2 and 4." })).toEqual({ part: "rnb-gospel.groove", why: "The clap on 2 and 4." });
  });
});

const kept: KeptTone = { examples: fiveExamples, swing: { step: "1/16", percent: 58 }, swingOn: true, reading: disagreeing };

const userSaid = (text: string): ModelMessage => ({ role: "user", text }) as ModelMessage;

describe("The <tone> block Claude reads", () => {
  it("says the tone in numbers: tempo groups, keys, swing kept, drums at the project's tempo, loudness and brightness", () => {
    const block = toneBlock(kept, 92);

    expect(block).toMatch(/^<tone examples="5">\n/);
    expect(block).toContain("Tempo: 92 bpm (examples 1, 2, 4) · 140 bpm (examples 3, 5).");
    expect(block).toContain("Key: A minor (examples 1, 2, 3) · C major (examples 4, 5).");
    expect(block).toContain("Swing: kept as the tone's, switched on: 16ths at 58 %, start swing from it; measured 16ths at 58.2 % (56–61 %), examples 1, 2, 3.");
    expect(block).toContain("Drums at 92 bpm, per step of a bar, % of bars with a hit (examples 1, 2, 4):\nlow: 90 0 0 0");
    expect(block).toContain("Loudness: −9 LUFS integrated (−10 to −8), crest 8 dB.");
    expect(block).not.toMatch(/\.mp3|\.m4a/);
  });

  it("goes in once per change, and says so once when the tone is gone", () => {
    const block = toneBlock(kept, 92);

    expect(toneToSend([], null, 92)).toBe("");
    expect(toneToSend([], kept, 92)).toBe(block);
    expect(toneToSend([userSaid(`<project_context>\n</project_context>\n\n${block}\n\nhi`)], kept, 92)).toBe("");
    expect(toneToSend([userSaid(block)], { ...kept, swing: null }, 92)).toContain("Swing: none kept");
    expect(toneToSend([userSaid(block)], { ...kept, swingOn: false }, 92)).toContain("Swing: the tone's (16ths at 58 %) switched off: start from straight timing; measured");
    const gone = toneToSend([userSaid(block)], null, 92);
    expect(gone).toContain("This project has no tone now");
    expect(toneToSend([userSaid(block), userSaid(gone)], null, 92)).toBe("");
  });
});

describe("What set_the_tone tells Claude", () => {
  it("says the card is showing, what was read and what is selected, and that nothing changed yet", () => {
    const words = toneShownWords(toneCard(tied, [anExample(92), anExample(140)], ["a.mp3", "b.mp3"]));

    expect(words).toContain("Nothing has changed yet");
    expect(words).toContain("Key: A minor (example 1) · E major (example 2).");
    expect(words).toContain("Selected: tempo none (the examples tie); key none (the examples tie); swing none read.");
    expect(words).not.toContain("a.mp3");
  });
});
