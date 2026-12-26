import { describe, expect, it } from "vitest";
import type { NoteView, ProjectView } from "../../bridge";
import { emptyProject, track } from "../../testing/fakeBridge";
import { WHOLE_TRACK } from "../barRange";
import { requested } from "../toolRequests";
import { schemaOf } from "./schemata";
import { findAsked, insertAsked, rangeOfTrack, rangesOnOneTrack, schemaWritten, schemataFound, schemataLeftOut, type InsertAsked } from "./run";

const BEAT = emptyProject.ticksPerBeat;
const BAR = emptyProject.ticksPerBar;
const SONG_BARS = 16;
const majorKey = (root: number) => ({ root, scale: "major", pitchClasses: [0, 2, 4, 5, 7, 9, 11].map((step) => (root + step) % 12) }) as ProjectView["key"];
const IN_C = majorKey(0);
const IN_D = majorKey(2);
const IN_EB = majorKey(3);
const IN_AM = { root: 9, scale: "minor", pitchClasses: [0, 2, 3, 5, 7, 8, 10].map((step) => (9 + step) % 12) } as ProjectView["key"];

let nextId = 1;
const line = (trackId: number, pitches: readonly number[], fromTick = 0, length = BEAT): NoteView[] =>
  pitches.map((pitch, at) => ({ clipId: trackId, noteId: nextId++, trackId, pitch, startTick: fromTick + at * length, durationTicks: length, velocity: 100, lyric: "" }));

const project = (notes: readonly NoteView[], more: Partial<ProjectView> = {}): ProjectView => ({
  ...emptyProject,
  key: IN_C,
  tracks: [track(1, "Lead"), track(2, "Bass"), track(3, "Piano")],
  trackId: 1,
  lengthBars: SONG_BARS,
  lengthTicks: SONG_BARS * BAR,
  notes: [...notes],
  ...more,
});

const prinnerInEb = [...line(1, [72, 70, 68, 67], BAR, BAR), ...line(2, [44, 43, 41, 39], BAR, BAR)];

const look = (notes: readonly NoteView[], more: Partial<ProjectView> = {}) =>
  requested(schemataFound(project(notes, more), { melodyTrack: "Lead", bassTrack: "Bass", startBar: WHOLE_TRACK, endBar: WHOLE_TRACK }));

function schemaNamed(id: string) {
  const schema = schemaOf(id);
  if (!schema) throw new Error(`no schema ${id}`);
  return schema;
}

const insert = (more: Partial<InsertAsked> = {}, notes: readonly NoteView[] = [], projectMore: Partial<ProjectView> = {}) =>
  schemaWritten(project(notes, projectMore), { schema: schemaNamed("prinner"), key: "", melodyTrack: "Lead", bassTrack: "Bass", startBar: 2, bars: 2, style: "held", ...more });

describe("find_schemata and insert_schema's input", () => {
  it("takes a melody and a bass track and bars", () => {
    expect(findAsked({ melody_track: "Lead", bass_track: "Bass", start_bar: 0, end_bar: 0 })).toEqual({ request: { melodyTrack: "Lead", bassTrack: "Bass", startBar: 0, endBar: 0 } });
    expect(findAsked({ melody_track: "", bass_track: "Bass", start_bar: 0, end_bar: 0 })).toEqual({ refusal: expect.stringContaining("melody_track") });
  });

  it("takes a schema, key, tracks, bars and style, and refuses what it doesn't know", () => {
    const asked = { schema: "monte", key: "Bb", melody_track: "Lead", bass_track: "Bass", start_bar: 3, bars: 4, style: "beats" };
    expect(insertAsked(asked)).toEqual({ request: { schema: schemaNamed("monte"), key: "Bb", melodyTrack: "Lead", bassTrack: "Bass", startBar: 3, bars: 4, style: "beats" } });
    expect(insertAsked({ ...asked, schema: "ponte" })).toEqual({ refusal: expect.stringContaining("schema must be one of: do_re_mi, romanesca") });
    expect(insertAsked({ ...asked, style: "swung" })).toEqual({ refusal: expect.stringContaining("style must be") });
    expect(insertAsked({ ...asked, bars: 0 })).toEqual({ refusal: expect.stringContaining("bars must be") });
  });
});

