import { describe, expect, it } from "vitest";

import type { ClipView, NoteView, ProjectView } from "../../bridge";
import { emptyProject, PADS, track } from "../../testing/fakeBridge";
import { patternAsked, patternHandStep, patternWrite, type PatternAsked } from "./patternRun";

const BAR = 3840;
const BARS = 8;
const SYNTH = 1;
const padPitch = (name: string) => PADS.find((pad) => pad.name === name)?.pitch ?? -1;
const KICK = padPitch("kick");
const DRUMS = 2;

const drumHit = (noteId: number, pitch: number, startTick: number): NoteView => ({ clipId: 2, noteId, trackId: DRUMS, pitch, startTick, durationTicks: 240, velocity: 90, lyric: "" });

const song: ProjectView = {
  ...emptyProject,
  lengthBars: BARS,
  lengthTicks: BARS * BAR,
  tracks: [track(SYNTH, "Synth"), track(DRUMS, "Drums", { sound: "drums" })],
  notes: [drumHit(1, KICK, BAR + 480), drumHit(2, padPitch("high tom"), BAR + 3600), drumHit(3, KICK, 3 * BAR)],
};

const beatLoopedToBar4: ClipView = { id: 2, name: "Beat", startTick: 0, lengthTicks: BAR, endTick: BAR, loopEndTick: 4 * BAR, offsetTicks: 0, kind: "midi", waveform: null, audioReachTick: null, fades: null, crossfade: null };

const asked = (changes: Partial<PatternAsked> = {}): PatternAsked => ({ track: "Drums", startBar: 2, endBar: 2, pattern: "dembow", ...changes });

describe("what Claude asks write_pattern for", () => {
  it("reads every field", () => {
    expect(patternAsked({ track: "Drums", start_bar: 2, end_bar: 5, pattern: "one_drop" })).toEqual({ request: asked({ endBar: 5, pattern: "one_drop" }) });
  });

  it("refuses a pattern off the list, naming the list", () => {
    expect(patternAsked({ track: "Drums", start_bar: 1, end_bar: 1, pattern: "polka" })).toEqual({
      refusal: "INVALID_INPUT: pattern must be one of: dembow, one_drop, trap_hats, boom_bap, four_on_the_floor.",
    });
  });

  it("refuses bars that aren't a range", () => {
    expect(patternAsked({ track: "Drums", start_bar: 3, end_bar: 2, pattern: "dembow" })).toHaveProperty("refusal");
    expect(patternAsked({ track: "", start_bar: 1, end_bar: 2, pattern: "dembow" })).toHaveProperty("refusal");
  });
});

