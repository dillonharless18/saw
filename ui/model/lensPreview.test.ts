import { describe, expect, it } from "vitest";

import type { NoteView, ProjectLens, ProjectView } from "../bridge";
import { emptyProject, track } from "../testing/fakeBridge";
import { lensPreview, songFeel, voiceLeadingDifference } from "./lensPreview";

const GUITAR = 1;
const DRUMS = 2;
const BEAT = emptyProject.ticksPerBeat;
const SWUNG_OFFBEAT = (BEAT * 2) / 3;

let noteIds = 0;
const note = (trackId: number, pitch: number, startTick: number, durationTicks = BEAT): NoteView => ({
  clipId: trackId,
  noteId: ++noteIds,
  trackId,
  pitch,
  startTick,
  durationTicks,
  velocity: 90,
  lyric: "",
});

const fifth = (root: number, startTick: number): NoteView[] => [note(GUITAR, root, startTick), note(GUITAR, root + 7, startTick)];

const powerChords: NoteView[] = [...fifth(48, 0), ...fifth(50, BEAT), ...fifth(52, 2 * BEAT)];

const song = (changes: Partial<ProjectView>): ProjectView => ({
  ...emptyProject,
  tracks: [track(GUITAR, "Guitar"), track(DRUMS, "Drums", { sound: "drums" })],
  ...changes,
});

const swungEighths = (from: number, beats: number): NoteView[] =>
  Array.from({ length: beats }, (_, at) => [note(GUITAR, 60, from + at * BEAT, SWUNG_OFFBEAT), note(GUITAR, 62, from + at * BEAT + SWUNG_OFFBEAT, BEAT / 3)]).flat();

describe("the voice-leading difference a lens makes", () => {
  it("under Metal takes away the parallel fifths Classical flags", () => {
    const underClassical = song({ lens: "classical", notes: powerChords });

    expect(voiceLeadingDifference(underClassical, "metal")).toEqual([{ track: "Guitar", rule: "parallel_fifths", now: 2, picked: 0 }]);
    expect(lensPreview(underClassical, "metal").voiceLeading).toEqual(["Guitar: 2 parallel fifths flags go away."]);
  });

  it("under Classical brings them back on a Metal song", () => {
    const underMetal = song({ lens: "metal", notes: powerChords });

    expect(voiceLeadingDifference(underMetal, "classical")).toEqual([{ track: "Guitar", rule: "parallel_fifths", now: 0, picked: 2 }]);
    expect(lensPreview(underMetal, "classical").voiceLeading).toEqual(["Guitar: 2 parallel fifths flags appear."]);
  });

  it("for a blend comes from its Harmony part", () => {
    const blend: ProjectLens = { name: "Metal harmony, Jazz bass", parts: ["metal.harmony", "jazz.bass"] };

    expect(voiceLeadingDifference(song({ lens: "classical", notes: powerChords }), blend)).toEqual([{ track: "Guitar", rule: "parallel_fifths", now: 2, picked: 0 }]);
  });

  it("checks each track alone and leaves drum kits out", () => {
    const drumsInFifths = powerChords.map((each) => ({ ...each, trackId: DRUMS }));

    expect(voiceLeadingDifference(song({ lens: "classical", notes: drumsInFifths }), "metal")).toEqual([]);
    expect(lensPreview(song({ lens: "classical", notes: drumsInFifths }), "metal").voiceLeading).toEqual(["No notes to check voice leading on yet."]);
  });

  it("says when nothing changes", () => {
    expect(lensPreview(song({ lens: "metal", notes: powerChords }), "rock").voiceLeading).toEqual(["No voice-leading flags change."]);
  });
});

describe("the song's feel, read from its notes", () => {
  it("is swung when its offbeat 8ths land late", () => {
    expect(songFeel(song({ notes: swungEighths(0, 4) }))).toBe("swung");
  });

  it("is straight when they land halfway", () => {
    const straight = Array.from({ length: 4 }, (_, at) => note(GUITAR, 62, at * BEAT + BEAT / 2, BEAT / 2));

    expect(songFeel(song({ notes: straight }))).toBe("straight");
  });

  it("is unknown with too few notes between the beats", () => {
    expect(songFeel(song({ notes: swungEighths(0, 1) }))).toBeNull();
  });
});

