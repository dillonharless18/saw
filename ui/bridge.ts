import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** What the UI needs to draw the piano roll (mirrors the Rust `ProjectView`). */
export interface ProjectView {
  tempoBpm: number;
  /** The meter, chosen when the project was made. */
  timeSignature: TimeSignature;
  ticksPerBeat: number;
  ticksPerBar: number;
  /** The project's length, in bars and as the tick it ends at. */
  lengthBars: number;
  lengthTicks: number;
  loopRange: { startTick: number; endTick: number };
  /** The key the project is in, or null for none. */
  key: KeyView | null;
  /** Every track, in order. */
  tracks: TrackView[];
  /** Whether any track's notes are drawn behind another's at all. */
  othersShown: boolean;
  /** Where a track's volume rests: the position at which it plays as written. */
  restVolume: number;
  /** Every sound a track can have, in the order to offer them. */
  sounds: SoundView[];
  /** The drum kit's pads, lowest pitch first: the rows of a drum track, from the bottom. */
  pads: PadView[];
  /** The first track (the one shown until another is chosen), or null if the project has none. */
  trackId: number | null;
  /** Every track's notes. */
  notes: NoteView[];
  /** The AI edit waiting to be accepted or rejected, if any. */
  proposal: ProposalView | null;
  /**
   * The ids of the steps in effect (made and not undone), oldest first; the
   * last is what the next undo would undo. A step keeps its id, so a card
   * that showed a change can tell whether that change still stands.
   */
  doneSteps: number[];
  /** The id of the step the next redo would bring back, or null. */
  redoStep: number | null;
  /** Whether the project differs from what was last saved (or opened, or made). It follows undo and redo. */
  unsaved: boolean;
}

/** What a track plays its notes with: the word for one of the project's `sounds` ("synth", "bass", "drums" and the rest). */
export type Sound = string;

/** A sound a track can have, as the core lists it. */
export interface SoundView {
  id: Sound;
  /** What it is called, which is also what a new track with it is called. */
  name: string;
  /** Whether its notes are hits on the kit's pads, not pitches. */
  kit: boolean;
  oneNoteAtATime: boolean;
  /** The rows an empty track with this sound shows: where the sound sits. */
  lowPitch: number;
  highPitch: number;
}

/** A pad of the drum kit: the pitch its hits are written as, and what it is called. */
export interface PadView {
  pitch: number;
  name: string;
}

/** A track as it is listed: its name, its sound, and how it is heard and shown. */
export interface TrackView {
  id: number;
  name: string;
  /** What its notes are played with. On a drum track a note is a hit on the pad its pitch stands for. */
  sound: Sound;
  /** Silent, whatever else. */
  muted: boolean;
  /** Heard alone: while any track is soloed, those that are not are silent. */
  soloed: boolean;
  /** The fader's position, 0 (silent) to 1; it rests at the project's `restVolume`. */
  volume: number;
  /** Whether its notes are drawn behind the other tracks. */
  shownOnOthers: boolean;
  /** Whether the other tracks' notes are drawn behind it. */
  showsOthers: boolean;
}

/** A setting of a track that is saved with the project but is not an undo step. */
export type TrackSetting =
  | { type: "muted"; on: boolean }
  | { type: "soloed"; on: boolean }
  | { type: "volume"; volume: number }
  | { type: "shownOnOthers"; on: boolean }
  | { type: "showsOthers"; on: boolean };

/** A key as the core describes it. */
export interface KeyView {
  /** Its root: 0 is C, 11 is B. */
  root: number;
  /** Its scale's id, one of those `scales` lists. */
  scale: string;
  /** The notes in the key whatever their octave, 0 (C) to 11 (B): what the roll marks. Worked out by the core. */
  pitchClasses: number[];
}

/** A scale a project can be in: its id for commands, its name for people. */
export interface ScaleInfo {
  id: string;
  name: string;
}

