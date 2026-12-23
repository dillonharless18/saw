import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

import { isChatToolName } from "../chat/toolActivity";
import earlierCards from "./fixtures/lensCardsBefore47.json";
import { BLEND_LIMIT, LENS_SET_ASIDE, LENSES, NO_LENS, PART_KINDS, blendLens, blendNamed, blendOf, blendTokens, clashesOf, harmonyOf, lensBlock, lensNamed, lensOf, lensToSend, lensTokens, partIdOf, partPicked, partToDrop, partTokens, sourcesHeading, type PartPicked } from "./lenses";
import type { ModelMessage } from "./provider";

const LIVING_PEOPLE_THE_FEATURE_DRAWS_ON = ["Pattison", "Katz", "Senior", "Gjerdingen"];
const PLAIN_LINE_LONGEST = 160;
const IMITATION = /in the style of|sound(s)? like|imitat|copy the|à la/i;
const NUMERALS_AND_PLACES = /^(?:b?[IV]+(?:7|maj7)?|Nashville)$/;

const midSentenceCapitals = (text: string): string[] =>
  text
    .split(/(?<=[.:!?])\s+/)
    .flatMap((sentence) => sentence.split(/\s+/).slice(1))
    .map((word) => word.replace(/[^\p{L}\d#]/gu, ""))
    .filter((word) => /^\p{Lu}/u.test(word) && !NUMERALS_AND_PLACES.test(word));

describe("lenses", () => {
  it("are genres, each a card of a few hundred tokens", () => {
    expect(LENSES.map((lens) => lens.id)).toEqual(["jazz", "classical", "pop", "rock", "country", "electronic", "hip-hop", "rnb-gospel", "latin", "metal", "blues", "house", "dubstep", "afrobeats", "reggae", "scoring", "prog-metal"]);
    for (const lens of LENSES) {
      expect(lensTokens(lens), lens.id).toBeGreaterThan(150);
      expect(lensTokens(lens), lens.id).toBeLessThan(450);
    }
  });

  it("describe methods: no card names a person or asks Claude to imitate someone's style", () => {
    expect(midSentenceCapitals("Comp as Somebody Else would. Then rest on IV.")).toEqual(["Somebody", "Else"]);
    for (const lens of LENSES) {
      expect(midSentenceCapitals(lens.card), lens.id).toEqual([]);
      expect(lens.card, lens.id).not.toMatch(IMITATION);
      for (const name of LIVING_PEOPLE_THE_FEATURE_DRAWS_ON) expect(lens.card, lens.id).not.toContain(name);
    }
  });

  describe("are made of parts", () => {
    const sentencesOf = (text: string): string[] => text.split(/(?<=[.!?])\s+/);
    const kindOrder = (kind: string) => PART_KINDS.findIndex((each) => each.id === kind);
    const CARD_LIMIT = 450;
    const SOURCES_FILES = LENSES.map((lens) => lens.id);
    const sourcesFile = (id: string) => readFileSync(join(__dirname, "../../docs/lenses", `${id}.md`), "utf8");

    it("of seven kinds, in the order a card reads", () => {
      expect(PART_KINDS.map((kind) => kind.name)).toEqual(["Harmony", "Melody", "Groove & drums", "Bass", "Form & arrangement", "Sound & mix", "Words"]);
    });

    it.each(LENSES.map((lens) => ({ id: lens.id, lens })))("$id has at most one part of each kind, each with text, a sources heading and its tools", ({ lens }) => {
      const kinds = lens.parts.map((part) => part.kind);
      expect(new Set(kinds).size).toBe(kinds.length);
      expect(kinds.map(kindOrder)).toEqual([...kinds.map(kindOrder)].sort((a, b) => a - b));
      for (const part of lens.parts) {
        expect(part.text.trim(), `${lens.id} ${part.kind}`).not.toBe("");
        expect(sourcesHeading(part)).toMatch(/^### \S/);
        for (const tool of part.leansOn) expect(isChatToolName(tool), `${lens.id} ${part.kind}: ${tool}`).toBe(true);
      }
    });

    it("head a part's sources with its kind's name", () => {
      const metal = lensOf("metal")!;
      expect(metal.parts.map(sourcesHeading)).toEqual(["### Harmony", "### Groove & drums", "### Sound & mix"]);
    });

    it.each(LENSES.map((lens) => ({ id: lens.id, lens })))("$id's card is its parts joined in kind order, and its tools are theirs", ({ lens }) => {
      expect(lens.card).toBe(lens.parts.map((part) => part.text).join(" "));
      expect(lens.leansOn).toEqual([...new Set(lens.parts.flatMap((part) => part.leansOn))]);
    });

    const REWORDED_SINCE_THE_EARLIER_CARDS: Readonly<Record<string, readonly (readonly [string, string])[]>> = {
      "hip-hop": [
        ["Its records loop a sample", "Boom bap records loop a sample"],
        ["The 808 is kick and bass", "In trap, the 808 is kick and bass"],
        ["Dropping the drums at a section's start", "In trap, dropping the drums at a section's start"],
        ["The genre is sparse:", "Trap is sparse:"],
      ],
      latin: [
        ["The piano repeats a syncopated montuno", "In salsa, the piano repeats a syncopated montuno"],
        ["The bass anticipates:", "In salsa, the bass anticipates:"],
        ["Brass and saxes fill out the band.", "In salsa, brass and saxes fill out the band."],
        ["The clave is often only implied", "In salsa, the clave is often only implied"],
        [
          "the drum kit here has no clave, cowbell or timbales, so salsa's clave, cascara and bell parts can't be played as written: say so.",
          "played, it goes on the clave pad, and bell patterns go on the cowbell. The cascara is played on a timbale's shell, which the kit lacks: say so.",
        ],
      ],
      jazz: [
        ["above all ii–V–I", "often as ii–V–I"],
        ["(b9, #9, b13) and #11 on", "(b9, #9, b13) on"],
      ],
      classical: [["its usual upper voices", "its usual melody"]],
      pop: [
        ["Harmony can be a loop of four diatonic chords, as the interest is in the melody and rhythm.", "Harmony is often a loop of four chords repeated through a section, such as vi–IV–I–V."],
        ["and the title falls on its strongest note.", "and often carries the title."],
        ["The arrangement adds and takes away parts so each chorus is the biggest moment, often with a breakdown before the last one.", "The arrangement adds parts as the song goes on, so the last chorus is the biggest moment, often after a stripped-back section."],
        ["sits on top and clear, and the whole is loud and even, as streaming expects.", "sits centred, forward and clear. Streaming services turn loud masters down to one level, so don't trade dynamics for loudness."],
        ["on strong beats and long notes, weak ones on short notes off the beat.", "on strong beats, weak ones off them."],
      ],
      rock: [
        ["Riffs and power chords drive it:", "Riffs and power chords drive rock:"],
        ["Drums and bass stay tight to the grid while vocals and leads may push and pull.", "The drums keep a steady pulse; the bass or a vocal may sit a touch ahead of or behind it, by choice."],
        ["full choruses, a bridge or solo for contrast.", "then full choruses and solos."],
      ],
      country: [
        ["with a secondary dominant (II7 going to V) for colour.", "with the II made major, often II7, going to V for colour."],
        ["a train beat, a shuffle, a two-step or a straight ballad.", "a train beat, a two-beat, a shuffle, a waltz or a ballad."],
        ["in plain, specific words, turns it in the chorus, and makes the title the hook.", "in plain, specific words: the verses move it on, and the chorus sums it up around the title, its hook."],
      ],
      electronic: [
        ["Give each part its own range of frequencies.", "Give each part its own range of frequencies, and keep the kick and bass clear of each other."],
        ["The mix is loud and steady, with the kick and bass kept clear of each other.", ""],
      ],
      metal: [
        ["Riffs carry it,", "Riffs carry metal,"],
        ["short notes on the pedal,", "short notes on a low pedal,"],
        [
          "The kit here has no ride, crash or china and there is no guitar sound: say so; use hats, and the bass or the lead an octave up.",
          "There is no guitar sound here: say so; use the bass, or the lead an octave up. The ride part often goes on the crash or china.",
        ],
      ],
    };

    const reworded = (id: string, sentence: string): string[] =>
      sentencesOf((REWORDED_SINCE_THE_EARLIER_CARDS[id] ?? []).reduce((text, [was, now]) => text.replace(was, now), sentence)).filter((each) => each !== "");

    it.each(Object.entries(earlierCards).map(([id, card]) => ({ id, card })))("$id keeps every sentence of its earlier single card in exactly one part, naming what it points to where a part alone would lose it, and adds none", ({ id, card }) => {
      const lens = lensOf(id)!;
      const kept = sentencesOf(card).flatMap((sentence) => reworded(id, sentence));
      const homes = (sentence: string) => lens.parts.filter((part) => sentencesOf(part.text).includes(sentence)).length;
      for (const sentence of kept) expect(homes(sentence), sentence).toBe(1);
      expect(sentencesOf(lens.card).sort()).toEqual([...kept].sort());
    });

    it("each change is in exactly one sentence of the earlier card", () => {
      for (const [id, changes] of Object.entries(REWORDED_SINCE_THE_EARLIER_CARDS)) {
        const earlier = sentencesOf(earlierCards[id as keyof typeof earlierCards]);
        for (const [was] of changes) expect(earlier.filter((sentence) => sentence.includes(was)), `${id}: ${was}`).toHaveLength(1);
      }
    });

    it("every built-in lens has a Harmony part, which carries its voice-leading rules and whether it offers schemata", () => {
      for (const lens of LENSES) expect(harmonyOf(lens), lens.id).toMatchObject({ kind: "harmony", voiceLeading: { ruleSet: expect.any(String) }, offersSchemata: expect.any(Boolean) });
    });

    it.each(LENSES.map((lens) => ({ id: lens.id, lens })))("$id's parts each fit in a card, and together make its cost", ({ lens }) => {
      const wrapper = lensTokens({ ...lens, card: "" });
      const roundingUpEachPart = lens.parts.length;
      const parts = lens.parts.map(partTokens);
      for (const [index, tokens] of parts.entries()) {
        expect(tokens, lens.parts[index].kind).toBeGreaterThan(0);
        expect(tokens, lens.parts[index].kind).toBeLessThan(CARD_LIMIT - wrapper);
      }
      expect(Math.abs(wrapper + parts.reduce((sum, tokens) => sum + tokens, 0) - lensTokens(lens))).toBeLessThanOrEqual(roundingUpEachPart);
    });

    it.each(SOURCES_FILES)("%s's sources file is headed by its parts, in card order", (id) => {
      const headings = sourcesFile(id).split("\n").filter((line) => line.startsWith("### "));
      expect(headings).toEqual(lensOf(id)!.parts.map(sourcesHeading));
    });

    const grooveSources = (id: string): string | undefined => sourcesFile(id).split(/^### /m).find((section) => section.startsWith("Groove & drums\n"));

    const grooveOf = (id: string) => lensOf(id)!.parts.find((part) => part.kind === "groove");
    const withoutGroove = SOURCES_FILES.filter((id) => grooveOf(id) === undefined);
    const untagged = SOURCES_FILES.filter((id) => grooveOf(id) !== undefined && grooveOf(id)!.beat.tempo === undefined);
    const tagged = SOURCES_FILES.filter((id) => grooveOf(id)?.beat.tempo !== undefined);

    it.each(withoutGroove)("%s's sources file says the lens has no Groove & drums part", (id) => {
      expect(sourcesFile(id)).toContain("No Groove & drums part");
    });

    it.each(untagged)("%s's sources file says under Groove & drums that its part has no tempo tag", (id) => {
      expect(grooveSources(id)).toMatch(/\bNo tempo tag\b/);
    });

    it.each(tagged)("%s's sources file says under Groove & drums which ranges its part is tagged with", (id) => {
      for (const { low, high } of grooveOf(id)!.beat.tempo!) expect(grooveSources(id)).toMatch(new RegExp(`Tagged [^\\n]*${low}–${high} bpm`));
    });
  });

  it("give every part a plain line of what it will change: one short sentence, naming no one, for the screen and never sent", () => {
    for (const lens of LENSES)
      for (const part of lens.parts) {
        const where = `${lens.id}.${part.kind}`;
        expect(part.plain.trim(), where).not.toBe("");
        expect(part.plain.length, where).toBeLessThanOrEqual(PLAIN_LINE_LONGEST);
        expect(part.plain, where).toMatch(/^\p{Lu}[^]*\.$/u);
        expect(part.plain.slice(0, -1), where).not.toMatch(/[.!?] /);
        expect(midSentenceCapitals(part.plain).filter((word) => !["Claude", "SAWs", "SAW"].includes(word)), where).toEqual([]);
        expect(lensBlock(lens), where).not.toContain(part.plain);
      }
  });

  it("lean only on tools Claude has", () => {
    for (const lens of LENSES) {
      expect(lens.leansOn.length, lens.id).toBeGreaterThan(0);
      for (const tool of lens.leansOn) expect(isChatToolName(tool), `${lens.id}: ${tool}`).toBe(true);
    }
  });

  it.each([
    { id: "hip-hop", asks: "the drum patterns, swing and glide", leansOn: ["write_pattern", "transform_notes", "change_track"] },
    { id: "rnb-gospel", asks: "the voicings, the gospel chord moves and swing", leansOn: ["voice_chords", "rewrite_chords", "transform_notes"] },
    { id: "latin", asks: "the dembow pattern and the sounds it names", leansOn: ["write_pattern", "change_track"] },
    { id: "metal", asks: "riffs and drums as notes, sounds and the mix", leansOn: ["write_notes", "transform_notes", "change_track", "check_mix"] },
    { id: "blues", asks: "the 12-bar written from numbers, the shuffle swung, and the sounds it names", leansOn: ["write_from_numbers", "write_notes", "transform_notes", "change_track"] },
    { id: "house", asks: "voicings for its stabs, the house pattern and swing, copied 16-bar blocks, and the sounds it names", leansOn: ["voice_chords", "write_pattern", "transform_notes", "copy_bars", "change_track"] },
    { id: "dubstep", asks: "drums as notes, swing, copied two-bar loops, the sub bass's glide, the sounds it names and the mix", leansOn: ["write_notes", "transform_notes", "copy_bars", "change_track", "check_mix"] },
    { id: "afrobeats", asks: "voicings for its jazzy chords, drums as notes, copied four-bar loops, the sounds it names and the mix", leansOn: ["voice_chords", "write_notes", "copy_bars", "change_track", "check_mix"] },
    { id: "reggae", asks: "the one drop pattern, rockers, steppers and the skank as notes, swing, copied riddim loops, the sounds it names and the mix", leansOn: ["write_pattern", "write_notes", "transform_notes", "copy_bars", "change_track", "check_mix"] },
    { id: "scoring", asks: "reharmonised themes, themes transposed, lengthened and repeated, cues and layers on their own tracks, the tempo nudged for a hit, and instrument plugins", leansOn: ["rewrite_chords", "transform_notes", "copy_bars", "change_track", "set_project"] },
    { id: "prog-metal", asks: "riffs, leads and drums as notes across the song's bars, riffs repeated and brought back changed or in another key, and the sounds it names", leansOn: ["write_notes", "copy_bars", "transform_notes", "change_track"] },
  ])("$id leans on what its card asks for: $asks", ({ id, leansOn }) => {
    expect(lensOf(id)?.leansOn).toEqual(leansOn);
  });

  it.each([
    { id: "latin", calls: "clave direction a guide, not a rule", words: "clave direction is a guide, not a rule" },
    { id: "metal", calls: "even or varied double-kick hits a choice", words: "even or varied hits are a choice" },
    { id: "blues", calls: "the minor blues' last phrase a choice", words: "ii–V–i or bVI7–V7–i, a choice" },
    { id: "house", calls: "how much the 16ths swing a choice", words: "how much the 16ths swing is a choice" },
    { id: "dubstep", calls: "straight or swung a choice", words: "Straight or swung is a choice" },
    { id: "afrobeats", calls: "where the afrobeats kick lands a choice", words: "or on 1 and 3, a choice" },
    { id: "afrobeats", calls: "percussive or soulful singing a choice", words: "percussive or smooth and soulful, a choice" },
    { id: "reggae", calls: "a single or doubled chop a choice", words: "Single or double chop is a choice" },
    { id: "reggae", calls: "straight hats a choice", words: "Hats are usually swung; straight is a choice" },
    { id: "scoring", calls: "audible or seamless joins between a game's segments a choice", words: "joined audibly or seamlessly, a choice" },
    { id: "prog-metal", calls: "opening on riffs heard once a choice", words: "opening on riffs heard once each before repeats is a choice" },
    { id: "prog-metal", calls: "changing key by section or holding one a choice", words: "Changing key by section or holding one is a choice" },
  ])("$id calls $calls, as its sources disagree", ({ id, words }) => {
    expect(lensOf(id)?.card).toContain(words);
  });

  it("blues names its blue notes, b3, b5 and b7, as belonging outside the key, so the key rule says so rather than calling them wrong", () => {
    const card = lensOf("blues")!.card;
    for (const note of ["b3", "b5", "b7"]) expect(card).toContain(note);
    expect(card).toContain("Blue notes belong here, outside the key");
    expect(card).toContain("never call them wrong");
  });

  it("tag a groove with a tempo only where its sources give the style's usual range: these grooves and ranges, no others", () => {
    const tagged = LENSES.flatMap((lens) => lens.parts.filter((part) => part.kind === "groove" && part.beat.tempo !== undefined).map((part) => [lens.id, part.beat.tempo]));

    expect(Object.fromEntries(tagged)).toEqual({
      "hip-hop": [{ low: 85, high: 95 }, { low: 140, high: 160 }],
      house: [{ low: 115, high: 130 }],
      dubstep: [{ low: 135, high: 145 }],
    });
  });

  it.each([
    { id: "hip-hop", covers: "boom bap and trap, each with a sourced range, so it carries both", tagged: [{ low: 85, high: 95 }, { low: 140, high: 160 }], text: ["85–95", "140–160"] },
    { id: "latin", covers: "salsa, with no sourced range, and reggaeton, with one, so it carries none and its text keeps reggaeton's", tagged: undefined, text: ["85–100"] },
    { id: "afrobeats", covers: "afrobeats, with no sourced range, and amapiano, with one, so it carries none and its text keeps amapiano's", tagged: undefined, text: ["108–115"] },
    { id: "reggae", covers: "reggae, which no teaching or professional source gives a usual range, so it carries none and its text gives no figure", tagged: undefined, text: [] },
    { id: "electronic", covers: "electronic music at large, naming house and techno only as examples, so it carries none", tagged: undefined, text: [] },
  ])("tag $id's groove, which covers $covers", ({ id, tagged, text }) => {
    const groove = lensOf(id)!.parts.find((part) => part.kind === "groove")!;

    expect(groove.beat.tempo).toEqual(tagged);
    for (const range of text) expect(groove.text).toContain(range);
  });

  it("state every tagged tempo in the card's own text, so Claude reads the range it is checked against", () => {
    for (const lens of LENSES)
      for (const part of lens.parts)
        for (const { low, high } of part.beat.tempo ?? []) expect(lens.card, `${lens.id}.${part.kind}`).toContain(`${low}–${high}`);
  });

  it.each([
    { id: "blues", tags: "swung, as its sources call the shuffle its feel, and no tempo, as none gives a range", beat: { feel: "swung" } },
    { id: "metal", tags: "straight and no tempo, as no source gives metal's range, only one exercise or a top speed (bug 383)", beat: { feel: "straight" } },
    { id: "house", tags: "115–130 bpm, the range its sources give, and no feel, as they disagree on swing", beat: { tempo: [{ low: 115, high: 130 }] } },
    { id: "prog-metal", tags: "nothing, as no source gives prog metal's range or calls its feel straight or swung", beat: {} },
    { id: "dubstep", tags: "135–145 bpm, the range its sources give counted in full time, and no feel, as they disagree on swing", beat: { tempo: [{ low: 135, high: 145 }] } },
  ])("$id tags its groove $tags", ({ id, beat }) => {
    expect(lensOf(id)!.parts.find((part) => part.kind === "groove")?.beat).toEqual(beat);
  });

  it("no card or plain line still says the kit lacks a clave, cowbell, timbales, shaker, conga or tambourine, and salsa's and house's cards send them to their pads", () => {
    const saidBeforeTheKitHadThem = ["no clave, cowbell or timbales", "filter curve, shaker or conga", "or tambourine here", "no shaker, conga"];
    for (const lens of LENSES) {
      for (const part of lens.parts) {
        for (const gone of saidBeforeTheKitHadThem) expect(`${part.plain} ${part.text}`, `${lens.id} ${part.kind}`).not.toContain(gone);
      }
    }
    expect(lensOf("latin")!.card).toContain("played, it goes on the clave pad, and bell patterns go on the cowbell. The cascara is played on a timbale's shell, which the kit lacks: say so.");
    expect(lensOf("house")!.card).toContain("There is no sidechain or filter curve here: say so (the rimshot, shaker and conga have pads), place the bass");
  });

  it("house's card covers deep, tech, Chicago and French house", () => {
    const card = lensOf("house")!.card;
    for (const subgenre of ["Deep house", "Tech house", "Chicago house", "French house"]) expect(card).toContain(subgenre);
  });

  it("dubstep's card writes the half-time snare on beat 3 at full tempo, has Claude say which of its sounds SAW can't play, and leaves the wobble's notes for later", () => {
    const card = lensOf("dubstep")!.card;
    expect(card).toContain("snare on beat 3");
    expect(card).toContain("There is no wobble (a filter swept in time), growl, sidechain or filter curve here: say so");
    expect(card).toContain("(rimshots go on the rim, a tambourine on its pad), and write the bass's notes and rhythm for a wobble added later");
    expect(card).toContain("need effect plugins found here");
  });

  it("afrobeats' card calls the afrobeats kick common practice, not taught, and has Claude say which of its sounds SAW can't play", () => {
    const card = lensOf("afrobeats")!.card;
    expect(card).toContain("Where the afrobeats kick lands is common practice, not taught");
    expect(card).toContain("There is no log drum sound here: say so.");
    expect(card).toContain("The shaker's 16ths go on the shaker pad, loud on the 8ths and softer between, and the congas on the conga pads.");
  });

  it("reggae's card writes in the count with the drop on beat 3, where the skank is on 2 and 4, names the half-tempo count's ands as the same groove, settles rockers and steppers, and has Claude say which of its sounds SAW can't play", () => {
    const card = lensOf("reggae")!.card;
    expect(card).toContain("Write the drop on beat 3, as write_pattern's one drop does");
    expect(card).toContain("The skank, short chords, hits 2 and 4");
    expect(card).toContain("at half this tempo, two bars as one, the drop falls on 2 and 4 and the skank on every and, the same groove");
    expect(card).toContain("Rockers: kick on 1 and 3. Steppers: kick on every beat.");
    expect(card).toContain("No guitar, melodica, tape echo or spring reverb here: say so");
    expect(card).toContain("A rim on the last 8th closes each four bars.");
    expect(card).not.toMatch(/\d+–\d+ bpm/);
  });

  it("scoring's card asks for nothing SAW can't do: it says what's missing, points to instrument plugins for the orchestra SAW's sounds lack, lands a hit by nudging the one tempo onto a bar line, and names the ways a theme comes back changed", () => {
    const card = lensOf("scoring")!.card;
    expect(card).toContain("There's no picture, timecode, hit point, or tempo or meter change here: say so");
    expect(card).toContain("For a choir, harp, timpani or celeste, use an instrument plugin found here, or say so");
    expect(card).toContain("to land one hit, nudge the tempo so it falls on a bar line");
    expect(card).toContain("Spot first: agree where each cue starts and stops and what it does");
    for (const change of ["another key or mode", "inverted", "longer or shorter notes", "a fragment", "reharmonised", "another instrument"]) expect(card).toContain(change);
    for (const game of ["loops whose end leads back to their start", "layers on one tempo, key and length", "segments starting on bar lines"]) expect(card).toContain(game);
    expect(card).not.toMatch(/tempo map|marker|\d+ bpm|another (meter|tempo)/);
  });

  it("prog metal's card says its terms plainly and asks for nothing SAW can't do: it names the one tempo and meter a song has and writes other meters as riffs across the bars", () => {
    const card = lensOf("prog-metal")!.card;
    for (const term of ["An odd meter has 5, 7 or 11 beats or 8ths a bar, felt in groups of 2, 3 or 4", "Changing meters vary bar lengths, as 4/4 then 7/8", "In a polymeter a riff of one length loops over a beat of another", "Half time (snare on 3)", "a breakdown: heavy, slower-feeling"]) expect(card).toContain(term);
    expect(card).toContain("A song here has one tempo and one meter, fixed when made (4/4, 3/4, 2/4, 5/4, 6/8 or 12/8): say so");
    expect(card).toContain("as riffs of their length across its bars, which won't show them");
    expect(card).toContain("No guitar sound or built-in distortion here: say so");
    for (const mode of ["dorian (minor with a major 6th)", "lydian (major with a raised 4th)", "phrygian (minor with a flat 2nd)"]) expect(card).toContain(mode);
    expect(card).not.toMatch(/\d+ bpm|set_project|change the meter|tempo map/);
  });

  it("are found by id, and an id SAW doesn't know is no lens", () => {
    expect(lensOf("jazz")?.name).toBe("Jazz");
    expect(lensOf(null)).toBe(NO_LENS);
    expect(lensOf("polka")).toBe(NO_LENS);
    expect(lensNamed(null)).toBe("No lens");
    expect(lensNamed("rock")).toBe("Rock");
    expect(lensNamed("hip-hop")).toBe("Hip-hop");
    expect(lensNamed("rnb-gospel")).toBe("R&B & Gospel");
    expect(lensNamed("latin")).toBe("Latin");
    expect(lensNamed("metal")).toBe("Metal");
    expect(lensNamed("blues")).toBe("Blues");
    expect(lensNamed("house")).toBe("House");
    expect(lensNamed("dubstep")).toBe("Dubstep");
    expect(lensNamed("afrobeats")).toBe("Afrobeats");
    expect(lensNamed("reggae")).toBe("Reggae");
    expect(lensNamed("scoring")).toBe("Scoring");
    expect(lensNamed("prog-metal")).toBe("Prog Metal");
  });

  it("send their card in a block that names the lens and says what wins over it", () => {
    const jazz = lensOf("jazz")!;
    const block = lensBlock(jazz);

    expect(block.startsWith('<lens name="Jazz">\n')).toBe(true);
    expect(block.endsWith("\n</lens>")).toBe(true);
    expect(block).toContain(jazz.card);
    expect(block).toContain("This project's lens is Jazz, replacing any lens in earlier messages");
    expect(block).toContain("What the user asks for wins over the lens");
    expect(block).toContain("voice_chords");
    expect(lensTokens(jazz)).toBe(Math.ceil(block.length / 4));
  });

  describe("are sent once, when the conversation has not yet been told", () => {
    const jazz = lensOf("jazz")!;
    const rock = lensOf("rock")!;
    const asked = (text: string): ModelMessage => ({ role: "user", text });
    const told = (content: string): ModelMessage => ({ role: "toolResults", results: [{ callId: "1", content, isError: false }] });

    it("send nothing when no lens was ever picked", () => {
      expect(lensToSend([], NO_LENS)).toBe("");
      expect(lensToSend([asked("hello")], NO_LENS)).toBe("");
    });

    it("send the card when the lens is new to the conversation, and not again", () => {
      expect(lensToSend([asked("hello")], jazz)).toBe(lensBlock(jazz));
      expect(lensToSend([asked(lensBlock(jazz)), asked("more")], jazz)).toBe("");
      expect(lensToSend([told(lensBlock(jazz))], jazz)).toBe("");
    });

    it("send the new card when the lens changes, as the latest block wins", () => {
      expect(lensToSend([asked(lensBlock(jazz))], rock)).toBe(lensBlock(rock));
      expect(lensToSend([asked(lensBlock(rock)), asked(lensBlock(jazz))], rock)).toBe(lensBlock(rock));
    });

    it("send a lens again when only its parts changed under the same name, as a saved lens deleted and saved again may", () => {
      const before = lensOf({ name: "Jazz-metal", parts: ["jazz.harmony", "metal.groove"] })!;
      const after = lensOf({ name: "Jazz-metal", parts: ["rock.harmony", "metal.groove"] })!;

      expect(lensToSend([asked(lensBlock(before))], after)).toBe(lensBlock(after));
      expect(lensToSend([asked(lensBlock(before))], before)).toBe("");
    });

    it("say once that there is no lens now, when one was taken away", () => {
      expect(lensToSend([asked(lensBlock(jazz))], NO_LENS)).toBe(LENS_SET_ASIDE);
      expect(lensToSend([asked(lensBlock(jazz)), told(LENS_SET_ASIDE)], NO_LENS)).toBe("");
    });
  });
});

describe("a blend", () => {
  const picked = (...ids: string[]): PartPicked[] => ids.map((id) => partPicked(id)!);
  const blendOfIds = (...ids: string[]) => {
    const { picked: parts } = blendOf(picked(...ids));
    return blendLens(blendNamed(parts), parts);
  };

  it("finds a part by <lens>.<kind>, and nothing for a lens or a kind it doesn't have", () => {
    expect(partIdOf(partPicked("jazz.harmony")!)).toBe("jazz.harmony");
    expect(partPicked("metal.groove")?.part.text).toContain("blast beat");
    for (const unknown of ["metal.bass", "polka.harmony", "jazz", "jazz.harmony.more", ""]) expect(partPicked(unknown), unknown).toBeUndefined();
  });

  it("holds one part of each kind, a later part of a kind replacing the earlier, in kind order", () => {
    const { picked: parts, replaced } = blendOf(picked("hip-hop.bass", "jazz.harmony", "metal.groove", "rock.harmony"));

    expect(parts.map(partIdOf)).toEqual(["rock.harmony", "metal.groove", "hip-hop.bass"]);
    expect(replaced.map(([was, by]) => [partIdOf(was), partIdOf(by)])).toEqual([["jazz.harmony", "rock.harmony"]]);
  });

  it("keeps its name, whatever characters it holds, inside the name of its block, so the block is found again", () => {
    const named = lensOf({ name: "Jazzy'>\nA second line\n<x a='", parts: ["jazz.harmony"] })!;
    const plain = lensOf({ name: "Jazzy", parts: ["jazz.harmony"] })!;
    const block = lensBlock(named);

    expect(block.split("\n")[0]).toBe(`<lens name="Jazzy'\\u003e\\nA second line\\n\\u003cx a='">`);
    expect(block.split("\n")).toHaveLength(lensBlock(plain).split("\n").length);
    expect(lensBlock(plain).split("\n")[0]).toBe('<lens name="Jazzy">');
    expect(lensToSend([{ role: "user", text: block }], named)).toBe("");
  });

  it("cannot be made of two parts of one kind: the lens refuses them", () => {
    expect(() => blendLens("Two harmonies", picked("jazz.harmony", "rock.harmony"))).toThrow("two Harmony parts");
  });

  it("is named by its parts, and sends a block that heads each part with its kind and lens and ends with the clash line", () => {
    const blend = blendOfIds("hip-hop.bass", "jazz.harmony", "metal.groove");
    const block = lensBlock(blend);

    expect(blend.name).toBe("Jazz harmony, Metal groove & drums, Hip-hop bass");
    expect(block.startsWith('<lens name="Jazz harmony, Metal groove & drums, Hip-hop bass">\nThis project\'s lens is a blend of the parts below')).toBe(true);
    expect(block).toContain(`\nHarmony, from Jazz: ${partPicked("jazz.harmony")!.part.text}\nGroove & drums, from Metal: `);
    expect(block).toContain(`\nBass, from Hip-hop: ${partPicked("hip-hop.bass")!.part.text}\n`);
    expect(block).toContain("Where these parts disagree on feel or tempo, follow Groove & drums; on anything else, choose, and tell the user what you chose.");
    expect(block).toContain("What the user asks for wins over the lens");
    expect(blend.leansOn).toEqual(["voice_chords", "suggest_substitutions", "rewrite_chords", "write_notes", "transform_notes", "change_track"]);
  });

  it("with no groove says Claude settles any disagreement", () => {
    expect(lensBlock(blendOfIds("jazz.harmony", "pop.words"))).toContain("\nWhere these parts disagree, choose, and tell the user what you chose.\n");
  });

  it("takes its voice-leading rules from its Harmony part, and none without one", () => {
    expect(harmonyOf(blendOfIds("rock.harmony", "jazz.bass"))?.voiceLeading).toEqual(harmonyOf(lensOf("rock")!)?.voiceLeading);
    expect(harmonyOf(blendOfIds("metal.groove", "jazz.bass"))).toBeUndefined();
  });

  it("is sent once, and again when its parts change", () => {
    const first = blendOfIds("jazz.harmony", "metal.groove");
    const second = blendOfIds("jazz.harmony", "rock.groove");
    const asked = (text: string): ModelMessage => ({ role: "user", text });

    expect(lensToSend([asked(lensBlock(first))], first)).toBe("");
    expect(lensToSend([asked(lensBlock(first))], second)).toBe(lensBlock(second));
  });

  it("is what the project keeps, found again from its name and part ids, dropping a part SAW no longer has", () => {
    const kept = lensOf({ name: "Jazz harmony, Metal groove & drums", parts: ["jazz.harmony", "metal.groove", "jazz.sitar"] })!;

    expect(kept.name).toBe("Jazz harmony, Metal groove & drums");
    expect(kept.parts.map((each) => each.kind)).toEqual(["harmony", "groove"]);
    expect(lensOf({ name: "Gone", parts: ["polka.harmony"] })).toBe(NO_LENS);
  });

  describe("clashes", () => {
    it("flag a feel the groove doesn't play: Metal groove & drums with Jazz bass", () => {
      expect(clashesOf(picked("metal.groove", "jazz.bass"))).toEqual(["Jazz bass assumes a swung feel; Metal groove & drums is straight: follow the groove."]);
    });

    it("flag a tempo outside the groove's: House groove & drums with Hip-hop harmony (boom bap)", () => {
      expect(clashesOf(picked("hip-hop.harmony", "house.groove"))).toEqual(["Hip-hop harmony assumes 85–95 bpm; House groove & drums runs at 115–130 bpm: follow the groove."]);
    });

    it("flag no tempo against Metal's groove (bug 383) or Latin's, which state none", () => {
      expect(clashesOf(picked("hip-hop.harmony", "metal.groove"))).toEqual([]);
      expect(clashesOf(picked("hip-hop.harmony", "latin.groove"))).toEqual([]);
    });

    it("flag nothing where tempos meet, feels agree, a part assumes nothing, or there is no groove", () => {
      expect(clashesOf(picked("metal.groove", "hip-hop.bass"))).toEqual([]);
      expect(clashesOf(picked("jazz.groove", "jazz.bass"))).toEqual([]);
      expect(clashesOf(picked("metal.groove", "jazz.harmony", "pop.words"))).toEqual([]);
      expect(clashesOf(picked("hip-hop.harmony", "jazz.bass"))).toEqual([]);
    });
  });

  describe("cost", () => {
    const overByAPart = picked("rnb-gospel.harmony", "latin.groove", "hip-hop.bass", "pop.melody");
    const overByMore = picked("rnb-gospel.harmony", "pop.melody", "latin.groove", "hip-hop.bass", "pop.form", "metal.sound", "pop.words");

    it("is counted on the whole block, as for a lens", () => {
      expect(blendTokens(overByAPart)).toBe(lensTokens(blendLens(blendNamed(overByAPart), overByAPart)));
    });

    it("can pass what a blend may have; dropping the smallest part that is enough brings it back within", () => {
      expect(blendTokens(overByAPart)).toBeGreaterThan(BLEND_LIMIT);

      const dropped = partToDrop(overByAPart);
      const left = overByAPart.filter((each) => each !== dropped);

      expect(blendTokens(left)).toBeLessThanOrEqual(BLEND_LIMIT);
      expect(partIdOf(dropped)).toBe("hip-hop.bass");
    });

    it("names the largest part to drop when no one part is enough", () => {
      expect(partIdOf(partToDrop(overByMore))).toBe("latin.groove");
    });
  });
});
