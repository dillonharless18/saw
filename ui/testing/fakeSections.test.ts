import { describe, expect, it } from "vitest";

import type { EditCommand, ProjectView } from "../bridge";
import { emptyProject } from "./fakeBridge";
import { kindOf, withCycleChanged, withSectionsChanged } from "./fakeSections";

const BAR = emptyProject.ticksPerBar;
const bars = (first: number, last: number) => ({ startTick: (first - 1) * BAR, endTick: last * BAR });
const added = (name: string, first: number, last: number): EditCommand => ({ type: "addSection", name, ...bars(first, last) });
const after = (commands: EditCommand[], start: ProjectView = emptyProject) => commands.reduce(withSectionsChanged, start);

describe("the stand-in engine's sections, by the core's rules (ADR 199)", () => {
  it("adds them in song order, with ids of their own and their kind, and changes the song", () => {
    const song = after([added("Chorus 1", 5, 8), added(" Verse 1 ", 1, 4)]);
    expect(song.sections.map(({ id, name, kind, startTick }) => ({ id, name, kind, startTick }))).toEqual([
      { id: 2, name: "Verse 1", kind: "verse", startTick: 0 },
      { id: 1, name: "Chorus 1", kind: "chorus", startTick: 4 * BAR },
    ]);
    expect(song.unsaved).toBe(true);
  });

  it("works out the kind as the core does", () => {
    expect(["Intro", "verse 2", "Pre-Chorus 1", "pre chorus", "CHORUS", "Bridge 3", "Break", "Tag", "Outro", "Big chorus", "Chorus A", "Solo"].map(kindOf)).toEqual([
      "intro",
      "verse",
      "preChorus",
      "preChorus",
      "chorus",
      "bridge",
      "break",
      "tag",
      "outro",
      "other",
      "other",
      "other",
    ]);
  });

  it("refuses an overlap with the core's words, naming the section in the way", () => {
    const song = after([added("Verse 1", 1, 8)]);
    expect(() => withSectionsChanged(song, added("Chorus 1", 8, 12))).toThrow(
      'nothing was changed: the section "Verse 1" is at bars 1 to 8, and sections never overlap; pick a stretch outside it, or shorten it first',
    );
  });

  it("refuses an empty or overlong name and a section with no length", () => {
    expect(() => after([added("  ", 1, 2)])).toThrow("nothing was changed: a section needs a name");
    expect(() => after([added("x".repeat(65), 1, 2)])).toThrow(/cannot name a section: a name is at most 64 characters on one line/u);
    expect(() => after([{ type: "addSection", name: "Verse 1", startTick: BAR, endTick: BAR }])).toThrow("nothing was changed: a section must end after it starts");
  });

  it("renames, sets a range against the others and removes; the same name or range changes nothing", () => {
    const song = after([added("Verse 1", 1, 4), added("Chorus 1", 5, 8)]);
    expect(after([{ type: "renameSection", sectionId: 1, name: "Bridge" }], song).sections[0]).toMatchObject({ name: "Bridge", kind: "bridge" });
    expect(after([{ type: "renameSection", sectionId: 1, name: "Verse 1" }], song)).toBe(song);
    expect(after([{ type: "setSectionRange", sectionId: 1, ...bars(1, 4) }], song)).toBe(song);
    expect(() => after([{ type: "setSectionRange", sectionId: 1, ...bars(1, 5) }], song)).toThrow(/the section "Chorus 1" is at bars 5 to 8/u);
    expect(after([{ type: "removeSection", sectionId: 2 }], song).sections.map(({ name }) => name)).toEqual(["Verse 1"]);
    expect(() => after([{ type: "removeSection", sectionId: 9 }], song)).toThrow("nothing was changed: there is no section 9");
  });

  it("in the preview, sets the cycle as the core does: a new range turns it on", () => {
    const off = { ...emptyProject, cycleOn: false };
    expect(withCycleChanged(off, { type: "setCycle", ...bars(2, 3) })).toMatchObject({ cycleOn: true, cycleRange: bars(2, 3) });
    expect(withCycleChanged(emptyProject, { type: "setCycling", on: false }).cycleOn).toBe(false);
  });
});
