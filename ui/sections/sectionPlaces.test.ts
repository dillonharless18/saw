import { describe, expect, it } from "vitest";

import type { SectionView } from "../bridge";
import { kindOf } from "../testing/fakeSections";
import {
  addedRange,
  draggedRange,
  isLooped,
  loopCommand,
  loopRange,
  nameShown,
  namesOffered,
  newSectionRange,
  rangeAtTheEnd,
  rangePlace,
  sectionBlocks,
  sectionKeyAction,
  sectionName,
  shortName,
  showsItsLoop,
  steppedRange,
} from "./sectionPlaces";

const BAR = 1920;
const BEAT = 480;
const SONG = 48 * BAR;

const section = (id: number, name: string, firstBar: number, lastBar: number): SectionView => ({
  id,
  name,
  kind: kindOf(name),
  startTick: (firstBar - 1) * BAR,
  endTick: lastBar * BAR,
});

const INTRO = section(1, "Intro", 1, 4);
const VERSE = section(2, "Verse 1", 5, 12);
const CHORUS = section(3, "Chorus 1", 13, 20);
const OUTRO = section(4, "Outro", 25, 32);
const SONG_SECTIONS = [INTRO, VERSE, CHORUS, OUTRO];
const bounds = { sections: SONG_SECTIONS, lengthTicks: SONG };
const bars = (first: number, last: number) => ({ startTick: (first - 1) * BAR, endTick: last * BAR });

describe("the names the + offers", () => {
  it("in a new song: Intro, Verse 1, Pre-chorus, Chorus 1, Bridge, Break and Outro", () => {
    expect(namesOffered([]).map(({ name }) => name)).toEqual(["Intro", "Verse 1", "Pre-chorus", "Chorus 1", "Bridge", "Break", "Outro"]);
  });

  it("numbers verses and choruses on from the ones in the song, and the others once there would be a second", () => {
    const named = namesOffered([...SONG_SECTIONS, section(9, "Verse 2", 21, 24)]).map(({ name }) => name);
    expect(named).toEqual(["Intro 2", "Verse 3", "Pre-chorus", "Chorus 2", "Bridge", "Break", "Outro 2"]);
  });

  it("skips a number already taken, whatever its case", () => {
    expect(namesOffered([section(1, "chorus 2", 1, 4)]).find(({ kind }) => kind === "chorus")?.name).toBe("Chorus 3");
  });

  it("gives each name its kind, for its colour", () => {
    expect(namesOffered([]).map(({ kind }) => kind)).toEqual(["intro", "verse", "preChorus", "chorus", "bridge", "break", "outro"]);
  });
});

describe("where a new section goes", () => {
  it("with nothing pointed at: 8 bars after the last section", () => {
    expect(newSectionRange(SONG_SECTIONS, SONG, BAR, null)).toEqual(bars(33, 40));
  });

  it("in a new song: bars 1 to 8", () => {
    expect(newSectionRange([], SONG, BAR, null)).toEqual(bars(1, 8));
  });

  it("fills the gap pointed at, between two sections", () => {
    expect(newSectionRange(SONG_SECTIONS, SONG, BAR, 22 * BAR)).toEqual(bars(21, 24));
  });

  it("fills a gap before the first section", () => {
    expect(newSectionRange([CHORUS], SONG, BAR, 2 * BAR)).toEqual(bars(1, 12));
  });

  it("pointed after the last section, goes at the end as the + does", () => {
    expect(newSectionRange(SONG_SECTIONS, SONG, BAR, 44 * BAR)).toEqual(bars(33, 40));
  });

  it("pointed at a section, is none", () => {
    expect(newSectionRange(SONG_SECTIONS, SONG, BAR, 14 * BAR)).toBeNull();
  });

  it("stops at the song's end, and there is no room once the last section reaches it", () => {
    expect(rangeAtTheEnd([section(1, "Verse 1", 1, 44)], SONG, BAR)).toEqual(bars(45, 48));
    expect(rangeAtTheEnd([section(1, "Verse 1", 1, 48)], SONG, BAR)).toBeNull();
  });
});