/** Settings for `setProject`; null leaves one as it is. The loop is whole bars from 1, both ends or neither. */
export interface ProjectSettings {
  lengthBars: number | null;
  loopStartBar: number | null;
  loopEndBar: number | null;
  tempoBpm: number | null;
  /** The key to put the project in (a root, 0 for C to 11 for B, and a scale's id), or null to leave it. */
  key: { root: number; scale: string } | null;
  /** True to put the project in no key. Not together with `key`. */
  clearKey: boolean;
}

/**
 * A change to the tracks, as Claude asks for one: a track by its name, a
 * sound by its word. Adding with no name names the track for its sound.
 */
export type TrackChange =
  | { type: "add"; name: string | null; sound: Sound }
  /** A copy of `track`, notes and all, straight after it; with no name it is named after the original. */
  | { type: "duplicate"; track: string; name: string | null }
  | { type: "rename"; track: string; name: string }
  | { type: "delete"; track: string }
  | { type: "setSound"; track: string; sound: Sound };

/** What `setProject` and `changeTrack` resolve to. */
export interface SettingsResult {
  /** For the model: what changed. */
  summary: string;
  /** For the user: each setting that changed, as "before → after". */
  changes: string[];
  /** The undo step the change made (see `undoStep`). */
  step: number;
  project: ProjectView;
}

export interface StepUndoResult extends EditResult {
  /** False, and nothing changed, if that step was no longer the latest. */
  undone: boolean;
}

/** A project that was just saved or opened, and its name. */
export interface NamedProject {
  project: ProjectView;
  name: string;
}

export type ChatSaved = "written" | "waitingForFirstSave";

/**
 * One entry of a conversation as it is saved with the project (mirrors the
 * Rust `ChatEntry`): what was said and the cards it carried, as they stood.
 */
export interface SavedChatEntry {
  /** A notice is the app speaking. */
  from: "user" | "claude" | "notice";
  text: string;
  /** How the proposal this entry produced ended, if it produced one. */
  proposal?: PastProposal;
  /** The changes to the project's settings this entry made. */
  settings?: PastSettingsChange[];
}

/** A proposal still open when the chat was saved counts as discarded: it is not saved with the project. */
export type PastProposal =
  | { outcome: "accepted"; variation: string | null; added: number }
  | { outcome: "discarded" };

export interface PastSettingsChange {
  /** Each setting that changed, as "before → after". */
  changes: string[];
  undone: boolean;
}

export interface TimeSignature {
  numerator: number;
  denominator: number;
}

/** A note a proposal would add; it has no identity until accepted. */
export interface ProposedNote {
  pitch: number;
  startTick: number;
  durationTicks: number;
  velocity: number;
}

/** A variation as its tab shows it: its label and how many notes it changes, over every track it changes. */
export interface VariationView {
  label: string;
  added: number;
  removed: number;
}

/** What a proposal would do to one track: within `range`, the notes `removed` go and `added` come. */
export interface ProposalPart {
  trackId: number;
  range: { startTick: number; endTick: number };
  removed: NoteRef[];
  added: ProposedNote[];
}

/**
 * A pending proposal (mirrors the Rust `ProposalView`). It holds one or more
 * variations; `parts` are those of the selected one.
 */
export interface ProposalView {
  /** Distinct for every proposal in a session. */
  id: number;
  variations: VariationView[];
  /** Index into `variations`: the one shown, heard and applied on accept. */
  selected: number;
  /** What it would do to each track it changes. Never empty, and no track twice. */
  parts: ProposalPart[];
  /** Which side is playing: the original notes (A) or the proposal (B). */
  hearing: Hearing;
}

export type Hearing = "original" | "proposal";

export interface AcceptResult extends EditResult {
  accepted: boolean;
  /** The label of the variation that was applied, when the proposal offered a choice. */
  variation: string | null;
}

/**
 * A request to write notes: replace the notes on `track` that start in bars
 * `startBar` to `endBar` with `notes` (text, one per line).
 */
export interface NotesWrite {
  track: string;
  startBar: number;
  endBar: number;
  notes: string;
  /** A label, when this is one of several alternatives; otherwise the write is a proposal on its own. */
  variation?: string | null;
  /**
   * The proposal the write should join, if it is still open and of the same
   * kind (a plain write joins a plain proposal as its part for the track; a
   * labelled one joins a set of variations).
   */
  into?: number | null;
}

