import { NOTHING_SELECTED, sameNote, type BarsAndBeats, type ClipId, type LeftAsItIs, type NoteRef, type ProjectView, type RecordInput, type Selected, type Tick, type TrackId, type TrackSetting, type TrackView } from "./bridge";
import { TOOLBAR_KEYS } from "./appKeys";
import type { OnScreen } from "./editorAsked";
import type { TickRange } from "./pianoRoll/geometry";
import { barOf } from "./pianoRoll/noteText";
import { quotedName } from "./quotedName";
import { clickAskedInWords, type ClickAsked } from "./settings/click";
import { trackHeadsAskedInWords, type TrackHeadsAsked } from "./trackHeads";
import { themeAskedInWords, type Theme } from "./settings/theme";
import { coloursChangedInWords, type ColoursChanged } from "./themes/coloursByClaude";
import { toolbarHiddenInWords, type ToolbarHidden } from "./toolbar/toolbarItems";
import { stripInWords } from "./strip/stripChoice";
import type { StripEntryId } from "./strip/stripEntries";
import { paneWidthsAskedInWords, songMapHeightInWords, type PaneWidthsAsked } from "./paneSizes";

export type LayoutAction = "save" | "update" | "delete";

export interface LayoutAsked {
  name: string;
  action: LayoutAction | "apply";
}

export interface Bars {
  startBar: number;
  endBar: number;
}

type TrackName = string;

export const SELECT_HOWS = ["replace", "add", "remove"] as const;

export type SelectHow = (typeof SELECT_HOWS)[number];

export const REPLACE: Extract<SelectHow, "replace"> = "replace";

export type PitchesInBars = BarsAndBeats & { pitches: string; how: SelectHow };

export interface ClipAtBar {
  clipAtBar: number;
}

export interface ChosenClip {
  clip: ClipId;
}

export interface NamedNotes {
  namedNotes: string;
  how: SelectHow;
}

export interface NotesFoundByName {
  foundByName: NoteRef[];
  how: SelectHow;
}

export interface FoundNotes {
  bars: PitchesInBars;
  notes: NoteRef[];
}

export interface ViewChangeSelecting<Select> {
  track: TrackName | LeftAsItIs;
  gridTicks: Tick | LeftAsItIs;
  bars: Bars | LeftAsItIs;
  select: "none" | Select | LeftAsItIs;
  behindAll: boolean | LeftAsItIs;
  behindTrack: TrackName | LeftAsItIs;
  onOthers: boolean | LeftAsItIs;
  othersHere: boolean | LeftAsItIs;
  recordInput: RecordInput | LeftAsItIs;
  keySnap: boolean | LeftAsItIs;
  metronome: boolean | LeftAsItIs;
  countIn: boolean | LeftAsItIs;
  recordSnap: boolean | LeftAsItIs;
  clipsShown: boolean | LeftAsItIs;
  soundMenus: boolean | LeftAsItIs;
  clickVolume: number | LeftAsItIs;
  clickPitch: number | LeftAsItIs;
  clickLength: number | LeftAsItIs;
  panKnobs: boolean | LeftAsItIs;
  behindSwitches: boolean | LeftAsItIs;
  theme: Theme | LeftAsItIs;
  colours: string | LeftAsItIs;
  toolbarHidden: ToolbarHidden | LeftAsItIs;
  strip: readonly StripEntryId[] | LeftAsItIs;
  trackListWidth: number | LeftAsItIs;
  chatWidth: number | LeftAsItIs;
  songMapHeight: number | LeftAsItIs;
  layout: string | LeftAsItIs;
  layoutAction: LayoutAction | LeftAsItIs;
}

export type ViewChange = ViewChangeSelecting<PitchesInBars | ClipAtBar | NamedNotes>;

export type ViewToPlan = Omit<ViewChangeSelecting<FoundNotes | ChosenClip | NotesFoundByName>, "colours"> & { colours: ColoursChanged | NothingToDo };

export const NO_VIEW_CHANGE: ViewChange = {
  track: null,
  gridTicks: null,
  bars: null,
  select: null,
  behindAll: null,
  behindTrack: null,
  onOthers: null,
  othersHere: null,
  recordInput: null,
  keySnap: null,
  metronome: null,
  countIn: null,
  recordSnap: null,
  clipsShown: null,
  soundMenus: null,
  clickVolume: null,
  clickPitch: null,
  clickLength: null,
  panKnobs: null,
  behindSwitches: null,
  theme: null,
  colours: null,
  toolbarHidden: null,
  strip: null,
  trackListWidth: null,
  chatWidth: null,
  songMapHeight: null,
  layout: null,
  layoutAction: null,
};

