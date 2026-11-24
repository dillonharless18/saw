// Seam: `planView`, which works out what a change of view Claude asks for
// comes to in a given project, or refuses it in words for Claude.

import { describe, expect, it } from "vitest";

import type { NoteView, ProjectView } from "./bridge";
import { track } from "./testing/fakeBridge";
import { project } from "./testing/rollFixture";
import { NO_VIEW_CHANGE, planView, type ViewChange } from "./viewChange";

const SYNTH = 1;
const BASS = 2;
const BAR = 3_840;
const bassNote: NoteView = { clipId: 2, noteId: 1, trackId: BASS, pitch: 40, startTick: BAR, durationTicks: 960, velocity: 100 };
/** The fixture's two synth notes (bars 1 and 2), and a bass with one note in bar 2. */
const twoTracks: ProjectView = {
  ...project,
  tracks: [track(SYNTH, "Synth"), track(BASS, "Bass", { sound: "bass" })],
  notes: [...project.notes, bassNote],
};
const gridLabel = (ticks: number) => `${ticks} ticks`;
const plan = (change: Partial<ViewChange>, showing = SYNTH) => planView({ ...NO_VIEW_CHANGE, ...change }, twoTracks, showing, gridLabel);

describe("a change of view Claude asks for", () => {
  it("shows a track by its name, letting go of a selection that was the other track's", () => {
    expect(plan({ track: "Bass" })).toMatchObject({
      showTrack: BASS,
      selection: [],
      done: ['The editor shows the track "Bass"', "Nothing is selected now (what was selected was the other track's)"],
    });
  });

  it("leaves the editor and the selection alone when the track asked for is the one showing", () => {
    expect(plan({ track: "Synth" })).toMatchObject({ showTrack: null, selection: null, done: ['The editor shows the track "Synth"'] });
  });

  it("sets the Grid, and brings bars into view as ticks", () => {
    expect(plan({ gridTicks: 480 })).toMatchObject({ gridTicks: 480, done: ["The Grid is 480 ticks"] });
    expect(plan({ bars: { startBar: 2, endBar: 2 } })).toMatchObject({
      range: { startTick: BAR, endTick: 2 * BAR },
      done: ["Bar 2 in view"],
    });
  });

  it("selects the notes that start in the bars, on the track showing or the one it is told to show", () => {
    const onSynth = plan({ select: { startBar: 1, endBar: 1 } });
    expect(onSynth.selection).toEqual([{ clipId: project.notes[0].clipId, noteId: project.notes[0].noteId }]);
    expect(onSynth.done).toEqual(['1 note(s) selected in bar 1 of "Synth"']);

    const onBass = plan({ track: "Bass", select: { startBar: 2, endBar: 2 } });
    expect(onBass.selection).toEqual([{ clipId: bassNote.clipId, noteId: bassNote.noteId }]);
    expect(plan({ select: "none" })).toMatchObject({ selection: [], done: ["Nothing is selected"] });
  });

  it("sets the switch for all tracks, and a track's own two", () => {
    expect(plan({ behindAll: false })).toMatchObject({ othersShown: false });
    expect(plan({ behindTrack: "Bass", onOthers: false, othersHere: true }).settings).toEqual([
      { trackId: BASS, setting: { type: "shownOnOthers", on: false } },
      { trackId: BASS, setting: { type: "showsOthers", on: true } },
    ]);
  });

  it("refuses what cannot be done, saying what there is", () => {
    expect(() => plan({ track: "Keys" })).toThrow('there is no track named "Keys". The tracks are: "Synth", "Bass".');
    expect(() => plan({ bars: { startBar: 2, endBar: 9 } })).toThrow("the project, which has bars 1 to 2");
    expect(() => plan({ select: { startBar: 1, endBar: 1 } }, BASS)).toThrow('no notes start in bar 1 of the track "Bass"');
    expect(() => plan({ onOthers: true })).toThrow("name the track they are for");
    expect(() => plan({ behindTrack: "Bass" })).toThrow('say what to set for "Bass"');
    expect(() => plan({})).toThrow("nothing was asked for");
  });
});