/**
 * A request to copy bars: the notes that start in bars `fromStartBar` to
 * `fromEndBar` are put again from `toStartBar` on, `times` times in a row,
 * in place of what starts there. On `track`, or with null on every track.
 */
export interface BarsCopy {
  track: string | null;
  fromStartBar: number;
  fromEndBar: number;
  toStartBar: number;
  times: number;
  /** A label, when the copy belongs to one of several alternatives. */
  variation: string | null;
  /** The proposal the copy should join, if it is still open: what it proposes can then be copied too. */
  into: number | null;
}

/**
 * A change to how a track is heard, as Claude asks for one: the track by
 * name, and any of its mute, solo and volume (null for one left as it is).
 * The volume is a percentage of the fader: 100 is its top.
 */
export interface MixChange {
  track: string;
  muted: boolean | null;
  soloed: boolean | null;
  volumePercent: number | null;
}

/** One change made to each of a set of notes (mirrors the core's `Transform`). */
export type NoteTransform =
  | { type: "transpose"; semitones: number }
  /** Starts go to the nearest multiple of `stepTicks`. */
  | { type: "quantise"; stepTicks: number }
  | { type: "setVelocity"; velocity: number }
  /** Each note `percent` per cent as hard as it is now. */
  | { type: "scaleVelocity"; percent: number }
  /** Every start `ticks` later, or with a negative number earlier. Lengths are kept. */
  | { type: "move"; ticks: number }
  /** Every note `ticks` long. */
  | { type: "setLength"; ticks: number }
  /** Each note `percent` per cent as long as it is now, never shorter than one tick. */
  | { type: "scaleLength"; percent: number }
  /** Every note `ticks` longer, or with a negative number shorter. */
  | { type: "changeLength"; ticks: number }
  | { type: "shiftPad"; pads: number };

/**
 * A request to transform notes that exist: either `notes` (a selection), or
 * the notes on `track` that start in bars `startBar` to `endBar`; the other
 * is null.
 */
export interface NotesTransform {
  notes: NoteRef[] | null;
  track: string | null;
  startBar: number | null;
  endBar: number | null;
  transform: NoteTransform;
}

/**
 * What a tool of Claude's that answers with the project resolves to: a
 * summary for the model, and the project now (carrying the proposal, for
 * `writeNotes`, `copyBars` and `transformNotes`).
 */
export interface WriteResult {
  summary: string;
  project: ProjectView;
}

/** Addresses one note in the project (mirrors the Rust `NoteRef`). */
export interface NoteRef {
  clipId: number;
  noteId: number;
}

export const sameNote = (a: NoteRef, b: NoteRef) => a.clipId === b.clipId && a.noteId === b.noteId;

export const noteKey = (r: NoteRef) => `${r.clipId}:${r.noteId}`;

export const noteKeys = (refs: readonly NoteRef[]) => new Set(refs.map(noteKey));

export interface NoteView extends NoteRef {
  /** The track the note is on. */
  trackId: number;
  pitch: number;
  startTick: number;
  durationTicks: number;
  velocity: number;
}

/** An item of the File menu in the menu bar. */
export type FileMenuItem = "new" | "open" | "save" | "saveAs";