type NothingToDo = null;

type LineForClaude = string;

export interface ViewPlan {
  showTrack: TrackId | NothingToDo;
  gridTicks: Tick | NothingToDo;
  range: TickRange | NothingToDo;
  selection: Selected | NothingToDo;
  selectionToTell: NoteRef[] | NothingToDo;
  othersShown: boolean | NothingToDo;
  recordInput: RecordInput | NothingToDo;
  keySnap: boolean | NothingToDo;
  metronome: boolean | NothingToDo;
  countIn: boolean | NothingToDo;
  recordSnap: boolean | NothingToDo;
  clipsShown: boolean | NothingToDo;
  soundMenus: boolean | NothingToDo;
  click: ClickAsked | NothingToDo;
  trackHeads: TrackHeadsAsked | NothingToDo;
  theme: Theme | NothingToDo;
  colours: ColoursChanged | NothingToDo;
  toolbarHidden: ToolbarHidden | NothingToDo;
  strip: readonly StripEntryId[] | NothingToDo;
  paneWidths: PaneWidthsAsked | NothingToDo;
  songMapHeight: number | NothingToDo;
  layout: LayoutAsked | NothingToDo;
  settings: { trackId: TrackId; setting: TrackSetting }[];
  done: LineForClaude[];
}

export interface ViewChanged {
  done: LineForClaude[];
  selection: Selected | null;
  colours?: ColoursChanged;
}

export interface ClipToFind {
  trackId: TrackId;
  tick: Tick;
}

const inWords = ({ startBar, endBar }: Bars) => (startBar === endBar ? `bar ${startBar}` : `bars ${startBar} to ${endBar}`);

const FIRST_BEAT = 1;

function spanInWords({ startBar, startBeat, endBar, endBeat }: BarsAndBeats, beatsPerBar: number): string {
  const first = startBeat ?? FIRST_BEAT;
  const last = endBeat ?? beatsPerBar;
  if (first === FIRST_BEAT && last === beatsPerBar) return inWords({ startBar, endBar });
  if (startBar !== endBar) return `beat ${first} of bar ${startBar} to beat ${last} of bar ${endBar}`;
  return first === last ? `beat ${first} of bar ${startBar}` : `beats ${first} to ${last} of bar ${startBar}`;
}

const capitalised = (words: string) => `${words[0].toUpperCase()}${words.slice(1)}`;

const notIfOff = (on: boolean) => (on ? "" : "not ");

type PlanPart = Partial<Omit<ViewPlan, "done">> & { done: string[] };

const NOTHING_TO_DO: PlanPart = { done: [] };

