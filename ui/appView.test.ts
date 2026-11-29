import { describe, expect, it } from "vitest";

import {
  anyStartsFrom,
  barsInViewText,
  clearedIf,
  clearedIfStartsWith,
  firstNotShowing,
  hasUnsavedWork,
  latestStepOf,
  onScreenOf,
  proposedTracksOf,
  soundsOf,
  undoHistoryOf,
  gridLabel,
  newProjectBlockedBecause,
  noteRefsOf,
  notesSelectedWord,
  onlyNotesThere,
  readoutText,
  selectedOnTrack,
  selectionAfterChange,
  selectionKey,
  sharedVelocity,
  shiftedLater,
  tookBackStep,
  trackNameOf,
  trackToShowAfter,
  whereDraggedTo,
  windowTitle,
} from "./appView";
import type { NoteView, ProjectView } from "./bridge";
import { track } from "./testing/fakeBridge";
import { high, low, openProposal, project, ref } from "./testing/rollFixture";
import { showTrack } from "./tracks";

const BAR = 3_840;
const onTracks = (...ids: number[]): ProjectView => ({ ...project, tracks: ids.map((id) => track(id, `Track ${id}`)) });
const withNoteOn = (whole: ProjectView, trackId: number): ProjectView => ({
  ...whole,
  notes: [...whole.notes, { ...low, clipId: 9, noteId: 9, trackId }],
});

describe("the Grid's name", () => {
  it("is its menu entry, or its ticks for a step the menu has not got", () => {
    expect(gridLabel(240)).toBe("1/16");
    expect(gridLabel(100)).toBe("100 ticks");
  });
});

describe("why a new project cannot be made now", () => {
  it("is that one is opening, before that Claude is answering", () => {
    expect(newProjectBlockedBecause(true, true)).toBe("Opening…");
    expect(newProjectBlockedBecause(false, true)).toBe(
      "Claude is still answering. Wait for it to finish before starting a new project.",
    );
    expect(newProjectBlockedBecause(false, false)).toBeNull();
  });
});

describe("the window's title", () => {
  it("is the project's name, marked the way macOS marks an unsaved document", () => {
    expect(windowTitle("Song", false)).toBe("Song");
    expect(windowTitle("Song", true)).toBe("Song — Edited");
  });
});

describe("what is selected", () => {
  it("is only what was picked among the showing track's notes, so nothing out of sight is selected", () => {
    const other = { clipId: 7, noteId: 1 };
    expect(selectedOnTrack([ref(low), other], [low, high])).toEqual([ref(low)]);
  });

  it("is nothing before a project has loaded", () => {
    expect(selectedOnTrack([ref(low)], null)).toEqual([]);
  });

  it("keeps the order of what is filtered", () => {
    expect(onlyNotesThere([high, low], [ref(low), ref(high)])).toEqual([high, low]);
  });

  it("is every note's address when all are selected", () => {
    expect(noteRefsOf([low, high])).toEqual([ref(low), ref(high)]);
  });

  it("is counted in notes, one note or several", () => {
    expect(notesSelectedWord(1)).toBe("note");
    expect(notesSelectedWord(2)).toBe("notes");
  });
});

describe("a track to bring into view", () => {
  it("is the first of them unless one of them is showing", () => {
    expect(firstNotShowing([2, 3], 1)).toBe(2);
    expect(firstNotShowing([2, 3], 3)).toBeNull();
    expect(firstNotShowing([2, 3], null)).toBe(2);
    expect(firstNotShowing([], 1)).toBeNull();
  });
});

describe("whether a change took back the latest step", () => {
  it("is whether the step that was latest is no longer done", () => {
    expect(tookBackStep(4, [1, 2, 3])).toBe(true);
    expect(tookBackStep(3, [1, 2, 3])).toBe(false);
    expect(tookBackStep(undefined, [])).toBe(false);
  });
});

describe("the track shown after a change", () => {
  it("is another track whose notes changed, when the showing one's did not", () => {
    const was = onTracks(1, 2);
    expect(trackToShowAfter(was, withNoteOn(was, 2), 1, false)).toBe(2);
  });

  it("stays put when the showing track's notes changed", () => {
    const was = onTracks(1, 2);
    expect(trackToShowAfter(was, withNoteOn(was, 1), 1, false)).toBeNull();
  });

  it("is the one after a deleted track, or before it when the step that made it was undone", () => {
    const was = onTracks(1, 2, 3);
    expect(trackToShowAfter(was, onTracks(1, 3), 2, false)).toBe(3);
    expect(trackToShowAfter(was, onTracks(1, 3), 2, true)).toBe(1);
  });

  it("is a track that has appeared, before anything else", () => {
    const was = onTracks(1, 2);
    expect(trackToShowAfter(was, withNoteOn(onTracks(1, 2, 3), 2), 1, false)).toBe(3);
  });
});

describe("the selection after a change", () => {
  const notesNow = [low, high];

  it("is what was selected before copies that were just undone, of what is still there", () => {
    const selectedBeforeUndone = [ref(low), { clipId: 7, noteId: 7 }];
    expect(selectionAfterChange({ current: [ref(high)], made: [ref(high)], selectedBeforeUndone, notesNow })).toEqual([ref(low)]);
  });

  it("is what the change made, brought back or changed", () => {
    expect(selectionAfterChange({ current: [ref(low)], made: [ref(high)], selectedBeforeUndone: undefined, notesNow })).toEqual([
      ref(high),
    ]);
  });

  it("is whatever survived a change that made nothing", () => {
    const current = [ref(low), { clipId: 7, noteId: 7 }];
    expect(selectionAfterChange({ current, made: [], selectedBeforeUndone: undefined, notesNow })).toEqual([ref(low)]);
  });
});