describe("finding schemata in a project", () => {
  it("finds a Prinner, tells it with its notes and harmony and its other reading, the project's key first, and marks its notes once on both tracks", () => {
    const { told, trackIds, findings } = look(prinnerInEb, { key: IN_EB });
    expect(told).toBe(
      [
        "Looked for galant schemata on Lead over Bass, bars 1 to 16, in every key: 1 found.",
        "bar 2 beat 1 to bar 5 beat 1: melody C5 A#4 G#4 G4 over bass G#2 G2 F2 D#2, the same notes read as a Prinner in Eb (6 5 4 3 over 4 3 2 1; typical harmony IV, I6, viio6, I) or as a Romanesca (the stepwise kind) in Ab (3 2 1 7 over 1 7 6 5; typical harmony I, V6, vi, iii6); which it is depends on the key of the music around it (the song is in Eb)",
        "What a Prinner is: an answer to an opening: melody and bass step down together in tenths to the tonic.",
        "What a Romanesca (the stepwise kind) is: an opening: the bass walks down the scale from the tonic, a step at a time, under a melody walking down with it.",
      ].join("\n"),
    );
    expect(trackIds).toEqual([1, 2]);
    expect(findings.map(({ trackId, notes, bar, about }) => [trackId, notes.length, bar, about])).toEqual([
      [1, 4, 2, "Prinner in Eb or Romanesca (the stepwise kind) in Ab"],
      [2, 4, 2, "Prinner in Eb or Romanesca (the stepwise kind) in Ab"],
    ]);
  });

  it("keeps a Prinner that has moved to the dominant, read second in a song in its home key", () => {
    const prinnerInG = [...line(1, [76, 74, 72, 71], BAR, BAR), ...line(2, [48, 47, 45, 43], BAR, BAR)];
    const { told, findings } = look(prinnerInG);
    expect(told).toContain("the same notes read as a Romanesca (the stepwise kind) in C (3 2 1 7 over 1 7 6 5; typical harmony I, V6, vi, iii6) or as a Prinner in G (6 5 4 3 over 4 3 2 1;");
    expect(told).toContain("(the song is in C)");
    expect(findings[0].about).toBe("Romanesca (the stepwise kind) in C or Prinner in G");
  });

  it("tells the melody it heard: D C# B A over Pachelbel's bass is 1 7 6 5 over 1 5 6 3", () => {
    const pachelbel = [...line(1, [74, 73, 71, 69], 0, BAR), ...line(2, [50, 45, 47, 42], 0, BAR)];
    const { told, findings } = look(pachelbel, { key: IN_D });
    expect(told).toContain("Romanesca (the Pachelbel kind) in D, melody D5 C#5 B4 A4 over bass D3 A2 B2 F#2 (1 7 6 5 over 1 5 6 3; typical harmony I, V, vi, iii)");
    expect(findings[0].what).toBe("Romanesca (the Pachelbel kind) in D: 1 7 6 5 over 1 5 6 3");
  });

  it("tells a schema found in a minor key with the minor key's numerals: Am Em F C under C B A G is i, v, VI, III", () => {
    const pop = [...line(1, [72, 71, 69, 67], 0, BAR), ...line(2, [57, 52, 53, 48], 0, BAR)];
    const { told } = look(pop, { key: IN_AM });
    expect(told).toContain("Romanesca (the Pachelbel kind) in Am, melody C5 B4 A4 G4 over bass A3 E3 F3 C3 (3 2 1 7 over 1 5 6 3; typical harmony i, v, VI, III)");
    expect(told).not.toContain("I, V, vi, iii");
  });

  it("names which Romanesca it found, in a song in D: Pachelbel's opening is the Pachelbel kind", () => {
    const pachelbel = [...line(1, [78, 76, 74, 73], 0, BAR), ...line(2, [50, 45, 47, 42], 0, BAR)];
    const { told, findings } = look(pachelbel, { key: IN_D });
    expect(told).toContain("bar 1 beat 1 to bar 4 beat 1: Romanesca (the Pachelbel kind) in D, melody F#5 E5 D5 C#5 over bass D3 A2 B2 F#2 (3 2 1 7 over 1 5 6 3; typical harmony I, V, vi, iii)");
    expect(told).toContain("What a Romanesca (the Pachelbel kind) is: an opening: the bass drops a fourth and climbs a step, over and over, while the melody walks down the scale; the bass of Pachelbel's Canon and many pop songs.");
    expect(findings.map(({ about }) => about)).toEqual(["Romanesca (the Pachelbel kind) in D", "Romanesca (the Pachelbel kind) in D"]);
  });

  it("says when none is found, and which it looked for", () => {
    expect(look(line(1, [60, 62])).told).toContain("none found. Looked for: Do-Re-Mi, Romanesca (the galant kind), Romanesca (the Pachelbel kind), Romanesca (the stepwise kind), Meyer, Prinner, Monte, Fonte and Quiescenza.");
  });

  it("looks for none under a lens that leaves them out, and says so", () => {
    const { told, findings } = look(prinnerInEb, { lens: "rock" });
    expect(told).toBe("The Rock lens leaves the galant schemata out, so they are not offered; they are offered under the Classical or Pop lens, or with no lens.");
    expect(findings).toEqual([]);
    expect(look(prinnerInEb, { lens: "classical" }).findings).toHaveLength(2);
    expect(look(prinnerInEb, { lens: "pop" }).findings).toHaveLength(2);
  });

  it("offers schemata under Classical, Pop or no lens only", () => {
    expect([null, "classical", "pop", "jazz", "rock", "country", "electronic"].map((lens) => schemataLeftOut(lens) === null)).toEqual([true, true, true, false, false, false, false]);
  });

  it("offers them under a blend as its Harmony part says, and as with no lens when it has none", () => {
    expect(schemataLeftOut({ name: "Classical harmony, Metal groove & drums", parts: ["classical.harmony", "metal.groove"] })).toBeNull();
    expect(schemataLeftOut({ name: "Rock harmony, Jazz bass", parts: ["rock.harmony", "jazz.bass"] })).toContain("leaves the galant schemata out");
    expect(schemataLeftOut({ name: "Metal groove & drums, Jazz bass", parts: ["metal.groove", "jazz.bass"] })).toBeNull();
  });
});