const EMPTY_PLAN: ViewPlan = {
  showTrack: null,
  gridTicks: null,
  range: null,
  selection: null,
  selectionToTell: null,
  othersShown: null,
  recordInput: null,
  keySnap: null,
  metronome: null,
  countIn: null,
  recordSnap: null,
  clipsShown: null,
  soundMenus: null,
  click: null,
  trackHeads: null,
  theme: null,
  colours: null,
  toolbarHidden: null,
  strip: null,
  paneWidths: null,
  songMapHeight: null,
  layout: null,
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

const trackNames = (whole: ProjectView) => whole.tracks.map((track) => quotedName(track.name)).join(", ");

function namedTrack(whole: ProjectView, name: string): TrackView {
  const track = whole.tracks.find((each) => each.name === name);
  if (!track) {
    throw new Error(`nothing was changed: there is no track named ${quotedName(name)}. The tracks are: ${trackNames(whole)}.`);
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

interface ShownTrackPlan {
  onTrack: TrackView | null;
  part: PlanPart;
}

const trackInEditorAfter = (track: TrackName | LeftAsItIs, whole: ProjectView, showing: number | null): TrackView | null =>
  track === null ? (whole.tracks.find((each) => each.id === showing) ?? null) : namedTrack(whole, track);

function shownTrackPart(change: ViewToPlan, whole: ProjectView, showing: number | null): ShownTrackPlan {
  const onTrack = trackInEditorAfter(change.track, whole, showing);
  if (change.track === null || onTrack === null) return { onTrack, part: NOTHING_TO_DO };
  const done = [`The editor shows the track ${quotedName(onTrack.name)}`];
  if (onTrack.id === showing) return { onTrack, part: { done } };
  if (change.select !== null) return { onTrack, part: { showTrack: onTrack.id, done } };
  return {
    onTrack,
    part: {
      showTrack: onTrack.id,
      selection: NOTHING_SELECTED,
      done: [...done, "Nothing is selected now (what was selected was the other track's)"],
    },
  };
}

const gridPart = (gridTicks: number | null, gridLabel: (ticks: number) => string): PlanPart =>
  gridTicks === null ? NOTHING_TO_DO : { gridTicks, done: [`The Grid is ${gridLabel(gridTicks)}`] };

const inViewPart = (bars: Bars | null, whole: ProjectView): PlanPart =>
  bars === null ? NOTHING_TO_DO : { range: ticksOfBars(whole, bars), done: [`${capitalised(inWords(bars))} in view`] };

function trackToSelectOn(whole: ProjectView, onTrack: TrackView | null, what: string): TrackView {
  if (onTrack === null) {
    throw new Error(`nothing was changed: no track is showing to select ${what} on. The tracks are: ${trackNames(whole)}.`);
  }
  return onTrack;
}

export const isClipAtBar = (select: ViewChange["select"]): select is ClipAtBar =>
  typeof select === "object" && select !== null && "clipAtBar" in select;

export function whereTheClipIs(change: ViewChange, whole: ProjectView, showing: TrackId | null, { clipAtBar }: ClipAtBar): ClipToFind {
  const onTrack = trackToSelectOn(whole, trackInEditorAfter(change.track, whole, showing), "a clip");
  const { startTick } = ticksOfBars(whole, { startBar: clipAtBar, endBar: clipAtBar });
  return { trackId: onTrack.id, tick: startTick };
}

export const isBars = (select: ViewChangeSelecting<object>["select"]): select is PitchesInBars =>
  typeof select === "object" && select !== null && "startBar" in select;

function refuseBarsOutside(whole: ProjectView, bars: Bars): void {
  ticksOfBars(whole, bars);
}

const refuseBarsToShowOutside = (whole: ProjectView, toShow: Bars | null) => toShow === null || refuseBarsOutside(whole, toShow);

export function trackToFindNotesOn(change: Pick<ViewChange, "track" | "bars">, whole: ProjectView, showing: TrackId | null): TrackId {
  const onTrack = trackInEditorAfter(change.track, whole, showing);
  refuseBarsToShowOutside(whole, change.bars);
  return trackToSelectOn(whole, onTrack, "notes").id;
}

export function trackToSelectBarsOn(change: Pick<ViewChange, "track" | "bars">, whole: ProjectView, showing: TrackId | null, bars: Bars): TrackId {
  const trackId = trackToFindNotesOn(change, whole, showing);
  refuseBarsOutside(whole, bars);
  return trackId;
}

export const isNamedNotes = (select: ViewChange["select"]): select is NamedNotes =>
  typeof select === "object" && select !== null && "namedNotes" in select;

function clipInWords(track: TrackView, clip: ClipId, ticksPerBar: number): string {
  const view = track.clips.find((each) => each.id === clip);
  if (!view) throw new Error(`nothing was changed: the clip found there is not one of ${quotedName(track.name)}'s clips. Read the project again.`);
  const bars = { startBar: barOf(view.startTick, { ticksPerBar }), endBar: barOf(view.endTick - 1, { ticksPerBar }) };
  return `${quotedName(view.name)} on ${quotedName(track.name)}, ${inWords(bars)}`;
}

const isChosenClip = (select: ViewToPlan["select"]): select is ChosenClip => typeof select === "object" && select !== null && "clip" in select;

const clipSelectionPart = (whole: ProjectView, onTrack: TrackView, { clip }: ChosenClip): PlanPart => ({
  selection: { clip },
  done: [`The clip ${clipInWords(onTrack, clip, whole.ticksPerBar)}, is selected`],
});

const isFoundByName = (select: ViewToPlan["select"]): select is NotesFoundByName =>
  typeof select === "object" && select !== null && "foundByName" in select;

const notesPicked = (notes: NoteRef[], words: string): PlanPart => ({ selection: { notes }, done: [words] });

interface NotesFound {
  notes: NoteRef[];
  how: SelectHow;
  replacedInWords: string;
}

const namedNotesFound = (onTrack: TrackView, { foundByName, how }: NotesFoundByName): NotesFound => ({
  notes: foundByName,
  how,
  replacedInWords: `${foundByName.length} note(s) selected on ${quotedName(onTrack.name)}`,
});

const pitchesNamed = (pitches: string) =>
  pitches
    .split(",")
    .map((name) => name.trim())
    .filter((name) => name !== "");

function notesInWords(count: number, pitches: string): string {
  const named = pitchesNamed(pitches);
  return named.length === 0 ? `${count} note(s)` : `${count} note(s) of ${named.join(", ")}`;
}

function notesFoundInBars(whole: ProjectView, onTrack: TrackView, { bars, notes: there }: FoundNotes): NotesFound {
  const where = spanInWords(bars, whole.timeSignature.numerator);
  if (there.length === 0) {
    throw new Error(`nothing was changed: no notes start in ${where} of the track ${quotedName(onTrack.name)}, so there is nothing to select there.`);
  }
  return { notes: there, how: bars.how, replacedInWords: `${notesInWords(there.length, bars.pitches)} selected in ${where} of ${quotedName(onTrack.name)}` };
}

type OnScreenNow = Pick<OnScreen, "showing" | "selected">;

type Changing = Exclude<SelectHow, "replace">;

const CHANGED_WORDS: Record<Changing, string> = { add: "added to", remove: "taken out of" };

const NOTHING_TO_TAKE_OUT = (track: string) => `none of those notes is selected on ${track}, so there is nothing to take out`;

const ALL_SELECTED_ALREADY = (track: string) => `Every one of those notes was selected already on ${track}, so the selection is as it was`;

const isIn = (notes: readonly NoteRef[], note: NoteRef) => notes.some((each) => sameNote(each, note));

function selectionAfter(how: Changing, selected: readonly NoteRef[], found: readonly NoteRef[]): NoteRef[] {
  if (how === "add") return [...selected, ...found.filter((note) => !isIn(selected, note))];
  return selected.filter((note) => !isIn(found, note));
}

const selectedNotes = (selected: Selected): NoteRef[] => ("notes" in selected ? selected.notes : []);

function refuseAnotherTrack(whole: ProjectView, onTrack: TrackView, showing: TrackId | null): void {
  if (onTrack.id === showing) return;
  const shown = whole.tracks.find((each) => each.id === showing);
  const showingWords = shown === undefined ? ", and no track is showing" : `, ${quotedName(shown.name)}`;
  throw new Error(
    `nothing was changed: a selection is of one track, so notes are added to it or taken out of it only on the track showing${showingWords}. ` +
      `To select notes on ${quotedName(onTrack.name)}, select them with select_how "${REPLACE}".`,
  );
}

function changedSelectionPart(whole: ProjectView, onTrack: TrackView, how: Changing, found: readonly NoteRef[], { showing, selected }: OnScreenNow): PlanPart {
  refuseAnotherTrack(whole, onTrack, showing);
  const before = selectedNotes(selected);
  const after = selectionAfter(how, before, found);
  const changed = Math.abs(after.length - before.length);
  const track = quotedName(onTrack.name);
  if (changed === 0 && how === "remove") throw new Error(`nothing was changed: ${NOTHING_TO_TAKE_OUT(track)}.`);
  const words = changed === 0 ? ALL_SELECTED_ALREADY(track) : `${changed} note(s) ${CHANGED_WORDS[how]} the selection on ${track}`;
  return { selection: { notes: after }, selectionToTell: after, done: [words] };
}

function notesFoundPart(whole: ProjectView, onTrack: TrackView, { notes, how, replacedInWords }: NotesFound, onScreen: OnScreenNow): PlanPart {
  if (how === REPLACE) return notesPicked(notes, replacedInWords);
  return changedSelectionPart(whole, onTrack, how, notes, onScreen);
}

function selectionPart(select: ViewToPlan["select"], whole: ProjectView, onTrack: TrackView | null, onScreen: OnScreenNow): PlanPart {
  if (select === null) return NOTHING_TO_DO;
  if (select === "none") return { selection: NOTHING_SELECTED, done: ["Nothing is selected"] };
  if (isChosenClip(select)) return clipSelectionPart(whole, trackToSelectOn(whole, onTrack, "a clip"), select);
  const onNotesTrack = trackToSelectOn(whole, onTrack, "notes");
  const found = isFoundByName(select) ? namedNotesFound(onNotesTrack, select) : notesFoundInBars(whole, onNotesTrack, select);
  return notesFoundPart(whole, onNotesTrack, found, onScreen);
}

const behindAllPart = (behindAll: boolean | null): PlanPart =>
  behindAll === null
    ? NOTHING_TO_DO
    : {
        othersShown: behindAll,
        done: [behindAll ? "Other tracks' notes are drawn behind the track showing" : "No track's notes are drawn behind another's"],
      };

const RECORD_INPUT_WORDS: Record<RecordInput, string> = {
  keys: `${TOOLBAR_KEYS.record} records the MIDI keyboard on an instrument or drum track`,
  voice: `${TOOLBAR_KEYS.record} records the microphone: a hum on an instrument track, a beatbox on a drum track`,
};

const recordInputPart = (recordInput: RecordInput | null): PlanPart =>
  recordInput === null ? NOTHING_TO_DO : { recordInput, done: [RECORD_INPUT_WORDS[recordInput]] };

type ProjectSwitch = "keySnap" | "metronome" | "countIn" | "recordSnap" | "clipsShown" | "soundMenus";

const PROJECT_SWITCH_WORDS: Record<ProjectSwitch, { whenOn: string; whenOff: string }> = {
  keySnap: {
    whenOn: "A hum's notes snap to the nearest note in the project's key",
    whenOff: "A hum's notes round to the nearest semitone, not to the key",
  },
  metronome: { whenOn: "The metronome is on: it clicks while playing or recording", whenOff: "The metronome is off" },
  countIn: { whenOn: "The count-in is on: R from stopped counts in one bar first", whenOff: "The count-in is off: R from stopped records at once" },
  recordSnap: {
    whenOn: "Snap is on: each pass recorded lands its notes' starts on the Grid step, keeping their lengths",
    whenOff: "Snap is off: a recording keeps its timing as played",
  },
  clipsShown: { whenOn: "The song map shows above the piano roll: every track's clips across the whole song, the cycle and the playhead", whenOff: "The song map is hidden" },
  soundMenus: {
    whenOn: "Each track picks its sound from a menu, with Open plugin under it",
    whenOff: "Each plugin track shows a button with its plugin's name that opens it, and Change under it",
  },
};

const projectSwitchPart = (name: ProjectSwitch, on: boolean | null): PlanPart =>
  on === null ? NOTHING_TO_DO : { [name]: on, done: [on ? PROJECT_SWITCH_WORDS[name].whenOn : PROJECT_SWITCH_WORDS[name].whenOff] };

function clickPart({ clickVolume, clickPitch, clickLength }: ViewToPlan): PlanPart {
  const click: ClickAsked = { volume: clickVolume, semitones: clickPitch, lengthMs: clickLength };
  const told = clickAskedInWords(click);
  return told === null ? NOTHING_TO_DO : { click, done: [told] };
}

function trackHeadsPart({ panKnobs, behindSwitches }: ViewToPlan): PlanPart {
  const trackHeads: TrackHeadsAsked = { pan: panKnobs, notesBehind: behindSwitches };
  const told = trackHeadsAskedInWords(trackHeads);
  return told === null ? NOTHING_TO_DO : { trackHeads, done: [told] };
}

function themePart({ theme }: ViewToPlan): PlanPart {
  return theme === null ? NOTHING_TO_DO : { theme, done: [themeAskedInWords(theme)] };
}

function coloursPart({ colours }: ViewToPlan): PlanPart {
  return colours === null ? NOTHING_TO_DO : { colours, done: [coloursChangedInWords(colours)] };
}

const LAYOUT_PARTS = "the toolbar, the track heads, the song map and its height, the sound menus, the notes behind and the widths of the track list and the chat";

const LAYOUT_ACTION_WORDS: Record<LayoutAsked["action"], (name: string) => string> = {
  apply: (name) => `The layout ${name} is applied: ${LAYOUT_PARTS} are as it keeps them, saved with the project and not an undo step`,
  save: (name) => `The layout in the window, after the rest of this change, is saved as ${name} in View ▸ Layouts, kept for SAW as a whole`,
  update: (name) => `The saved layout ${name} now keeps the layout in the window, after the rest of this change, kept for SAW as a whole`,
  delete: (name) => `The saved layout ${name} is deleted from View ▸ Layouts; projects keep the layout they have`,
};

function layoutPart({ layout, layoutAction }: ViewToPlan): PlanPart {
  if (layout === null) return NOTHING_TO_DO;
  const action = layoutAction ?? "apply";
  return { layout: { name: layout, action }, done: [LAYOUT_ACTION_WORDS[action](quotedName(layout))] };
}

function toolbarPart({ toolbarHidden }: ViewToPlan): PlanPart {
  return toolbarHidden === null ? NOTHING_TO_DO : { toolbarHidden, done: [toolbarHiddenInWords(toolbarHidden)] };
}

function stripPart({ strip }: ViewToPlan): PlanPart {
  return strip === null ? NOTHING_TO_DO : { strip, done: [stripInWords(strip)] };
}

function paneWidthsPart({ trackListWidth, chatWidth }: ViewToPlan): PlanPart {
  const paneWidths: PaneWidthsAsked = { trackList: trackListWidth, chat: chatWidth };
  const told = paneWidthsAskedInWords(paneWidths);
  return told === null ? NOTHING_TO_DO : { paneWidths, done: [told] };
}

function songMapHeightPart({ songMapHeight }: ViewToPlan): PlanPart {
  return songMapHeight === null ? NOTHING_TO_DO : { songMapHeight, done: [songMapHeightInWords(songMapHeight)] };
}

type BehindSwitch = "shownOnOthers" | "showsOthers";

const SWITCH_WORDS: Record<BehindSwitch, (name: string, on: boolean) => string> = {
  shownOnOthers: (name, on) => `${quotedName(name)}: its notes are ${notIfOff(on)}drawn behind the other tracks`,
  showsOthers: (name, on) => `${quotedName(name)}: the other tracks' notes are ${notIfOff(on)}drawn behind it`,
};

const switchPart = (track: TrackView, type: BehindSwitch, on: boolean | null): PlanPart =>
  on === null
    ? NOTHING_TO_DO
    : { settings: [{ trackId: track.id, setting: { type, on } }], done: [SWITCH_WORDS[type](track.name, on)] };

function trackSwitchParts({ behindTrack, onOthers, othersHere }: ViewToPlan, whole: ProjectView): PlanPart[] {
  const switchAsked = onOthers !== null || othersHere !== null;
  if (behindTrack !== null && !switchAsked) {
    throw new Error(`nothing was changed: say what to set for ${quotedName(behindTrack)}: on_others, others_here, or both.`);
  }
  if (!switchAsked) return [];
  if (behindTrack === null) {
    throw new Error("nothing was changed: on_others and others_here are a track's switches: name the track they are for.");
  }
  const track = namedTrack(whole, behindTrack);
  return [switchPart(track, "shownOnOthers", onOthers), switchPart(track, "showsOthers", othersHere)];
}

export function planView(
  change: ViewToPlan,
  whole: ProjectView,
  showing: TrackId | null,
  selected: Selected,
  gridLabel: (ticks: Tick) => string,
): ViewPlan {
  const { onTrack, part: shown } = shownTrackPart(change, whole, showing);
  const plan = joined([
    layoutPart(change),
    shown,
    gridPart(change.gridTicks, gridLabel),
    inViewPart(change.bars, whole),
    selectionPart(change.select, whole, onTrack, { showing, selected }),
    behindAllPart(change.behindAll),
    ...trackSwitchParts(change, whole),
    recordInputPart(change.recordInput),
    projectSwitchPart("keySnap", change.keySnap),
    projectSwitchPart("metronome", change.metronome),
    projectSwitchPart("countIn", change.countIn),
    projectSwitchPart("recordSnap", change.recordSnap),
    projectSwitchPart("clipsShown", change.clipsShown),
    projectSwitchPart("soundMenus", change.soundMenus),
    clickPart(change),
    trackHeadsPart(change),
    themePart(change),
    coloursPart(change),
    toolbarPart(change),
    stripPart(change),
    paneWidthsPart(change),
    songMapHeightPart(change),
  ]);
  if (plan.done.length === 0) throw new Error("nothing was changed: nothing was asked for.");
  return plan;
}