describe("where the + puts a section", () => {
  it("in the gap after the selected section", () => {
    expect(addedRange(SONG_SECTIONS, SONG, BAR, CHORUS.id)).toEqual(bars(21, 24));
  });

  it("at the end when the selected section has no gap after it, or nothing is selected", () => {
    expect(addedRange(SONG_SECTIONS, SONG, BAR, VERSE.id)).toEqual(bars(33, 40));
    expect(addedRange(SONG_SECTIONS, SONG, BAR, null)).toEqual(bars(33, 40));
  });

  it("in the first gap once there is no room at the end, so every gap is reached without a pointer", () => {
    const toTheEnd = [INTRO, CHORUS, section(4, "Outro", 25, 48)];
    expect(addedRange(toTheEnd, SONG, BAR, null)).toEqual(bars(5, 12));
    expect(addedRange([section(1, "Verse 1", 1, 48)], SONG, BAR, 1)).toBeNull();
  });
});

describe("dragging an edge", () => {
  it("snaps the end to a bar and stops where the next section starts", () => {
    expect(draggedRange(CHORUS, "end", 22.4 * BAR, BAR, bounds)).toEqual(bars(13, 22));
    expect(draggedRange(CHORUS, "end", 30 * BAR, BAR, bounds)).toEqual(bars(13, 24));
  });

  it("stops the start where the section before ends", () => {
    expect(draggedRange(CHORUS, "start", 2 * BAR, BAR, bounds)).toEqual(bars(13, 20));
    expect(draggedRange(OUTRO, "start", 18 * BAR, BAR, bounds)).toEqual(bars(21, 32));
  });

  it("keeps a section at least a bar long, or a beat with Option", () => {
    expect(draggedRange(CHORUS, "end", 0, BAR, bounds)).toEqual(bars(13, 13));
    expect(draggedRange(CHORUS, "end", 0, BEAT, bounds)).toEqual({ startTick: 12 * BAR, endTick: 12 * BAR + BEAT });
  });

  it("stops the last section's end at the song's end", () => {
    expect(draggedRange(OUTRO, "end", 60 * BAR, BAR, bounds)).toEqual(bars(25, 48));
  });
});

describe("moving an edge by a bar from the keyboard", () => {
  it("moves the end a bar either way, up to the next section", () => {
    expect(steppedRange(CHORUS, "end", 1, BAR, bounds)).toEqual(bars(13, 21));
    expect(steppedRange(CHORUS, "end", -1, BAR, bounds)).toEqual(bars(13, 19));
    expect(steppedRange(VERSE, "end", 1, BAR, bounds)).toEqual(bars(5, 12));
  });

  it("moves the start, and goes to the next bar line from an edge inside a bar", () => {
    expect(steppedRange(OUTRO, "start", -1, BAR, bounds)).toEqual(bars(24, 32));
    const inside = { ...OUTRO, startTick: 24 * BAR + BEAT };
    expect(steppedRange(inside, "start", -1, BAR, { ...bounds, sections: [inside] })).toEqual(bars(25, 32));
  });
});

describe("looping a section", () => {
  it("sets the cycle to the section, within the song", () => {
    expect(loopRange(CHORUS, SONG)).toEqual(bars(13, 20));
    expect(loopRange(section(5, "Tag", 45, 52), SONG)).toEqual(bars(45, 48));
    expect(loopRange(section(5, "Tag", 49, 52), SONG)).toBeNull();
  });

  it("is looped while the cycle is on over exactly it", () => {
    expect(isLooped(CHORUS, { cycleOn: true, cycleRange: bars(13, 20), lengthTicks: SONG })).toBe(true);
    expect(isLooped(CHORUS, { cycleOn: false, cycleRange: bars(13, 20), lengthTicks: SONG })).toBe(false);
    expect(isLooped(CHORUS, { cycleOn: true, cycleRange: bars(13, 21), lengthTicks: SONG })).toBe(false);
  });

  it("sets the cycle to a section not looped, turns the cycle off for one that is, and does nothing past the song's end", () => {
    expect(loopCommand(CHORUS, { cycleOn: false, cycleRange: bars(13, 20), lengthTicks: SONG })).toEqual({ type: "setCycle", ...bars(13, 20) });
    expect(loopCommand(CHORUS, { cycleOn: true, cycleRange: bars(13, 20), lengthTicks: SONG })).toEqual({ type: "setCycling", on: false });
    expect(loopCommand(section(5, "Tag", 49, 52), { cycleOn: false, cycleRange: bars(1, 4), lengthTicks: SONG })).toBeNull();
  });
});

