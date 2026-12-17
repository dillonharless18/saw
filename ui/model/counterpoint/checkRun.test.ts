import { describe, expect, it } from "vitest";
import type { NoteView, ProjectView } from "../../bridge";
import { emptyProject, track } from "../../testing/fakeBridge";
import { WHOLE_TRACK } from "../barRange";
import { MOST_RESULT_CHARACTERS } from "../lyricStress";
import { requested } from "../toolRequests";
import { voiceLeadingAsked, voiceLeadingChecked, type VoiceLeadingAsked } from "./checkRun";

const BEAT = emptyProject.ticksPerBeat;
const BAR = emptyProject.ticksPerBar;
const IN_C = { root: 0, scale: "major", pitchClasses: [0, 2, 4, 5, 7, 9, 11] } as ProjectView["key"];

let nextId = 1;
const line = (trackId: number, pitches: readonly number[], fromTick = 0): NoteView[] =>
  pitches.map((pitch, at) => ({ clipId: trackId, noteId: nextId++, trackId, pitch, startTick: fromTick + at * BEAT, durationTicks: BEAT, velocity: 100, lyric: "" }));

const project = (notes: readonly NoteView[], more: Partial<ProjectView> = {}): ProjectView => ({
  ...emptyProject,
  key: IN_C,
  tracks: [track(1, "Lead"), track(2, "Bass"), track(3, "Choir")],
  trackId: 1,
  notes: [...notes],
  ...more,
});

const fifths = [...line(1, [67, 69]), ...line(2, [48, 50])];

const asked = (more: Partial<VoiceLeadingAsked> = {}): VoiceLeadingAsked => ({ tracks: ["Lead", "Bass"], startBar: WHOLE_TRACK, endBar: WHOLE_TRACK, ruleSet: "", ...more });

const told = (notes: readonly NoteView[], more: Partial<VoiceLeadingAsked> = {}, projectMore: Partial<ProjectView> = {}) =>
  requested(voiceLeadingChecked(project(notes, projectMore), asked(more))).told;

describe("check_voice_leading's input", () => {
  it("takes tracks, bars and a rule set, or the lens's rule set", () => {
    expect(voiceLeadingAsked({ tracks: ["Lead", "Bass"], start_bar: 1, end_bar: 4, rule_set: "strict" })).toEqual({ request: { tracks: ["Lead", "Bass"], startBar: 1, endBar: 4, ruleSet: "strict" } });
    expect(voiceLeadingAsked({ tracks: ["Choir"], start_bar: 0, end_bar: 0, rule_set: "" })).toEqual({ request: { tracks: ["Choir"], startBar: 0, endBar: 0, ruleSet: "" } });
  });

  it("refuses no tracks, a track named twice, and an unknown rule set", () => {
    expect(voiceLeadingAsked({ tracks: [], start_bar: 0, end_bar: 0, rule_set: "" })).toEqual({ refusal: expect.stringContaining("tracks must name") });
    expect(voiceLeadingAsked({ tracks: ["Lead", "Lead"], start_bar: 0, end_bar: 0, rule_set: "" })).toEqual({ refusal: expect.stringContaining("once") });
    expect(voiceLeadingAsked({ tracks: ["Lead"], start_bar: 0, end_bar: 0, rule_set: "baroque" })).toEqual({ refusal: expect.stringContaining("rule_set must be") });
    expect(voiceLeadingAsked({ tracks: ["Lead"], start_bar: 2, end_bar: 0, rule_set: "" })).toEqual({ refusal: expect.stringContaining("start_bar") });
  });
});

