// The user's view of the project as Claude may change it: which track shows,
// the Grid step, the bars in view, the selection, and the switches for other
// tracks' notes. Worked out here against the project; the app carries it out.

import type { NoteRef, ProjectView, TrackSetting, TrackView } from "./bridge";
import type { TickRange } from "./pianoRoll/geometry";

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
  range: TickRange | null;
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

const capitalised = (words: string) => `${words[0].toUpperCase()}${words.slice(1)}`;

const notIfOff = (on: boolean) => (on ? "" : "not ");

type PlanPart = Partial<Omit<ViewPlan, "done">> & { done: string[] };

const NOTHING_TO_DO: PlanPart = { done: [] };

const EMPTY_PLAN: ViewPlan = {
  showTrack: null,
  gridTicks: null,
  range: null,
  selection: null,
  othersShown: null,
  settings: [],
  done: [],
};

function joined(parts: readonly PlanPart[]): ViewPlan {
  return parts.reduce<ViewPlan>(
    (plan, { settings = [], done, ...rest }) => ({
      ...plan,
      ...rest,
      settings: [...plan.settings, ...settings],
      done: [...plan.done, ...done],
    }),
    EMPTY_PLAN,
  );
}

const trackNames = (whole: ProjectView) => whole.tracks.map((track) => `"${track.name}"`).join(", ");

function namedTrack(whole: ProjectView, name: string): TrackView {
  const track = whole.tracks.find((each) => each.name === name);
  if (!track) {
    throw new Error(`nothing was changed: there is no track named "${name}". The tracks are: ${trackNames(whole)}.`);
  }
  return track;
}

const isRunOfBarsIn = (whole: ProjectView, bars: Bars) =>
  bars.startBar >= 1 && bars.endBar >= bars.startBar && bars.endBar <= whole.lengthBars;

function ticksOfBars(whole: ProjectView, bars: Bars): TickRange {
  if (!isRunOfBarsIn(whole, bars)) {
    throw new Error(
      `nothing was changed: ${inWords(bars)} is not a run of bars in the project, which has bars 1 to ${whole.lengthBars}.`,
    );
  }
  return { startTick: (bars.startBar - 1) * whole.ticksPerBar, endTick: bars.endBar * whole.ticksPerBar };
}

const notesStartingIn = (whole: ProjectView, trackId: number, { startTick, endTick }: TickRange) =>
  whole.notes.filter((note) => note.trackId === trackId && note.startTick >= startTick && note.startTick < endTick);

interface ShownTrackPlan {
  onTrack: TrackView | null;
  part: PlanPart;
}

function shownTrackPart(change: ViewChange, whole: ProjectView, showing: number | null): ShownTrackPlan {
  if (change.track === null) return { onTrack: whole.tracks.find((track) => track.id === showing) ?? null, part: NOTHING_TO_DO };
  const onTrack = namedTrack(whole, change.track);
  const done = [`The editor shows the track "${onTrack.name}"`];
  if (onTrack.id === showing) return { onTrack, part: { done } };
  if (change.select !== null) return { onTrack, part: { showTrack: onTrack.id, done } };
  return {
    onTrack,
    part: {
      showTrack: onTrack.id,
      selection: [],
      done: [...done, "Nothing is selected now (what was selected was the other track's)"],
    },
  };
}

const gridPart = (gridTicks: number | null, gridLabel: (ticks: number) => string): PlanPart =>
  gridTicks === null ? NOTHING_TO_DO : { gridTicks, done: [`The Grid is ${gridLabel(gridTicks)}`] };

const inViewPart = (bars: Bars | null, whole: ProjectView): PlanPart =>
  bars === null ? NOTHING_TO_DO : { range: ticksOfBars(whole, bars), done: [`${capitalised(inWords(bars))} in view`] };

function selectionPart(select: ViewChange["select"], whole: ProjectView, onTrack: TrackView | null): PlanPart {
  if (select === null) return NOTHING_TO_DO;
  if (select === "none") return { selection: [], done: ["Nothing is selected"] };
  if (onTrack === null) {
    throw new Error(`nothing was changed: no track is showing to select notes on. The tracks are: ${trackNames(whole)}.`);
  }
  const there = notesStartingIn(whole, onTrack.id, ticksOfBars(whole, select));
  if (there.length === 0) {
    throw new Error(
      `nothing was changed: no notes start in ${inWords(select)} of the track "${onTrack.name}", so there is nothing to select there.`,
    );
  }
  return {
    selection: there.map(({ clipId, noteId }) => ({ clipId, noteId })),
    done: [`${there.length} note(s) selected in ${inWords(select)} of "${onTrack.name}"`],
  };
}

const behindAllPart = (behindAll: boolean | null): PlanPart =>
  behindAll === null
    ? NOTHING_TO_DO
    : {
        othersShown: behindAll,
        done: [behindAll ? "Other tracks' notes are drawn behind the track showing" : "No track's notes are drawn behind another's"],
      };

type BehindSwitch = "shownOnOthers" | "showsOthers";

const SWITCH_WORDS: Record<BehindSwitch, (name: string, on: boolean) => string> = {
  shownOnOthers: (name, on) => `"${name}": its notes are ${notIfOff(on)}drawn behind the other tracks`,
  showsOthers: (name, on) => `"${name}": the other tracks' notes are ${notIfOff(on)}drawn behind it`,
};

const switchPart = (track: TrackView, type: BehindSwitch, on: boolean | null): PlanPart =>
  on === null
    ? NOTHING_TO_DO
    : { settings: [{ trackId: track.id, setting: { type, on } }], done: [SWITCH_WORDS[type](track.name, on)] };

function trackSwitchParts({ behindTrack, onOthers, othersHere }: ViewChange, whole: ProjectView): PlanPart[] {
  const switchAsked = onOthers !== null || othersHere !== null;
  if (behindTrack !== null && !switchAsked) {
    throw new Error(`nothing was changed: say what to set for "${behindTrack}": on_others, others_here, or both.`);
  }
  if (!switchAsked) return [];
  if (behindTrack === null) {
    throw new Error("nothing was changed: on_others and others_here are a track's switches: name the track they are for.");
  }
  const track = namedTrack(whole, behindTrack);
  return [switchPart(track, "shownOnOthers", onOthers), switchPart(track, "showsOthers", othersHere)];
}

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
  const { onTrack, part: shown } = shownTrackPart(change, whole, showing);
  const plan = joined([
    shown,
    gridPart(change.gridTicks, gridLabel),
    inViewPart(change.bars, whole),
    selectionPart(change.select, whole, onTrack),
    behindAllPart(change.behindAll),
    ...trackSwitchParts(change, whole),
  ]);
  if (plan.done.length === 0) throw new Error("nothing was changed: nothing was asked for.");
  return plan;
}