describe("a notice once something has worked", () => {
  it("goes when it began with one of the refusals that work settles", () => {
    const settle = clearedIfStartsWith("Could not paste", "Could not duplicate");
    expect(settle("Could not paste: no room")).toBeNull();
    expect(settle("Could not duplicate: no room")).toBeNull();
    expect(settle("Saved elsewhere")).toBe("Saved elsewhere");
    expect(settle(null)).toBeNull();
  });

  it("goes when it is exactly what no longer holds", () => {
    expect(clearedIf("Wait")("Wait")).toBeNull();
    expect(clearedIf("Wait")("Wait for it")).toBe("Wait for it");
  });
});

describe("a deleted track's name", () => {
  it("is its own, or 'the track' for one not found", () => {
    const whole = onTracks(1);
    expect(trackNameOf(whole, 1)).toBe("Track 1");
    expect(trackNameOf(whole, 5)).toBe("the track");
    expect(trackNameOf(null, 1)).toBe("the track");
  });
});

describe("notes added in one step", () => {
  it("are stopped by one that would start at or beyond a tick", () => {
    expect(anyStartsFrom([low, high], BAR)).toBe(true);
    expect(anyStartsFrom([low], BAR)).toBe(false);
  });

  it("are copied later by a shift, as placed notes", () => {
    expect(shiftedLater([low], 480)).toEqual([{ pitch: 50, startTick: 480, durationTicks: 960, velocity: 100 }]);
  });
});

describe("the bars in view, as Claude is told them", () => {
  it("is one bar, or a stretch of them", () => {
    expect(barsInViewText({ startTick: 0, endTick: BAR }, BAR)).toBe("bar 1");
    expect(barsInViewText({ startTick: BAR / 2, endTick: 2.5 * BAR }, BAR)).toBe("bars 1 to 3");
  });

  it("is nothing before the roll has said, or before a project has loaded", () => {
    expect(barsInViewText(null, BAR)).toBeNull();
    expect(barsInViewText({ startTick: 0, endTick: BAR }, null)).toBeNull();
  });
});

describe("the selected notes in the readout", () => {
  const moved: NoteView = { ...low, startTick: 960 };

  it("are where a drag in progress would put them", () => {
    expect(whereDraggedTo([low, high], [moved])).toEqual([moved, high]);
    expect(whereDraggedTo([low], undefined)).toEqual([low]);
  });

  it("names one note, or the bars several start in", () => {
    expect(readoutText([high], project, null)).toBe("A4 · 2.1.000 · 1/8");
    expect(readoutText([low, high], project, null)).toBe("bars 1 to 2");
  });
});

describe("the velocity field", () => {
  it("shows the velocity the selected notes share, or none when they differ", () => {
    expect(sharedVelocity([low, high])).toBe(100);
    expect(sharedVelocity([low, { ...high, velocity: 90 }])).toBeNull();
  });

  it("is a new field for each selection", () => {
    expect(selectionKey([low, high])).toBe("1:1 1:2");
  });
});

describe("what is on screen", () => {
  it("is nothing before a project has loaded", () => {
    expect(onScreenOf(null)).toEqual({ project: null, trackId: null, pads: null, onDrumTrack: false, proposal: null });
  });

  it("is the showing track's project, its pads on a drum track, and the open proposal", () => {
    const whole: ProjectView = { ...onTracks(1, 2), tracks: [track(1, "Synth"), track(2, "Drums", { sound: "drums" })], proposal: openProposal };
    const drums = showTrack(whole, 2);
    expect(onScreenOf(drums)).toEqual({ project: drums.project, trackId: 2, pads: whole.pads, onDrumTrack: true, proposal: openProposal });
    expect(onScreenOf(showTrack(whole, 1))).toMatchObject({ trackId: 1, pads: null, onDrumTrack: false });
  });
});

describe("the project as a whole", () => {
  it("lists the tracks an open proposal changes, or none", () => {
    expect(proposedTracksOf({ ...project, proposal: openProposal })).toEqual([1]);
    expect(proposedTracksOf(project)).toEqual([]);
    expect(proposedTracksOf(null)).toEqual([]);
  });

  it("has unsaved work when the project does, or a conversation waits for its first save", () => {
    expect(hasUnsavedWork({ ...project, unsaved: true }, false)).toBe(true);
    expect(hasUnsavedWork(project, true)).toBe(true);
    expect(hasUnsavedWork(project, false)).toBe(false);
    expect(hasUnsavedWork(null, false)).toBe(false);
  });

  it("has the step an undo would undo, and its undo history, once loaded", () => {
    const stepped: ProjectView = { ...project, doneSteps: [3, 4], redoStep: 5 };
    expect(latestStepOf(stepped)).toBe(4);
    expect(latestStepOf(null)).toBeUndefined();
    expect(undoHistoryOf(stepped)).toEqual({ doneSteps: [3, 4], redoStep: 5 });
    expect(undoHistoryOf(null)).toEqual({ doneSteps: [], redoStep: null });
  });

  it("has its sounds, or none before it has said", () => {
    expect(soundsOf(project)).toBe(project.sounds);
    expect(soundsOf(null)).toEqual([]);
  });
});
