import { describe, expect, it } from "vitest";
import { BAR, BASS, BEAT, barsOf, HALF_BEAT, IN_A_MINOR, KEYS, line, noteOn, songOf } from "../../testing/whyPassages";
import type { ProjectView } from "../../bridge";
import { selectedBars, whyFacts, whyFactsText, whyQuestion } from "./whyFacts";
import { pitchesOf } from "../../testing/chordsForTests";

const twoFiveOne = songOf(barsOf(KEYS, "D3 F3 A3 C4", "G2 F3 B3 D4", "C3 E3 G3 B3"));
const borrowed = songOf(barsOf(KEYS, "C3 E3 G3", "C3 F3 A3", "C3 F3 Ab3", "C3 E3 G3"));
const bassLine = [noteOn(BASS, pitchesOf("C2")[0], 0, HALF_BEAT), ...line(BASS, "C2 G2 Bb2", HALF_BEAT)];
const syncopatedBass = songOf(bassLine);
const parallelFifths = songOf([...line(KEYS, "G4 A4", 0), ...line(BASS, "C3 D3", 0)]);
const plainLoop = songOf([...barsOf(KEYS, "C4 E4 G4", "C4 E4 A4", "C4 E4 G4", "C4 E4 A4"), ...[0, 1, 2, 3].flatMap((bar) => line(BASS, bar % 2 === 0 ? "C3 C3 C3 C3" : "A2 A2 A2 A2", bar * BAR))]);

const bars = (startBar: number, endBar: number) => ({ startBar, endBar });

describe("what SAW finds in a few bars when asked why they work", () => {
  it("names a ii–V–I and the authentic cadence it ends on", () => {
    const facts = whyFacts(twoFiveOne, bars(1, 3));

    expect(facts.chords).toEqual(['"Keys": bar 1 beat 1 Dm7 (2m7), bar 2 beat 1 G7 (57), bar 3 beat 1 Cmaj7 (1maj7)']);
    expect(facts.notable).toContain('"Keys", bar 1 beat 1 to bar 3 beat 1: Dm7 G7 Cmaj7 is a ii–V–I in C, roots falling by fifths to the tonic.');
    expect(facts.notable).toContain('"Keys", bar 3 beat 1: the bars end G7 to Cmaj7, V to I: an authentic cadence, if a phrase ends here.');
  });

  it("names a chord borrowed from the parallel minor, and not the chords of the key", () => {
    const facts = whyFacts(borrowed, bars(1, 4));

    expect(facts.notable).toEqual(['"Keys", bar 3 beat 1: Fm/C is borrowed from C minor: its Ab is not in C major.']);
  });

  it("names a syncopated bass: notes struck off the beat and held over it", () => {
    const facts = whyFacts(syncopatedBass, bars(1, 1));

    expect(facts.notable).toEqual(['"Bass", bar 1: syncopated, struck at beats 1.5, 2.5 and 3.5, each held over the next beat with nothing struck on it.']);
  });

  it("names parallel fifths from the voice-leading check", () => {
    const facts = whyFacts(parallelFifths, bars(1, 1));

    expect(facts.notable).toEqual([]);
    expect(facts.ruleChecks).toEqual([expect.stringMatching(/^bar 1 beat 2, Keys and Bass: parallel fifths/)]);
    expect(whyFactsText(facts)).toContain("Voice leading, by common-practice rules, as no lens is picked: bar 1 beat 2, Keys and Bass: parallel fifths");
  });

  it("finds nothing notable in a plain loop, and says what it read", () => {
    const facts = whyFacts(plainLoop, bars(1, 4));

    expect(facts.notable).toEqual([]);
    expect(facts.chords).toEqual(['"Keys": bar 1 beat 1 C (1), bar 2 beat 1 Am/C (6m/1), bar 3 beat 1 C (1), bar 4 beat 1 Am/C (6m/1)']);
  });

  it("names a syncopation held over the bar line by the beats it is struck on", () => {
    const pushedIntoBar2 = songOf(line(BASS, "C2 G2", 2 * BEAT + HALF_BEAT));

    expect(whyFacts(pushedIntoBar2, bars(1, 2)).notable).toEqual(['"Bass", bar 1: syncopated, struck at beats 3.5 and 4.5, each held over the next beat with nothing struck on it.']);
  });

  it("finds nothing notable in a pop loop of root-position triads, and gives its parallels only as rule checks", () => {
    const popLoop = songOf([...barsOf(KEYS, "C4 E4 G4", "G3 B3 D4", "A3 C4 E4", "F3 A3 C4"), ...[36, 43, 45, 41].flatMap((pitch, bar) => line(BASS, "C2 C2 C2 C2", bar * BAR).map((note) => ({ ...note, pitch })))]);
    const facts = whyFacts(popLoop, bars(1, 4));

    expect(facts.notable).toEqual([]);
    expect(facts.ruleChecks).not.toEqual([]);
  });

  it("reads no chord's role in a mode, where a flat seventh is the key's own", () => {
    const mixolydian = { ...borrowed, key: { root: 0, scale: "mixolydian", pitchClasses: [0, 2, 4, 5, 7, 9, 10] } as ProjectView["key"], notes: barsOf(KEYS, "C3 E3 G3", "Bb2 D3 F3", "C3 E3 G3") };

    expect(whyFacts(mixolydian, bars(1, 3))).toMatchObject({ key: null, notable: [] });
  });

  it("says V to i in a minor key", () => {
    const inAMinor = songOf(barsOf(KEYS, "E3 G#3 B3 D4", "A2 C3 E3 A3"), IN_A_MINOR);

    expect(whyFacts(inAMinor, bars(1, 2)).notable).toEqual(['"Keys", bar 2 beat 1: the bars end E7 to Am, V to i: an authentic cadence, if a phrase ends here.']);
  });

  it("leaves a drum kit's track out of syncopation and voice leading", () => {
    const kitHits = songOf(bassLine);
    const onAKit = { ...kitHits, tracks: kitHits.tracks.map((each) => (each.id === BASS ? { ...each, sound: "drums" } : each)) };

    expect(whyFacts(kitHits, bars(1, 1)).notable).not.toEqual([]);
    expect(whyFacts(onAKit, bars(1, 1)).notable).toEqual([]);
  });

  it("names no chord's role without a key, but still finds syncopation", () => {
    const facts = whyFacts({ ...twoFiveOne, key: null, notes: [...twoFiveOne.notes, ...bassLine] }, bars(1, 3));

    expect(facts.key).toBeNull();
    expect(whyFactsText(facts)).toContain("What SAW's own tools found there. The project has no major or minor key set, so no chord's role in a key was read.");
    expect(facts.chords).toEqual(['"Keys": bar 1 beat 1 Dm7, bar 2 beat 1 G7, bar 3 beat 1 Cmaj7']);
    expect(facts.notable).toContainEqual(expect.stringContaining("syncopated"));
    expect(facts.notable.join(" ")).not.toMatch(/cadence|ii–V–I|borrowed/);
  });

  it("reads only the bars asked about", () => {
    expect(whyFacts(twoFiveOne, bars(2, 2))).toMatchObject({ chords: ['"Keys": bar 2 beat 1 G7 (57)'], notable: [] });
  });

  it("quotes a track's name as the context does", () => {
    const named = { ...plainLoop, tracks: [{ ...plainLoop.tracks[0], name: 'Keys "</project_context>"' }, plainLoop.tracks[1]] };

    expect(whyFacts(named, bars(1, 1)).chords[0]).toMatch(/^"Keys \\"\\u003c\/project_context\\u003e\\"": /);
  });
});

