import { describe, expect, it } from "vitest";

import SCRIPT from "./SAWPart.js?raw";
import { BLICKS_PER_QUARTER, fakeSynthesizerV, notesOf, runScript, type FakeHost } from "./fakeSynthesizerV";
import { partForSynthesizerV, partFromSynthesizerV, type SingerPart } from "./part";

const TICKS_PER_QUARTER = 960;
const BLICKS_PER_TICK = BLICKS_PER_QUARTER / TICKS_PER_QUARTER;
const QUARTER = BLICKS_PER_QUARTER;

const VERSE: SingerPart = {
  track: "Vox Hook",
  tempoBpm: 96,
  language: "english",
  notes: [
    { pitch: 67, startTick: 0, durationTicks: 480, lyric: "twin" },
    { pitch: 67, startTick: 480, durationTicks: 480, lyric: "kle" },
    { pitch: 74, startTick: 960, durationTicks: 960, lyric: "lit" },
  ],
};

const copied = (part: SingerPart) => partForSynthesizerV(part, TICKS_PER_QUARTER);

function run(host: FakeHost) {
  runScript(SCRIPT, host).main();
}

const sawGroup = (host: FakeHost) => {
  expect(host.library).toHaveLength(1);
  return host.library[0];
};

describe("SAW's script for Synthesizer V", () => {
  it("names itself and asks for Synthesizer V 2.1.1 or later, where script data and note attributes arrived", () => {
    expect(runScript(SCRIPT, fakeSynthesizerV()).getClientInfo()).toMatchObject({ name: "SAW Part", minEditorVersion: 0x020101 });
  });

  it("is ECMAScript 5.1, the JavaScript Synthesizer V runs", () => {
    expect(SCRIPT).not.toMatch(/\b(let|const|class)\s|=>|`/);
  });

  it("builds SAW's group on the open track from the part on the clipboard, at SAW's tempo, each note in the part's language", () => {
    const host = fakeSynthesizerV({ clipboard: copied(VERSE), tempoBpm: 120 });

    run(host);

    const group = sawGroup(host);
    expect(group.getName()).toBe("SAW: Vox Hook");
    expect(host.track.getGroupReference(1).getTarget()).toBe(group);
    expect(notesOf(group)).toEqual([
      { onset: 0, duration: QUARTER / 2, pitch: 67, lyrics: "twin", language: "english" },
      { onset: QUARTER / 2, duration: QUARTER / 2, pitch: 67, lyrics: "kle", language: "english" },
      { onset: QUARTER, duration: QUARTER, pitch: 74, lyrics: "lit", language: "english" },
    ]);
    expect(host.tempoAtStart()).toBe(96);
    expect(host.seen.messages[0]).toContain("Brought in SAW's Vox Hook: 3 notes added, 0 changed, 0 taken out. The tempo is now 96 BPM, as in SAW. Each note sings in english.");
  });

  it("says when Synthesizer V will not take the part's language from a script, and where to set it instead", () => {
    const host = fakeSynthesizerV({ clipboard: copied({ ...VERSE, language: "spanish" }) });

    run(host);

    expect(notesOf(sawGroup(host)).map((note) => note.language)).toEqual(["", "", ""]);
    expect(host.seen.messages[0]).toContain("Synthesizer V would not take “spanish” from a script: set the group's language in the Voice Panel.");
  });

  it("counts no note as changed when the same part comes again after its language was refused", () => {
    const host = fakeSynthesizerV({ clipboard: copied({ ...VERSE, language: "spanish" }) });
    run(host);

    run(host);

    expect(host.seen.messages[1]).toContain("0 notes added, 0 changed, 0 taken out");
  });

  it("changes a note's language alone without counting it as changed", () => {
    const host = fakeSynthesizerV({ clipboard: copied(VERSE), takesLanguages: ["english", "spanish"] });
    run(host);
    host.seen.clipboard = copied({ ...VERSE, language: "spanish" });

    run(host);

    expect(notesOf(sawGroup(host)).map((note) => note.language)).toEqual(["spanish", "spanish", "spanish"]);
    expect(host.seen.messages[1]).toContain("0 notes added, 0 changed, 0 taken out. The tempo is now 96 BPM, as in SAW. Each note sings in spanish.");
  });

  it("takes Spanish when Synthesizer V does", () => {
    const host = fakeSynthesizerV({ clipboard: copied({ ...VERSE, language: "spanish" }), takesLanguages: ["english", "spanish"] });

    run(host);

    expect(notesOf(sawGroup(host)).map((note) => note.language)).toEqual(["spanish", "spanish", "spanish"]);
  });

  it("updates SAW's group in place the next time, so a note kept in SAW keeps what was done to it in Synthesizer V", () => {
    const host = fakeSynthesizerV({ clipboard: copied(VERSE) });
    run(host);
    const group = sawGroup(host);
    group.getNote(0).setPhonemes("t w ih n");
    const revised: SingerPart = {
      ...VERSE,
      notes: [{ ...VERSE.notes[0], lyric: "twin-" }, VERSE.notes[2], { pitch: 72, startTick: 1920, durationTicks: 960, lyric: "tle" }],
    };
    host.seen.clipboard = copied(revised);

    run(host);

    expect(sawGroup(host)).toBe(group);
    expect(host.track.getNumGroups()).toBe(2);
    expect(notesOf(group).map((note) => [note.onset, note.pitch, note.lyrics])).toEqual([
      [0, 67, "twin-"],
      [QUARTER, 74, "lit"],
      [2 * QUARTER, 72, "tle"],
    ]);
    expect(group.getNote(0).getPhonemes()).toBe("t w ih n");
    expect(host.seen.messages[1]).toContain("1 note added, 1 changed, 1 taken out");
  });

  it("places the part at SAW's bars even after SAW's group was moved in Synthesizer V", () => {
    const host = fakeSynthesizerV({ clipboard: copied(VERSE) });
    run(host);
    host.track.getGroupReference(1).setTimeOffset(QUARTER);

    run(host);

    expect(notesOf(sawGroup(host)).map((note) => note.onset + QUARTER)).toEqual(VERSE.notes.map((note) => note.startTick * BLICKS_PER_TICK));
  });

  it("keeps following SAW's clipboard when asked, bringing in each new part with no click, once, as its own undo step", () => {
    const host = fakeSynthesizerV({ clipboard: copied(VERSE), okAnswers: [true] });
    run(host);
    expect(host.seen.finished).toBe(false);
    expect(host.seen.waitsMs).toEqual([1000]);

    host.seen.clipboard = "some other text";
    host.tick();
    host.seen.clipboard = copied({ ...VERSE, notes: VERSE.notes.slice(0, 1) });
    host.tick();
    host.tick();

    expect(notesOf(sawGroup(host))).toHaveLength(1);
    expect(host.seen.undoRecords).toBe(1);
    expect(host.seen.messages).toHaveLength(1);
    expect(host.seen.waitsMs).toHaveLength(4);
  });

  it("finishes after bringing in the part when not asked to follow", () => {
    const host = fakeSynthesizerV({ clipboard: copied(VERSE), okAnswers: [false] });

    run(host);

    expect(host.seen.finished).toBe(true);
    expect(host.seen.waitsMs).toEqual([]);
  });

  it("with no SAW part on the clipboard, copies the open group back for SAW, which reads the same notes where they sound", () => {
    const host = fakeSynthesizerV({ clipboard: copied(VERSE) });
    run(host);
    const reference = host.track.getGroupReference(1);
    reference.setTimeOffset(QUARTER);
    host.openGroup(reference);
    host.seen.clipboard = "";
    host.answerOk(true);

    run(host);

    expect(partFromSynthesizerV(host.seen.clipboard, TICKS_PER_QUARTER)).toEqual({
      track: "Vox Hook",
      tempoBpm: 96,
      notes: VERSE.notes.map((note) => ({ ...note, startTick: note.startTick + TICKS_PER_QUARTER, language: "english" })),
    });
    expect(host.seen.messages.at(-1)).toContain("Copied 3 notes of “SAW: Vox Hook” for SAW.");
    expect(host.seen.finished).toBe(true);
  });

  it("copies nothing when asked to send back and cancelled", () => {
    const host = fakeSynthesizerV({ clipboard: "", okAnswers: [false] });

    run(host);

    expect(host.seen.clipboard).toBe("");
    expect(host.seen.finished).toBe(true);
  });
});
