// The user's view of the project as Claude may change it: which track shows,
// the Grid step, the bars in view, the selection, and the switches for other
// tracks' notes. Worked out here against the project; the app carries it out.

import type { NoteRef, ProjectView, TrackSetting } from "./bridge";

/** A range of whole bars, counted from 1, both ends included. */
export interface Bars {
  startBar: number;
  endBar: number;
}

/** What Claude asks of the view. Null leaves a thing as it is. */
export interface ViewChange {
  /** Show the track of this name in the editor. */
  track: string | null;
  /** Set the Grid to this step, in ticks. */
  gridTicks: number | null;
  /** Bring these bars into view. */
  bars: Bars | null;
  /** Select nothing, or the notes that start in these bars of the track showing. */
  select: "none" | Bars | null;
  /** Whether any track's notes are drawn behind another's. */
  behindAll: boolean | null;
  /** The track `onOthers` and `othersHere` are for. */
  behindTrack: string | null;
  /** Whether that track's notes are drawn behind the others. */
  onOthers: boolean | null;
  /** Whether the others' notes are drawn behind that track. */
  othersHere: boolean | null;
}

/** A change that asks for nothing: spread over it what is asked. */
export const NO_VIEW_CHANGE: ViewChange = {
  track: null,
  gridTicks: null,
  bars: null,
  select: null,
  behindAll: null,
  behindTrack: null,
  onOthers: null,
  othersHere: null,
};

/** What the app is to do for a `ViewChange`, each part null where there is nothing to do. */
export interface ViewPlan {
  /** The id of the track to show. */
  showTrack: number | null;
  gridTicks: number | null;
  /** The stretch to bring into view, in ticks. */
  range: { startTick: number; endTick: number } | null;
  /** The notes to select (none, for an empty list). */
  selection: NoteRef[] | null;
  othersShown: boolean | null;
  /** The switches to set, each on its track. */
  settings: { trackId: number; setting: TrackSetting }[];
  /** What it comes to, a line for each thing, for telling Claude. */
  done: string[];
}

/** What changing the view came to: what was done, and the selection if it was set. */
export interface ViewChanged {
  done: string[];
  selection: NoteRef[] | null;
}

const inWords = ({ startBar, endBar }: Bars) => (startBar === endBar ? `bar ${startBar}` : `bars ${startBar} to ${endBar}`);

/**
 * What to do for `change`, in the project `whole` with the track `showing`
 * in the editor. `gridLabel` names a Grid step. Throws, in words for
 * Claude, if the change cannot be made: none of it is then to be made.
 */
export function planView(
  change: ViewChange,
  whole: ProjectView,
  showing: number | null,
  gridLabel: (ticks: number) => string,
): ViewPlan {
  const listed = whole.tracks.map((track) => `"${track.name}"`).join(", ");
  const called = (name: string) => {
    const track = whole.tracks.find((each) => each.name === name);
    if (!track) throw new Error(`nothing was changed: there is no track named "${name}". The tracks are: ${listed}.`);
    return track;
  };
  const inProject = (bars: Bars) => {
    if (bars.startBar < 1 || bars.endBar < bars.startBar || bars.endBar > whole.lengthBars) {
      throw new Error(
        `nothing was changed: ${inWords(bars)} is not a run of bars in the project, which has bars 1 to ${whole.lengthBars}.`,
      );
    }
    return { startTick: (bars.startBar - 1) * whole.ticksPerBar, endTick: bars.endBar * whole.ticksPerBar };
  };
  const plan: ViewPlan = { showTrack: null, gridTicks: null, range: null, selection: null, othersShown: null, settings: [], done: [] };

  let onTrack = whole.tracks.find((track) => track.id === showing) ?? null;
  if (change.track !== null) {
    onTrack = called(change.track);
    plan.done.push(`The editor shows the track "${onTrack.name}"`);
    if (onTrack.id !== showing) {
      plan.showTrack = onTrack.id;
      // Another track's notes cannot be selected: what was selected is let go, unless this asks for a selection.
      if (change.select === null) {
        plan.selection = [];
        plan.done.push("Nothing is selected now (what was selected was the other track's)");
      }
    }
  }
  if (change.gridTicks !== null) {
    plan.gridTicks = change.gridTicks;
    plan.done.push(`The Grid is ${gridLabel(change.gridTicks)}`);
  }
  if (change.bars !== null) {
    plan.range = inProject(change.bars);
    plan.done.push(`${inWords(change.bars)[0].toUpperCase()}${inWords(change.bars).slice(1)} in view`);
  }
  if (change.select === "none") {
    plan.selection = [];
    plan.done.push("Nothing is selected");
  } else if (change.select !== null) {
    if (onTrack === null) throw new Error(`nothing was changed: no track is showing to select notes on. The tracks are: ${listed}.`);
    const { startTick, endTick } = inProject(change.select);
    const track = onTrack;
    const there = whole.notes.filter((note) => note.trackId === track.id && note.startTick >= startTick && note.startTick < endTick);
    if (there.length === 0) {
      throw new Error(
        `nothing was changed: no notes start in ${inWords(change.select)} of the track "${track.name}", so there is nothing to select there.`,
      );
    }
    plan.selection = there.map(({ clipId, noteId }) => ({ clipId, noteId }));
    plan.done.push(`${there.length} note(s) selected in ${inWords(change.select)} of "${track.name}"`);
  }
  if (change.behindAll !== null) {
    plan.othersShown = change.behindAll;
    plan.done.push(change.behindAll ? "Other tracks' notes are drawn behind the track showing" : "No track's notes are drawn behind another's");
  }
  if (change.behindTrack !== null && change.onOthers === null && change.othersHere === null) {
    throw new Error(`nothing was changed: say what to set for "${change.behindTrack}": on_others, others_here, or both.`);
  }
  if (change.onOthers !== null || change.othersHere !== null) {
    if (change.behindTrack === null) {
      throw new Error("nothing was changed: on_others and others_here are a track's switches: name the track they are for.");
    }
    const track = called(change.behindTrack);
    if (change.onOthers !== null) {
      plan.settings.push({ trackId: track.id, setting: { type: "shownOnOthers", on: change.onOthers } });
      plan.done.push(`"${track.name}": its notes are ${change.onOthers ? "" : "not "}drawn behind the other tracks`);
    }
    if (change.othersHere !== null) {
      plan.settings.push({ trackId: track.id, setting: { type: "showsOthers", on: change.othersHere } });
      plan.done.push(`"${track.name}": the other tracks' notes are ${change.othersHere ? "" : "not "}drawn behind it`);
    }
  }
  if (plan.done.length === 0) throw new Error("nothing was changed: nothing was asked for.");
  return plan;
}