describe("keys on a section", () => {
  const press = (key: string, held: Partial<{ shiftKey: boolean; altKey: boolean; metaKey: boolean; ctrlKey: boolean }> = {}) => ({
    key,
    shiftKey: false,
    altKey: false,
    metaKey: false,
    ctrlKey: false,
    ...held,
  });
  const keyOn = (pressed: ReturnType<typeof press>, on = VERSE) => sectionKeyAction(pressed, on, SONG_SECTIONS, BAR, bounds);

  it("arrows, Home and End move between sections, and stop at either end", () => {
    expect(keyOn(press("ArrowRight"))).toEqual({ type: "focus", id: CHORUS.id });
    expect(keyOn(press("ArrowLeft"))).toEqual({ type: "focus", id: INTRO.id });
    expect(keyOn(press("ArrowLeft"), INTRO)).toEqual({ type: "nothing" });
    expect(keyOn(press("Home"))).toEqual({ type: "focus", id: INTRO.id });
    expect(keyOn(press("End"))).toEqual({ type: "focus", id: OUTRO.id });
  });

  it("Shift-arrows move the end a bar, Option-Shift-arrows the start, and a move that changes nothing does nothing", () => {
    expect(keyOn(press("ArrowLeft", { shiftKey: true }))).toEqual({ type: "setRange", range: bars(5, 11) });
    expect(keyOn(press("ArrowLeft", { shiftKey: true, altKey: true }))).toEqual({ type: "nothing" });
    expect(keyOn(press("ArrowRight", { shiftKey: true, altKey: true }))).toEqual({ type: "setRange", range: bars(6, 12) });
  });

  it("Enter renames; keys with Command, and keys it has no use for, are left to the app", () => {
    expect(keyOn(press("Enter"))).toEqual({ type: "rename" });
    expect(keyOn(press("ArrowRight", { metaKey: true }))).toBeNull();
    expect(keyOn(press("c"))).toBeNull();
    expect(keyOn(press("Delete"))).toBeNull();
  });
});

describe("a block in the lane", () => {
  it("is placed on the axis, and a section past the song's end is not drawn", () => {
    const axis = { startTick: 0, endTick: SONG, width: 480 };
    const blocks = sectionBlocks([CHORUS, section(5, "Tag", 49, 52)], axis, SONG, BAR);
    expect(blocks).toEqual([{ ...CHORUS, left: 120, width: 80, firstBar: 13, lastBar: 20 }]);
  });

  it("is said with its bars, and whether it is looped", () => {
    expect(sectionName({ name: "Chorus 1", firstBar: 13, lastBar: 20 }, true)).toBe("Chorus 1, bars 13 to 20, looped");
    expect(sectionName({ name: "Break", firstBar: 9, lastBar: 9 }, false)).toBe("Break, bar 9");
  });

  it("shows a short form when the name does not fit, counting the loop button", () => {
    expect(nameShown({ name: "Chorus 1", kind: "chorus" }, 120, true)).toBe("Chorus 1");
    expect(nameShown({ name: "Chorus 1", kind: "chorus" }, 66, true)).toBe("C1");
    expect(nameShown({ name: "Chorus 1", kind: "chorus" }, 72, false)).toBe("Chorus 1");
  });

  it("shows no text when even the short form does not fit, leaving its name to the tooltip and screen reader", () => {
    expect(nameShown({ name: "Break", kind: "break" }, 18, false)).toBe("Bk");
    expect(nameShown({ name: "Pre-chorus 2", kind: "preChorus" }, 14, false)).toBe("");
  });

  it("places a range on the axis, or nowhere when it is off it", () => {
    const axis = { startTick: 0, endTick: 8 * BAR, width: 800 };
    expect(rangePlace(bars(3, 4), axis)).toEqual({ left: 200, width: 200 });
    expect(rangePlace(bars(9, 10), axis)).toBeNull();
  });

  it("has a short form for every kind, and the first letters of any other name", () => {
    expect(["Intro", "Verse 2", "Pre-chorus 1", "Chorus 3", "Bridge", "Break", "Tag", "Outro", "Solo 2"].map((name) => shortName(name, kindOf(name)))).toEqual([
      "In",
      "V2",
      "P1",
      "C3",
      "Br",
      "Bk",
      "Tg",
      "Ou",
      "So2",
    ]);
  });

  it("shows its loop button when it is wide enough or looped", () => {
    expect([showsItsLoop(64, false), showsItsLoop(40, false), showsItsLoop(40, true)]).toEqual([true, false, true]);
  });
});