/** An edit, applied by the Rust core (mirrors `saw_core::Command`). Times are in ticks. */
export type EditCommand =
  | { type: "addNote"; trackId: number; pitch: number; startTick: number; durationTicks: number; velocity: number }
  | { type: "moveNotes"; notes: NoteRef[]; deltaTicks: number; deltaPitch: number }
  | { type: "resizeNotes"; notes: NoteRef[]; deltaTicks: number }
  | { type: "deleteNotes"; notes: NoteRef[] }
  /** Move each note's start to the nearest multiple of `stepTicks`, or the other side if that is outside its clip or the project; lengths are kept. */
  | { type: "quantiseNotes"; notes: NoteRef[]; stepTicks: number }
  /** Give each listed note the velocity beside it (1 to 127), as one step. */
  | { type: "setVelocities"; notes: (NoteRef & { velocity: number })[] }
  | { type: "setLength"; bars: number }
  /** Loop the ticks from `startTick` up to `endTick`; refused if empty or outside the project. */
  | { type: "setLoop"; startTick: number; endTick: number }
  /** Put the project in a key (a root, 0 for C to 11 for B, and a scale's id), or with null in none. No note changes. */
  | { type: "setKey"; key: { root: number; scale: string } | null }
  /** Call a track `name`: something, and not another track's name. */
  | { type: "renameTrack"; trackId: number; name: string }
  /** Play a track's notes with `sound`. Refused, to or from the drum kit, while the track has notes. */
  | { type: "setTrackSound"; trackId: number; sound: Sound }
  /** Take a track away, with its notes. Not the last one. Undo brings it back as it was. */
  | { type: "removeTrack"; trackId: number }
  /** Play at `bpm` beats a minute (20 to 300); notes keep their bars and beats. */
  | { type: "setTempo"; bpm: number };

/** The project after an edit, and the notes the edit created or changed. */
export interface EditResult {
  project: ProjectView;
  notes: NoteRef[];
}