describe("the tempo and feel line", () => {
  it("on a slow, swung song under Metal says the song's feel is outside the groove, and that Claude only suggests, and names no tempo, as Metal states none (bug 383)", () => {
    const slowSwung = song({ tempoBpm: 72, notes: swungEighths(0, 8) });

    expect(lensPreview(slowSwung, "metal").tempoAndFeel).toEqual([
      "Your song's 8ths are swung; this groove is straight: picking it leaves your notes as they are, and Claude may suggest a change.",
    ]);
  });

  it("on a slow song under House says the song is outside the groove's tempo, and that Claude only suggests", () => {
    expect(lensPreview(song({ tempoBpm: 72 }), "house").tempoAndFeel).toEqual([
      "Your song is at 72 bpm; this groove runs at 115–130 bpm: picking it leaves your tempo as it is, and Claude may suggest another.",
    ]);
  });

  it("names no tempo under Latin, whose groove covers salsa as well as reggaeton and salsa has no sourced range: a salsa song at 190 is not told the groove runs slower", () => {
    expect(lensPreview(song({ tempoBpm: 190 }), "latin").tempoAndFeel).toEqual(["Nothing in this groove's tempo or feel differs from your song."]);
  });

  it("says the tempo fits when it does", () => {
    expect(lensPreview(song({ tempoBpm: 90 }), "hip-hop").tempoAndFeel).toEqual(["Your song's 90 bpm fits this groove's 85–95 bpm or 140–160 bpm."]);
  });

  it("reads Dubstep's half time at full tempo: a song at 140 fits, one written at 70 is told the groove runs at 135–145", () => {
    expect(lensPreview(song({ tempoBpm: 140 }), "dubstep").tempoAndFeel).toEqual(["Your song's 140 bpm fits this groove's 135–145 bpm."]);
    expect(lensPreview(song({ tempoBpm: 70 }), "dubstep").tempoAndFeel).toEqual([
      "Your song is at 70 bpm; this groove runs at 135–145 bpm: picking it leaves your tempo as it is, and Claude may suggest another.",
    ]);
  });

  it("is about the blend's groove", () => {
    const blend: ProjectLens = { name: "Jazz harmony, House groove & drums", parts: ["jazz.harmony", "house.groove"] };

    expect(lensPreview(song({ tempoBpm: 100 }), blend).tempoAndFeel[0]).toMatch(/^Your song is at 100 bpm; this groove runs at 115–130 bpm/);
  });

  it("with no groove part or no lens leaves tempo and feel to the song", () => {
    expect(lensPreview(song({}), "classical").tempoAndFeel).toEqual(["No Groove & drums part, so tempo and feel are left to the song."]);
    expect(lensPreview(song({ lens: "metal" }), null).tempoAndFeel).toEqual(["No lens, so tempo and feel are left to the song."]);
  });

  it("with a groove that names no tempo and the song's feel says nothing differs", () => {
    expect(lensPreview(song({ tempoBpm: 72, notes: swungEighths(0, 8) }), "jazz").tempoAndFeel).toEqual(["Nothing in this groove's tempo or feel differs from your song."]);
  });
});

describe("the galant schemata line", () => {
  it("says whether they are offered, and whether that is as now", () => {
    expect(lensPreview(song({ lens: "metal" }), "classical").schemata).toBe("Galant schemata: offered.");
    expect(lensPreview(song({ lens: null }), "classical").schemata).toBe("Galant schemata: offered, as now.");
    expect(lensPreview(song({ lens: "classical" }), "jazz").schemata).toBe("Galant schemata: not offered.");
  });
});

describe("a preview", () => {
  it("changes nothing in the project it reads", () => {
    const before = song({ lens: "classical", tempoBpm: 72, notes: [...powerChords, ...swungEighths(4 * BEAT, 8)] });
    const kept = structuredClone(before);

    lensPreview(before, "metal");

    expect(before).toEqual(kept);
  });
});