describe("checking the voice leading of a project", () => {
  it("tells each finding by bar, beat, voices and rule, with its reason, and the voices' ranges", () => {
    expect(told(fifths)).toBe(
      [
        `Checked 2 voices on Lead and Bass, bars 1 to ${emptyProject.lengthBars}, by common-practice rules, as no lens is picked: 1 finding.`,
        "Voices from the top, each lowest to highest note: Lead G4–A4; Bass C3–D3.",
        "bar 1 beat 2, parallel fifths, Lead and Bass: G4→A4 over C3→D3",
        "Why parallel fifths: two voices a fifth apart that move the same way blend into one and lose their independence.",
      ].join("\n"),
    );
  });

  it("follows the project's lens: its rule set, and never a rule it sets aside", () => {
    const classical = told(fifths, {}, { lens: "classical" });
    expect(classical).toContain("by common-practice rules, the Classical lens's choice: 1 finding.");
    expect(classical).toContain("Ranges are checked only in four parts.");
    const rock = told(fifths, { ruleSet: "strict" }, { lens: "rock" });
    expect(rock).toContain("by strict counterpoint rules: no voice-leading faults.");
    expect(rock).toContain("The Rock lens sets aside parallel fifths, parallel octaves, hidden fifths and hidden octaves, so they were not checked.");
    expect(told(fifths, {}, { lens: "electronic" })).toContain("No rule is left to check.");
  });

  it("splits one track's chords into voices", () => {
    const chords = [...line(3, [48]), ...line(3, [55]), ...line(3, [64]), ...line(3, [72]), ...line(3, [50], BEAT), ...line(3, [57], BEAT), ...line(3, [65], BEAT), ...line(3, [74], BEAT)];
    const checked = requested(voiceLeadingChecked(project(chords), asked({ tracks: ["Choir"] })));
    expect(checked.told).toContain("Checked 4 voices on Choir");
    expect(checked.told).toContain("parallel octaves, Choir (soprano) and Choir (bass)");
    expect(checked.told).toContain("parallel fifths, Choir (tenor) and Choir (bass)");
  });

  it("checks only the bars asked", () => {
    const later = [...line(1, [67, 69], BAR), ...line(2, [48, 50], BAR)];
    expect(told(later, { startBar: 1, endBar: 1 })).toBe("No notes on Lead and Bass, bars 1 to 1.");
    expect(told(later, { startBar: 2, endBar: 2 })).toContain("bar 2 beat 2, parallel fifths");
  });

  it("hears notes held into the bars asked, and tells only findings inside them", () => {
    const heldBass = [{ ...line(2, [48])[0], startTick: BAR - BEAT, durationTicks: 2 * BEAT }, ...line(2, [50], BAR + BEAT)];
    const lead = [...line(1, [60], BAR - BEAT), ...line(1, [67, 69], BAR)];
    const result = told([...heldBass, ...lead], { startBar: 2, endBar: 2 });
    expect(result).toContain("bar 2 beat 2, parallel fifths");
    expect(result).not.toContain("bar 1");
  });

  it("says when the leading tone could not be checked", () => {
    expect(told(fifths, {}, { key: null })).toContain("The project has no key, so the leading tone was not checked.");
  });

  it("gives the findings to the marks, one per track a finding touches", () => {
    const { trackIds, findings } = requested(voiceLeadingChecked(project(fifths), asked()));
    expect(trackIds).toEqual([1, 2]);
    expect(findings.map(({ checker, trackId, bar, beat, about, notes }) => ({ checker, trackId, bar, beat, about, pitches: notes.map((note) => note.pitch) }))).toEqual([
      { checker: "voice leading", trackId: 1, bar: 1, beat: 2, about: "Lead and Bass", pitches: [69] },
      { checker: "voice leading", trackId: 2, bar: 1, beat: 2, about: "Lead and Bass", pitches: [50] },
    ]);
  });

  it("caps what it tells", () => {
    const long = Array.from({ length: 60 }, (_, at) => at % 2);
    const notes = [...line(1, long.map((up) => 67 + 2 * up)), ...line(2, long.map((up) => 48 + 2 * up))];
    const result = told(notes, {}, { lengthBars: 16 });
    expect(result).toContain("and 35 more");
    expect(result.length).toBeLessThan(4800);
  });

  it("stays short in the worst case: nine voices, every rule broken, a long song", () => {
    const wild = Array.from({ length: 120 }, (_, at) => (at % 3) * 9);
    const notes = [1, 2, 3].flatMap((trackId) => [0, 1, 2].flatMap((part) => line(trackId, wild.map((leap) => 40 + 7 * part + 12 * trackId + leap - (trackId === 2 ? 30 : 0)))));
    const result = requested(voiceLeadingChecked(project(notes, { lengthBars: 32 }), asked({ tracks: ["Lead", "Bass", "Choir"], ruleSet: "strict" }))).told;
    expect(result).toContain("more");
    expect(result.length).toBeLessThan(MOST_RESULT_CHARACTERS);
  });

  it("refuses a track that isn't there", () => {
    expect(voiceLeadingChecked(project(fifths), asked({ tracks: ["Lead", "Strings"] }))).toEqual({ refusal: expect.stringContaining("no track named Strings") });
  });
});