/** The UI's view of the engine. Audio itself never passes through here. */
export interface Bridge {
  toggle(): Promise<void>;
  /** Move the playhead to `tick`: playback carries on, or will start, from there. */
  seek(tick: number): Promise<void>;
  /** Play the drum kit's pad whose hits are written as `pitch`, by itself and at once. Changes nothing. */
  auditionPad(pitch: number): Promise<void>;
  getProject(): Promise<ProjectView>;
  /**
   * Replace the open project with a new, empty one in `meter`. The undo
   * history and any proposal go with the old project; playback stops.
   */
  newProject(meter: TimeSignature): Promise<ProjectView>;
  /** Replace the open project with the demo loop, likewise. */
  newFromDemo(): Promise<ProjectView>;
  /** The open project's name (its folder's, without ".saw"), or null if it has never been saved. */
  projectName(): Promise<string | null>;
  /**
   * Save the open project: where it already lives, or, if it has no place
   * yet or `saveAs` is set, where the user says in a save panel. Resolves to
   * the project (with nothing unsaved, unless it was edited meanwhile) and
   * its name, or null if the user cancelled. Rejects with a message for the
   * user if the save failed.
   */
  saveProject(saveAs: boolean): Promise<NamedProject | null>;
  /**
   * Ask the user for a saved project and open it in place of the open one,
   * as `newProject` replaces it. Resolves to null if the user cancelled.
   * Rejects with a message for the user if it could not be opened, and then
   * the open project is untouched.
   */
  openProject(): Promise<NamedProject | null>;
  /**
   * The conversation saved with the open project, oldest first; empty if
   * there is none. Rejects with a message for the user if it cannot be read.
   */
  loadChat(): Promise<SavedChatEntry[]>;
  /** Save the conversation with the open project, replacing the one saved before. */
  saveChat(entries: SavedChatEntry[]): Promise<ChatSaved>;
  /** Why the project that was open last was not reopened at launch, if it was not. Given once. */
  launchNotice(): Promise<string | null>;
  /** Show `title` in the window's title bar. */
  setWindowTitle(title: string): Promise<void>;
  /** Quit the app at once, whatever is unsaved. */
  quit(): Promise<void>;
  /**
   * Subscribe to the app being asked to quit (window closed, Quit chosen)
   * while the core has unsaved changes: the app stays open, and it is for
   * the listener to ask the user and call `quit`. Returns an unsubscribe function.
   */
  onQuitRequested(callback: () => void): () => void;
  /**
   * Hear which item of the File menu (in the menu bar) was chosen. The app
   * does the work, exactly as for the item's shortcut. Returns an unsubscribe function.
   */
  onFileMenu(callback: (item: FileMenuItem) => void): () => void;
  /** Every scale a project can be in, in the order to offer them. The core's table: the UI keeps none of its own. */
  scales(): Promise<ScaleInfo[]>;
  /**
   * Give a track a setting of how it is heard or shown. It takes effect at
   * once and is saved with the project, but it is not an undo step.
   */
  setTrackSetting(trackId: number, setting: TrackSetting): Promise<ProjectView>;
  /** Set whether any track's notes are drawn behind another's. Saved; not an undo step. */
  setOthersShown(shown: boolean): Promise<ProjectView>;
  /** Add a track that plays `sound`, named after the ones there are ("Synth 2", "Drums"), as one undo step. It is last in `project.tracks`. */
  addTrack(sound: Sound): Promise<EditResult>;
  /**
   * Copy a track, notes and all, as a new track straight after it in
   * `project.tracks`, named after the original ("Bass copy"), as one undo step.
   */
  duplicateTrack(trackId: number): Promise<EditResult>;
  /** Apply an edit in the core; the engine hears it from its next audio block. */
  applyCommand(command: EditCommand): Promise<EditResult>;
  /** Apply several edits as one: one undo step, and if any is refused none is made. */
  applyCommands(commands: EditCommand[]): Promise<EditResult>;
  /** Undo the latest edit; `notes` are the ones it brought back or changed. A no-op with nothing to undo. */
  undo(): Promise<EditResult>;
  /** Redo the edit undone last. A no-op with nothing to redo. */
  redo(): Promise<EditResult>;
  /** Undo step `step`, if it is still the latest one. */
  undoStep(step: number): Promise<StepUndoResult>;
  /**
   * Change the length, loop and tempo together, at once, as one undo step.
   * Rejects with a message the model can act on, and then nothing changed.
   */
  setProject(settings: ProjectSettings): Promise<SettingsResult>;
  /**
   * Add, rename or delete a track, or change what one plays, for Claude: at
   * once, as one undo step. Rejects with the core's reason, in words for Claude.
   */
  changeTrack(change: TrackChange): Promise<SettingsResult>;
  /**
   * The notes that start in bars `startBar` to `endBar` (counted from 1), as
   * the text a model reads. Rejects with a readable message on a bad range.
   */
  readRegion(startBar: number, endBar: number): Promise<string>;
  /**
   * The project facts, the selected notes and the tracks as text, sent with
   * each chat question. `showing` is the id of the track in the editor, so
   * that Claude is told which one the user is looking at; null if none is.
   */
  chatContext(selection: NoteRef[], showing: number | null): Promise<string>;
  /**
   * Propose what `write` asks for. Nothing changes until the proposal is
   * accepted. Rejects with a message the model can act on.
   */
  writeNotes(write: NotesWrite): Promise<WriteResult>;
  /**
   * Set a track's mute, solo and volume, for Claude: at once, saved with
   * the project, not an undo step. Resolves to a summary for Claude and the
   * project now. Rejects with the core's reason, in words for Claude.
   */
  mixTrack(change: MixChange): Promise<WriteResult>;
  /**
   * Propose copying bars to another place, for Claude: what Duplicate and
   * copy and paste are by hand. Nothing changes until the proposal is
   * accepted. Rejects with the core's reason, in words for Claude.
   */
  copyBars(copy: BarsCopy): Promise<WriteResult>;
  /**
   * Propose a transform of notes that exist. Like `writeNotes` it changes
   * nothing: it opens a proposal, in place of one that is open. Rejects with
   * a message for the model when it cannot be made.
   */
  transformNotes(request: NotesTransform): Promise<WriteResult>;
  /**
   * Apply the open proposal as one undo step, if it is still proposal `id`;
   * `notes` are the ones it added. `accepted` is false, and nothing changed,
   * if that proposal is no longer the open one.
   */
  acceptProposal(id: number): Promise<AcceptResult>;
  /** Drop the open proposal; the project is untouched. */
  rejectProposal(): Promise<ProjectView>;
  /**
   * Choose which variation of proposal `id` is shown, heard and applied on
   * accept (from 0). Changes nothing if that proposal is no longer open.
   */
  selectVariation(id: number, index: number): Promise<ProjectView>;
  /** Choose which side of the open proposal plays. Changes nothing else. */
  hear(side: Hearing): Promise<ProjectView>;
  /** The API key stored in the macOS Keychain, or null if none is saved. */
  getApiKey(): Promise<string | null>;
  setApiKey(key: string): Promise<void>;
  /** Subscribe to playhead positions in ticks; returns an unsubscribe function. */
  onPlayhead(callback: (tick: number) => void): () => void;
  onTransport(callback: (transport: TransportView) => void): () => void;
}