describe("a pattern written as a proposal", () => {
  it("writes the pattern's hits by pad, keeps the pads it doesn't play and replaces the ones it does", () => {
    const written = patternWrite(song, asked());
    if ("refusal" in written) throw new Error(written.refusal);
    const { write } = written.request;
    expect(write).toMatchObject({ track: "Drums", startBar: 2, endBar: 2, variation: null, summary: "Dembow: a kick on every beat under the reggaeton snare, a clap doubling its first hit." });
    const lines = write.notes.split("\n");
    expect(lines).toContain("2.4.720 high-tom 1/16 v90");
    expect(lines).toContain("2.1.000 kick 1/16 v100");
    expect(lines).toContain("2.1.720 snare 1/16 v100");
    expect(lines).toContain("2.1.720 clap 1/16 v100");
    expect(lines).not.toContain("2.1.480 kick 1/16 v90");
    expect(lines.filter((line) => line.includes(" kick "))).toHaveLength(4);
  });

  it("writes 32nds a 32nd long", () => {
    const written = patternWrite(song, asked({ startBar: 1, endBar: 2, pattern: "trap_hats" }));
    if ("refusal" in written) throw new Error(written.refusal);
    expect(written.request.write.notes.split("\n")).toContain("2.4.120 closed-hat 1/32 v100");
  });

  it("tells Claude where it came from, what it replaced and what it left out", () => {
    const written = patternWrite(song, asked({ startBar: 2, endBar: 5, pattern: "one_drop" }));
    if ("refusal" in written) throw new Error(written.refusal);
    expect(written.request.told).toBe(
      "Proposed one drop on Drums, bars 2 to 5, from Computer Music's one drop lesson. In those bars it replaced the kick, snare, closed-hat " +
        "and open-hat hits; other pads stay. The snare plays the lesson's sidestick (move it to the rim with shift_pad), and its pedal hat on beat 1 is left out.",
    );
  });

  it("says which pad takes a lesson's part the pattern leaves out: the shaker for dembow, the cowbell for boom bap", () => {
    const told = (pattern: "dembow" | "boom_bap") => {
      const written = patternWrite(song, asked({ startBar: 1, endBar: 4, pattern }));
      if ("refusal" in written) throw new Error(written.refusal);
      return written.request.told;
    };
    expect(told("dembow")).toMatch(/ The lesson's 16ths shaker is left out: write it on the shaker pad\.$/);
    expect(told("boom_bap")).toMatch(/ The lesson's cowbell is left out: write it on the cowbell pad\.$/);
  });

  it("is refused on a track that isn't a drum kit", () => {
    expect(patternWrite(song, asked({ track: "Synth" }))).toEqual({
      refusal: "INVALID_INPUT: Synth isn't a drum kit, and a pattern is written on a drum kit's pads. Name a drum kit's track, or make one with change_track.",
    });
  });

  it("is refused on a track that doesn't exist, or bars past the song's end", () => {
    expect(patternWrite(song, asked({ track: "Bongos" }))).toHaveProperty("refusal");
    expect(patternWrite(song, asked({ startBar: 9, endBar: 9 }))).toHaveProperty("refusal");
  });

  it("is refused where a looped clip repeats, saying which bars to change instead", () => {
    const looped = { ...song, tracks: [song.tracks[0], { ...song.tracks[1], clips: [beatLoopedToBar4] }] };
    expect(patternWrite(looped, asked({ startBar: 1, endBar: 4 }))).toEqual({
      refusal: "INVALID_INPUT: bars 2 to 4 repeat bar 1 of “Beat”: change bar 1 to change every repeat, or unloop it first.",
    });
    expect(patternWrite(looped, asked({ startBar: 5, endBar: 6 }))).toHaveProperty("request");
  });

  it("is refused, with words, in a meter it doesn't fit", () => {
    const inSixEight = { ...song, timeSignature: { numerator: 6, denominator: 8 }, ticksPerBar: 2880 };
    expect(patternWrite(inSixEight, asked())).toEqual({
      refusal: "INVALID_INPUT: dembow is a pattern of 4/4 bars, and this song is in 6/8, where it doesn't fit. Change the time signature to 4/4 first, or write the beat note by note.",
    });
  });
});

describe("a pattern written by hand", () => {
  it("is one step: the replaced hits deleted, then the pattern's hits added on the drum track", () => {
    const step = patternHandStep(song, DRUMS, asked({ startBar: 2, endBar: 4 }));
    if ("refusal" in step) throw new Error(step.refusal);
    if (step.request.type !== "commands") throw new Error("not one step of commands");
    const [first, ...rest] = step.request.commands;
    expect(first).toEqual({ type: "deleteNotes", notes: [{ clipId: 2, noteId: 1 }, { clipId: 2, noteId: 3 }] });
    const adds = rest.filter((command) => command.type === "addNote");
    expect(adds).toHaveLength(3 * (4 + 5 + 1 + 4));
    expect(adds[0]).toEqual({ type: "addNote", trackId: DRUMS, pitch: KICK, startTick: BAR, durationTicks: 240, velocity: 100 });
  });

  it("deletes nothing when nothing is replaced", () => {
    const step = patternHandStep(song, DRUMS, asked({ startBar: 6, endBar: 6 }));
    if ("refusal" in step) throw new Error(step.refusal);
    expect(step.request.type === "commands" && step.request.commands.some((command) => command.type === "deleteNotes")).toBe(false);
  });

  it("is refused where a looped clip repeats, in plain words", () => {
    const looped = { ...song, tracks: [song.tracks[0], { ...song.tracks[1], clips: [beatLoopedToBar4] }] };
    expect(patternHandStep(looped, DRUMS, asked({ startBar: 1, endBar: 4 }))).toEqual({
      refusal: "bars 2 to 4 repeat bar 1 of “Beat”: change bar 1 to change every repeat, or unloop it first.",
    });
  });

  it("is refused, with the same words, on a track that isn't a drum kit", () => {
    expect(patternHandStep(song, SYNTH, asked())).toHaveProperty("refusal");
  });
});