describe("inserting a schema", () => {
  it("proposes the melody and the bass on their tracks, in the project's key, replacing those bars", () => {
    const { writes, told } = requested(insert());
    expect(writes.map(({ track, startBar, endBar, summary }) => [track, startBar, endBar, summary])).toEqual([
      ["Lead", 2, 3, "A Prinner in C: melody A4 G4 F4 E4"],
      ["Bass", 2, 3, "A Prinner in C: bass F3 E3 D3 C3"],
    ]);
    expect(writes[0].notes.split("\n")).toEqual(["2.1.000 A4 1/2 v80", "2.3.000 G4 1/2 v80", "3.1.000 F4 1/2 v80", "3.3.000 E4 1/2 v80"]);
    expect(told).toBe(
      "Proposed a Prinner in C on Lead over Bass, bars 2 to 3 (held): melody A4 G4 F4 E4 over bass F3 E3 D3 C3; typical harmony IV, I6, viio6, I. The notes already on those tracks in those bars are replaced.",
    );
  });

  it("keeps the notes in key and in the range of the notes already on each track", () => {
    const lead = line(1, [74, 86], 8 * BAR);
    const bass = line(2, [31, 43], 8 * BAR);
    const { writes } = requested(insert({ key: "D", style: "eighths" }, [...lead, ...bass]));
    const pitchesOf = (notes: string) => notes.split("\n").map((each) => each.split(" ")[1]);
    expect(pitchesOf(writes[0].notes)).toEqual(["B5", "A5", "G5", "F#5"]);
    expect(new Set(pitchesOf(writes[1].notes))).toEqual(new Set(["G2", "F#2", "E2", "D2"]));
  });

  it("writes both lines on one track when melody and bass name it, the bass in the lower half of its range and the melody in the upper", () => {
    const { writes } = requested(insert({ melodyTrack: "Piano", bassTrack: "Piano" }));
    expect(writes).toHaveLength(1);
    expect(writes[0].summary).toBe("A Prinner in C: melody A4 G4 F4 E4 over bass F3 E3 D3 C3");
  });

  it("splits one track's range in two halves of at least an octave each, widened to two octaves", () => {
    expect(rangesOnOneTrack({ lowest: 48, highest: 60 })).toEqual({ bass: { lowest: 42, highest: 53 }, melody: { lowest: 54, highest: 66 } });
    expect(rangesOnOneTrack({ lowest: 36, highest: 84 })).toEqual({ bass: { lowest: 36, highest: 59 }, melody: { lowest: 60, highest: 84 } });
  });

  it("keeps the melody over the bass on one narrow track", () => {
    const piano = line(3, [48, 60], 8 * BAR);
    for (const schema of ["do_re_mi", "romanesca", "romanesca_pachelbel", "romanesca_stepwise", "meyer", "prinner"]) {
      const { writes, told } = requested(insert({ schema: schemaNamed(schema), melodyTrack: "Piano", bassTrack: "Piano" }, piano));
      expect(told, schema).not.toContain("under the bass");
      const written = writes[0].notes.split("\n").length;
      expect(written, schema).toBe(2 * schemaNamed(schema).stages.length);
    }
  });

  it("refuses under a lens that leaves schemata out, a sequence in a minor key, too few beats, and bars past the end", () => {
    expect(insert({}, [], { lens: "jazz" })).toEqual({ refusal: expect.stringContaining("The Jazz lens leaves the galant schemata out") });
    expect(insert({ schema: schemaNamed("fonte"), key: "Am" })).toEqual({ refusal: expect.stringContaining("the Fonte is written in major keys only") });
    expect(insert({ bars: 1 }, [], { timeSignature: { numerator: 3, denominator: 4 }, ticksPerBar: 3 * BEAT })).toEqual({ refusal: expect.stringContaining("has 4 stages, more than the 3 beats") });
    expect(insert({ startBar: SONG_BARS })).toEqual({ refusal: expect.stringContaining("past the song's end") });
  });

  it("widens a track's range to an octave when its notes are closer together", () => {
    expect(rangeOfTrack(project(line(1, [64, 67])), track(1, "Lead"), { lowest: 0, highest: 127 })).toEqual({ lowest: 60, highest: 72 });
    expect(rangeOfTrack(project([]), track(1, "Lead"), { lowest: 60, highest: 84 })).toEqual({ lowest: 60, highest: 84 });
  });

  it("proposes each new Romanesca in key and in the range of the notes already on each track, named by its kind", () => {
    const lead = line(1, [72, 86], 8 * BAR);
    const bass = line(2, [36, 52], 8 * BAR);
    const pitchesOf = (notes: string) => notes.split("\n").map((each) => each.split(" ")[1]);
    const pachelbel = requested(insert({ schema: schemaNamed("romanesca_pachelbel"), key: "D" }, [...lead, ...bass]));
    expect(pitchesOf(pachelbel.writes[0].notes)).toEqual(["F#5", "E5", "D5", "C#5"]);
    expect(pitchesOf(pachelbel.writes[1].notes)).toEqual(["D3", "A2", "B2", "F#2"]);
    expect(pachelbel.told).toContain("Proposed a Romanesca (the Pachelbel kind) in D on Lead over Bass, bars 2 to 3 (held)");
    const stepwise = requested(insert({ schema: schemaNamed("romanesca_stepwise"), key: "Bb" }, [...lead, ...bass]));
    expect(pitchesOf(stepwise.writes[0].notes)).toEqual(["D6", "C6", "A#5", "A5"]);
    expect(pitchesOf(stepwise.writes[1].notes)).toEqual(["A#2", "A2", "G2", "F2"]);
    expect(stepwise.told).toContain("Proposed a Romanesca (the stepwise kind) in Bb");
  });

  it("writes the Pachelbel kind in a minor key with the seventh it ends on unraised, as Am Em F C", () => {
    const { writes } = requested(insert({ schema: schemaNamed("romanesca_pachelbel"), key: "Am" }));
    expect(writes.map(({ summary }) => summary)).toEqual(["A Romanesca (the Pachelbel kind) in Am: melody C5 B4 A4 G4", "A Romanesca (the Pachelbel kind) in Am: bass A3 E3 F3 C3"]);
  });

  it("tells a schema written in a minor key with the minor key's numerals", () => {
    expect(requested(insert({ schema: schemaNamed("romanesca_pachelbel"), key: "Am" })).told).toContain("melody C5 B4 A4 G4 over bass A3 E3 F3 C3; typical harmony i, v, VI, III.");
    expect(requested(insert({ key: "Am" })).told).toContain("; typical harmony iv, i6, viio6, i.");
  });

  it("writes a Prinner in a minor key with the key's own sixth and third", () => {
    const { writes } = requested(insert({ key: "Am" }));
    expect(writes.map(({ summary }) => summary)).toEqual(["A Prinner in Am: melody F5 E5 D5 C5", "A Prinner in Am: bass D3 C3 B2 A2"]);
  });
});