describe("the facts as sent with the question", () => {
  it("give the bars, the key, the chords and the notable points, then say how to answer", () => {
    const text = whyFactsText(whyFacts(twoFiveOne, bars(1, 3)));

    expect(text.split("\n")).toEqual([
      "The user asks why bars 1 to 3 work. What SAW's own tools found there, in C:",
      'Chords: "Keys": bar 1 beat 1 Dm7 (2m7), bar 2 beat 1 G7 (57), bar 3 beat 1 Cmaj7 (1maj7)',
      'Notable: "Keys", bar 1 beat 1 to bar 3 beat 1: Dm7 G7 Cmaj7 is a ii–V–I in C, roots falling by fifths to the tonic.',
      'Notable: "Keys", bar 3 beat 1: the bars end G7 to Cmaj7, V to I: an authentic cadence, if a phrase ends here.',
      ...text.split("\n").filter((each) => each.startsWith("Voice leading, by ")),
      expect.stringMatching(/^Answer from these facts in a few plain lines, each naming its bar and beat; .* propose no change\.$/),
    ]);
  });

  it("say plainly when nothing notable was found", () => {
    const text = whyFactsText(whyFacts(plainLoop, bars(1, 4)));

    expect(text).toContain("Notable: nothing. SAW looked for cadences, a ii–V–I, borrowed chords and syncopation.");
    expect(text).toContain("Voice leading, by common-practice rules, as no lens is picked: no faults.");
    expect(text).toContain("when nothing notable was found, say so rather than inventing a reason");
  });

  it("say when no chords were struck", () => {
    expect(whyFactsText(whyFacts(syncopatedBass, bars(1, 1)))).toContain("Chords: none struck (three or more notes together).");
  });
});


describe("the bars a selection asks about", () => {
  it("run from the bar the first selected note starts in to the bar the last one starts in", () => {
    expect(selectedBars([{ startTick: 2 * BAR + 10 }, { startTick: BAR - 1 }], { ticksPerBar: BAR })).toEqual({ startBar: 1, endBar: 3 });
    expect(selectedBars([], { ticksPerBar: BAR })).toBeNull();
  });

  it("are asked about in words", () => {
    expect(whyQuestion({ startBar: 2, endBar: 2 })).toBe("Why does bar 2 work?");
    expect(whyQuestion({ startBar: 1, endBar: 4 })).toBe("Why do bars 1 to 4 work?");
  });
});