export interface TransportView {
  playing: boolean;
}

/** The real bridge: it talks to the Rust engine over Tauri IPC. */
export const tauriBridge: Bridge = {
  toggle: () => invoke<void>("toggle_playback"),
  seek: (tick) => invoke<void>("seek", { tick }),
  auditionPad: (pitch) => invoke<void>("audition_pad", { pitch }),
  getProject: () => invoke<ProjectView>("get_project"),
  newProject: (meter) => invoke<ProjectView>("new_project", { timeSignature: meter }),
  newFromDemo: () => invoke<ProjectView>("new_from_demo"),
  projectName: () => invoke<string | null>("project_name"),
  saveProject: (saveAs) => invoke<NamedProject | null>("save_project", { saveAs }),
  openProject: () => invoke<NamedProject | null>("open_saved_project"),
  loadChat: () => invoke<SavedChatEntry[]>("load_chat"),
  saveChat: (entries) => invoke<ChatSaved>("save_chat", { entries }),
  launchNotice: () => invoke<string | null>("launch_notice"),
  setWindowTitle: (title) => invoke<void>("set_window_title", { title }),
  quit: () => invoke<void>("quit"),
  onQuitRequested(callback) {
    const unlisten = listen("quit-requested", () => callback());
    return () => {
      unlisten.then((stop) => stop());
    };
  },
  onFileMenu(callback) {
    const unlisten = listen<FileMenuItem>("file-menu", (event) => callback(event.payload));
    return () => {
      unlisten.then((stop) => stop());
    };
  },
  scales: () => invoke<ScaleInfo[]>("scales"),
  setTrackSetting: (trackId, setting) => invoke<ProjectView>("set_track_setting", { trackId, setting }),
  setOthersShown: (shown) => invoke<ProjectView>("set_others_shown", { shown }),
  addTrack: (sound) => invoke<EditResult>("add_track", { sound }),
  duplicateTrack: (trackId) => invoke<EditResult>("duplicate_track", { trackId }),
  applyCommand: (command) => invoke<EditResult>("apply_command", { command }),
  applyCommands: (commands) => invoke<EditResult>("apply_commands", { commands }),
  undo: () => invoke<EditResult>("undo"),
  redo: () => invoke<EditResult>("redo"),
  undoStep: (step) => invoke<StepUndoResult>("undo_step", { step }),
  setProject: (settings) => invoke<SettingsResult>("set_project", { settings }),
  changeTrack: (change) => invoke<SettingsResult>("change_track", { change }),
  readRegion: (startBar, endBar) => invoke<string>("read_region", { startBar, endBar }),
  chatContext: (selection, showing) => invoke<string>("chat_context", { selection, showing }),
  writeNotes: (write) => invoke<WriteResult>("write_notes", { write }),
  transformNotes: (request) => invoke<WriteResult>("transform_notes", { request }),
  copyBars: (copy) => invoke<WriteResult>("copy_bars", { copy }),
  mixTrack: (change) => invoke<WriteResult>("mix_track", { change }),
  acceptProposal: (id) => invoke<AcceptResult>("accept_proposal", { id }),
  rejectProposal: () => invoke<ProjectView>("reject_proposal"),
  selectVariation: (id, index) => invoke<ProjectView>("select_variation", { id, index }),
  hear: (side) => invoke<ProjectView>("set_hearing", { hearing: side }),
  getApiKey: () => invoke<string | null>("get_api_key"),
  setApiKey: (key) => invoke<void>("set_api_key", { key }),
  onPlayhead(callback) {
    const unlisten = listen<number>("playhead", (event) => callback(event.payload));
    return () => {
      unlisten.then((stop) => stop());
    };
  },
  onTransport(callback) {
    const unlisten = listen<TransportView>("transport", (event) => callback(event.payload));
    return () => {
      unlisten.then((stop) => stop());
    };
  },
};
