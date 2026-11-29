// The one fake in the UI tests: the bridge, faked at the IPC boundary.
// Everything inside the UI runs for real.

import type {
  BarsCopy,
  ChatSaved,
  MixChange,
  AcceptResult,
  Bridge,
  EditCommand,
  EditResult,
  FileMenuItem,
  Hearing,
  NoteRef,
  NotesTransform,
  NoteView,
  NotesWrite,
  NamedProject,
  ProjectSettings,
  ProjectView,
  ProposalPart,
  ProposalView,
  SavedChatEntry,
  SettingsResult,
  TimeSignature,
  PadView,
  Sound,
  SoundView,
  TrackChange,
  TrackSetting,
  TrackView,
  StepUndoResult,
  TransportView,
  VariationView,
  WriteResult,
} from "../bridge";

/** Where a track's volume rests, as in the core: the top of the fader. */
export const REST_VOLUME = 1;

/** The drum kit's pads, as the core lists them: eight pitches in a row from the kick up. */
export const PADS: PadView[] = ["kick", "snare", "clap", "low tom", "mid tom", "high tom", "closed hat", "open hat"].map(
  (name, place) => ({ pitch: 36 + place, name }),
);

/** The sounds, as the core lists them. */
export const SOUNDS: SoundView[] = [
  { id: "synth", name: "Synth", kit: false, oneNoteAtATime: false, lowPitch: 48, highPitch: 71 },
  { id: "bass", name: "Bass", kit: false, oneNoteAtATime: true, lowPitch: 28, highPitch: 51 },
  { id: "sub-bass", name: "Sub bass", kit: false, oneNoteAtATime: false, lowPitch: 28, highPitch: 51 },
  { id: "epiano", name: "Electric piano", kit: false, oneNoteAtATime: false, lowPitch: 48, highPitch: 71 },
  { id: "organ", name: "Organ", kit: false, oneNoteAtATime: false, lowPitch: 48, highPitch: 71 },
  { id: "bell", name: "Bell", kit: false, oneNoteAtATime: false, lowPitch: 48, highPitch: 71 },
  { id: "warm-pad", name: "Warm pad", kit: false, oneNoteAtATime: false, lowPitch: 48, highPitch: 71 },
  { id: "strings", name: "Strings", kit: false, oneNoteAtATime: false, lowPitch: 48, highPitch: 71 },
  { id: "pluck", name: "Pluck", kit: false, oneNoteAtATime: false, lowPitch: 48, highPitch: 71 },
  { id: "lead", name: "Lead", kit: false, oneNoteAtATime: false, lowPitch: 48, highPitch: 71 },
  { id: "brass", name: "Brass", kit: false, oneNoteAtATime: false, lowPitch: 48, highPitch: 71 },
  { id: "flute", name: "Flute", kit: false, oneNoteAtATime: false, lowPitch: 60, highPitch: 83 },
  { id: "alto-sax", name: "Alto sax", kit: false, oneNoteAtATime: false, lowPitch: 53, highPitch: 76 },
  { id: "tenor-sax", name: "Tenor sax", kit: false, oneNoteAtATime: false, lowPitch: 46, highPitch: 69 },
  { id: "baritone-sax", name: "Baritone sax", kit: false, oneNoteAtATime: false, lowPitch: 36, highPitch: 59 },
  { id: "drums", name: "Drums", kit: true, oneNoteAtATime: false, lowPitch: 36, highPitch: 43 },
];

/** A track as the core lists a new one: a synth, heard, at rest, and showing both ways, unless `settings` say otherwise. */
export function track(id: number, name: string, settings: Partial<TrackView> = {}): TrackView {
  return {
    id,
    name,
    sound: "synth",
    muted: false,
    soloed: false,
    volume: REST_VOLUME,
    shownOnOthers: true,
    showsOthers: true,
    ...settings,
  };
}

export const emptyProject: ProjectView = {
  tempoBpm: 120,
  timeSignature: { numerator: 4, denominator: 4 },
  ticksPerBeat: 960,
  ticksPerBar: 3_840,
  lengthBars: 2,
  lengthTicks: 7_680,
  loopRange: { startTick: 0, endTick: 7_680 },
  key: null,
  tracks: [track(1, "Synth")],
  othersShown: true,
  restVolume: REST_VOLUME,
  sounds: SOUNDS,
  pads: PADS,
  trackId: 1,
  notes: [],
  proposal: null,
  doneSteps: [],
  redoStep: null,
  unsaved: false,
};



const NO_LABEL = "";

const isLabelled = (label: string) => label !== NO_LABEL;

const idOfTrackNamed = (project: ProjectView, name: string) => project.tracks.find((t) => t.name === name)?.id;

// As in the core: a plain write is not put among variations, nor a labelled one beside a plain change.
function mixedLabelRefusal(open: ProposalView, label: string): string | null {
  if (!open.variations.some((v) => isLabelled(v.label) !== isLabelled(label))) return null;
  return isLabelled(label)
    ? "nothing was written: the open proposal is a single change with no variations, and this write has a variation label."
    : "nothing was written: the open proposal offers variations, and this write has no variation label.";
}

// Its part for the track goes in place of one already there for that track. (The core keeps what the earlier
// one proposed for other bars; the fake has no bars to tell.)
const withPartFor = (parts: ProposalPart[], part: ProposalPart) => [...parts.filter((each) => each.trackId !== part.trackId), part];

const counted = (label: string, parts: ProposalPart[]): VariationView => ({
  label,
  added: parts.reduce((sum, each) => sum + each.added.length, 0),
  removed: parts.reduce((sum, each) => sum + each.removed.length, 0),
});

const withVariation = (variations: VariationView[], variation: VariationView) =>
  variations.some((v) => v.label === variation.label)
    ? variations.map((v) => (v.label === variation.label ? variation : v))
    : [...variations, variation];

// A new proposal is heard straight away, as in the core.
const newProposal = (id: number, label: string, part: ProposalPart): ProposalView => ({
  id,
  variations: [{ label, added: part.added.length, removed: part.removed.length }],
  selected: 0,
  parts: [part],
  hearing: "proposal",
});

interface TrackLists {
  tracks: TrackView[];
  notes: NoteView[];
}

type TracksChanged = TrackLists & { line: string };

const soundName = (id: Sound) => SOUNDS.find((sound) => sound.id === id)?.name ?? id;

const nextId = (ids: number[]) => Math.max(0, ...ids) + 1;

const named = (name: string) => (t: TrackView) => t.name === name;

// The core's words for a track's notes.
const notesCounted = (count: number) => `${count} ${count === 1 ? "note" : "notes"}`;

const trackChanges: { [T in TrackChange["type"]]: (before: TrackLists, change: Extract<TrackChange, { type: T }>) => TracksChanged } = {
  add: ({ tracks, notes }, change) => {
    const name = change.name ?? soundName(change.sound);
    const added = track(nextId(tracks.map((t) => t.id)), name, { sound: change.sound });
    return { tracks: [...tracks, added], notes, line: `Added the track "${name}" (${soundName(change.sound)})` };
  },
  duplicate: ({ tracks, notes }, change) => {
    const place = tracks.findIndex(named(change.track));
    // As the core: a track that is not there is refused.
    if (place < 0) throw `nothing was changed: there is no track named "${change.track}".`;
    const name = change.name ?? `${change.track} copy`;
    const id = nextId(tracks.map((t) => t.id));
    const clipId = nextId(notes.map((note) => note.clipId));
    const copied = notes.filter((note) => note.trackId === tracks[place].id).map((note) => ({ ...note, trackId: id, clipId }));
    const withIts = copied.length === 0 ? "it has no notes" : `with its ${notesCounted(copied.length)}`;
    return {
      tracks: [...tracks.slice(0, place + 1), { ...tracks[place], id, name }, ...tracks.slice(place + 1)],
      notes: [...notes, ...copied],
      line: `Duplicated the track "${change.track}" as "${name}" (${withIts})`,
    };
  },
  rename: ({ tracks, notes }, change) => ({
    tracks: tracks.map((t) => (named(change.track)(t) ? { ...t, name: change.name } : t)),
    notes,
    line: `Renamed the track "${change.track}" to "${change.name}"`,
  }),
  delete: ({ tracks, notes }, change) => {
    const gone = tracks.find(named(change.track));
    const count = notes.filter((note) => note.trackId === gone?.id).length;
    const withIt = count === 0 ? ", which had no notes" : ` and its ${notesCounted(count)}`;
    return { tracks: tracks.filter((t) => t !== gone), notes, line: `Deleted the track "${change.track}"${withIt}` };
  },
  setSound: ({ tracks, notes }, change) => ({
    tracks: tracks.map((t) => (named(change.track)(t) ? { ...t, sound: change.sound } : t)),
    notes,
    line: `The track "${change.track}" plays ${soundName(change.sound)}`,
  }),
};

function changeTracks(before: TrackLists, change: TrackChange): TracksChanged {
  const applyChange = trackChanges[change.type] as (before: TrackLists, change: TrackChange) => TracksChanged;
  return applyChange(before, change);
}

const tracksCopied = (project: ProjectView, copy: BarsCopy) => (copy.track === null ? project.tracks.map((t) => t.name) : [copy.track]);

const copyWrite = (copy: BarsCopy, track: string, into: number | null): NotesWrite => ({
  track,
  startBar: copy.toStartBar,
  endBar: copy.toStartBar,
  notes: "",
  variation: copy.variation,
  into,
});

/** What `setProject` is asked for when only `changed` is to change: every other setting left alone. */
export const settingsAsked = (changed: Partial<ProjectSettings>): ProjectSettings => ({
  lengthBars: null,
  loopStartBar: null,
  loopEndBar: null,
  tempoBpm: null,
  key: null,
  clearKey: false,
  ...changed,
});

/**
 * A bridge that records calls instead of calling Rust. `respond` plays the
 * core's part for edits and `respondHistory` for undo/redo; by default the
 * project comes back unchanged.
 */
export function createFakeBridge(project: ProjectView = emptyProject) {
  let playing = false;
  // The project as `setProject` has left it, and how many steps it has made.
  let settled = project;
  // The project as `setTrackSetting` and `setOthersShown` have left it.
  let mixed = project;
  let steps = 0;
  const fake = {
    toggleCalls: 0,
    commands: [] as EditCommand[],
    respond: (_command: EditCommand): EditResult => ({ project: mixed, notes: [] }),
    /** How many times the project was fetched. */
    projectCalls: 0,
    undoCalls: 0,
    redoCalls: 0,
    /** Plays the core's part for undo and redo alike. */
    respondHistory: (): EditResult => ({ project: mixed, notes: [] }),
    async toggle() {
      fake.toggleCalls += 1;
      reportPlaying(!playing);
    },
    /** The ticks the playhead was moved to. */
    seekCalls: [] as number[],
    async seek(tick: number) {
      fake.seekCalls.push(tick);
    },
    /** The pitch of each pad that was played by itself. */
    auditions: [] as number[],
    async auditionPad(pitch: number) {
      fake.auditions.push(pitch);
    },
    async getProject() {
      fake.projectCalls += 1;
      return project;
    },
    /** The meters `newProject` was asked for. */
    newProjectCalls: [] as TimeSignature[],
    /** As the core: 4 empty bars at 120 bpm in that meter, nothing done or open. */
    async newProject(meter: TimeSignature): Promise<ProjectView> {
      fake.newProjectCalls.push(meter);
      fake.savedAs = null;
      reportPlaying(false);
      fake.openProposal = null;
      const ticksPerBeat = (960 * 4) / meter.denominator;
      const ticksPerBar = ticksPerBeat * meter.numerator;
      return {
        ...emptyProject,
        timeSignature: meter,
        ticksPerBeat,
        ticksPerBar,
        lengthBars: 4,
        lengthTicks: 4 * ticksPerBar,
        loopRange: { startTick: 0, endTick: 4 * ticksPerBar },
      };
    },
    demoCalls: 0,
    /** What `newFromDemo` opens: a stand-in for the demo loop (110 bpm, one note). */
    demo: {
      ...emptyProject,
      tempoBpm: 110,
      notes: [{ clipId: 1, noteId: 1, trackId: 1, pitch: 57, startTick: 0, durationTicks: 420, velocity: 100 }],
    } as ProjectView,
    async newFromDemo(): Promise<ProjectView> {
      fake.demoCalls += 1;
      fake.savedAs = null;
      reportPlaying(false);
      fake.openProposal = null;
      return fake.demo;
    },
    /** The name the open project is saved under, or null if it never was. */
    savedAs: null as string | null,
    async projectName(): Promise<string | null> {
      return fake.savedAs;
    },
    /** Each call to `saveProject`: whether it was a Save As. */
    saveCalls: [] as boolean[],
    /** The name the user gives in the save panel; null cancels it. */
    nameInSavePanel: "My Song" as string | null,
    /** Set to make saving fail with this message. */
    refuseSave: null as string | null,
    /** The project a save answers with: as it began, with nothing unsaved. */
    afterSave: { ...project, unsaved: false } as ProjectView,
    /** Set to hold every save until it resolves, as a slow disk would. */
    saveGate: null as Promise<void> | null,
    async saveProject(saveAs: boolean): Promise<NamedProject | null> {
      fake.saveCalls.push(saveAs);
      if (fake.saveGate) await fake.saveGate;
      if (saveAs || fake.savedAs === null) {
        // The panel comes first: cancelling it saves nothing.
        if (fake.nameInSavePanel === null) return null;
        if (fake.refuseSave !== null) throw fake.refuseSave;
        fake.savedAs = fake.nameInSavePanel;
      } else if (fake.refuseSave !== null) throw fake.refuseSave;
      return { name: fake.savedAs, project: fake.afterSave };
    },
    /** The conversation saved in each fake project folder, by the project's name. */
    chats: {} as Record<string, SavedChatEntry[]>,
    /** Every conversation `saveChat` was asked to save, in order, whether or not there was a folder for it. */
    chatSaves: [] as SavedChatEntry[][],
    /** Set to make the saved conversation unreadable, with this message. */
    refuseChat: null as string | null,
    async loadChat(): Promise<SavedChatEntry[]> {
      if (fake.refuseChat !== null) throw fake.refuseChat;
      return fake.savedAs === null ? [] : (fake.chats[fake.savedAs] ?? []);
    },
    async saveChat(entries: SavedChatEntry[]): Promise<ChatSaved> {
      fake.chatSaves.push(entries);
      if (fake.savedAs === null) return "waitingForFirstSave";
      fake.chats[fake.savedAs] = entries;
      return "written";
    },
    /** Why the last project was not reopened at launch, if it was not. */
    notReopened: null as string | null,
    async launchNotice(): Promise<string | null> {
      const notice = fake.notReopened;
      fake.notReopened = null;
      return notice;
    },
    /** Every title the window was given, in order. */
    titles: [] as string[],
    async setWindowTitle(title: string) {
      fake.titles.push(title);
    },
    quitCalls: 0,
    async quit() {
      fake.quitCalls += 1;
    },
    /** Plays the user closing the window or choosing Quit while the core has unsaved changes. */
    requestQuit: () => {},
    onQuitRequested(callback: () => void) {
      fake.requestQuit = callback;
      return () => {
        fake.requestQuit = () => {};
      };
    },
    /** Plays the user choosing an item from the File menu in the menu bar. */
    chooseFromFileMenu: (_item: FileMenuItem) => {},
    onFileMenu(callback: (item: FileMenuItem) => void) {
      fake.chooseFromFileMenu = callback;
      return () => {
        fake.chooseFromFileMenu = () => {};
      };
    },
    openCalls: 0,
    /** What the user picks in the open panel; null cancels it. */
    pickedInOpenPanel: null as NamedProject | null,
    /** Set to make the picked project unreadable, with this message. */
    refuseOpen: null as string | null,
    async openProject(): Promise<NamedProject | null> {
      fake.openCalls += 1;
      if (fake.pickedInOpenPanel === null) return null;
      if (fake.refuseOpen !== null) throw fake.refuseOpen;
      fake.savedAs = fake.pickedInOpenPanel.name;
      reportPlaying(false);
      fake.openProposal = null;
      return fake.pickedInOpenPanel;
    },
    /** Three of the core's scales: enough to choose between. */
    async scales() {
      return [
        { id: "major", name: "Major" },
        { id: "minor", name: "Minor" },
        { id: "dorian", name: "Dorian" },
      ];
    },
    /** The track settings `setTrackSetting` was asked for, with their track. */
    trackSettingCalls: [] as { trackId: number; setting: TrackSetting }[],
    /** Set to make `setTrackSetting` refuse with this message. */
    refuseTrackSetting: null as string | null,
    /**
     * The setting takes effect on the project as earlier settings left it,
     * and is not a step. An edit answered by the fake's own default keeps
     * the settings; one a test answers with a project of its own does not,
     * unless that project has them.
     */
    async setTrackSetting(trackId: number, setting: TrackSetting): Promise<ProjectView> {
      fake.trackSettingCalls.push({ trackId, setting });
      if (fake.refuseTrackSetting !== null) throw fake.refuseTrackSetting;
      const changed: Partial<TrackView> =
        setting.type === "volume" ? { volume: setting.volume } : { [setting.type]: setting.on };
      mixed = { ...mixed, unsaved: true, tracks: mixed.tracks.map((t) => (t.id === trackId ? { ...t, ...changed } : t)) };
      return mixed;
    },
    /** What `setOthersShown` was asked for. */
    othersShownCalls: [] as boolean[],
    async setOthersShown(shown: boolean): Promise<ProjectView> {
      fake.othersShownCalls.push(shown);
      mixed = { ...mixed, unsaved: true, othersShown: shown };
      return mixed;
    },
    addTrackCalls: 0,
    /** The sound asked for by each call of `addTrack`. */
    addTrackSounds: [] as Sound[],
    /**
     * Plays the core's part for `addTrack`: by default the project gains a
     * track with id 2, called after its sound: "Synth 2", "Bass", "Drums".
     */
    respondAddTrack: (sound: Sound): EditResult => ({
      project: {
        ...project,
        tracks: [...project.tracks, track(2, sound === "synth" ? "Synth 2" : (SOUNDS.find((s) => s.id === sound)?.name ?? sound), { sound })],
        doneSteps: [1],
      },
      notes: [],
    }),
    async addTrack(sound: Sound): Promise<EditResult> {
      fake.addTrackCalls += 1;
      fake.addTrackSounds.push(sound);
      return fake.respondAddTrack(sound);
    },
    /** The id of each track `duplicateTrack` was asked to copy. */
    duplicateCalls: [] as number[],
    /**
     * Plays the core's part for `duplicateTrack`: by default the project gains
     * a copy straight after the original, with the next id, called
     * "<name> copy", holding copies of its notes in a clip of its own.
     */
    respondDuplicate: (trackId: number): EditResult => {
      const place = project.tracks.findIndex((t) => t.id === trackId);
      if (place < 0) throw `there is no track ${trackId}`;
      const original = project.tracks[place];
      const id = Math.max(...project.tracks.map((t) => t.id)) + 1;
      const clipId = Math.max(0, ...project.notes.map((note) => note.clipId)) + 1;
      const copy = { ...original, id, name: `${original.name} copy` };
      const copied = project.notes.filter((note) => note.trackId === trackId).map((note) => ({ ...note, trackId: id, clipId }));
      return {
        project: {
          ...project,
          tracks: [...project.tracks.slice(0, place + 1), copy, ...project.tracks.slice(place + 1)],
          notes: [...project.notes, ...copied],
          doneSteps: [1],
        },
        notes: [],
      };
    },
    async duplicateTrack(trackId: number): Promise<EditResult> {
      fake.duplicateCalls.push(trackId);
      return fake.respondDuplicate(trackId);
    },
    async applyCommand(command: EditCommand): Promise<EditResult> {
      fake.commands.push(command);
      return fake.respond(command);
    },
    /** Each list of commands sent as one edit. */
    batches: [] as EditCommand[][],
    /** Plays the core's part for an edit of several commands. Throw (a string, as Tauri does) to refuse. */
    respondBatch: (_commands: EditCommand[]): EditResult => ({ project: mixed, notes: [] }),
    async applyCommands(commands: EditCommand[]): Promise<EditResult> {
      fake.batches.push(commands);
      return fake.respondBatch(commands);
    },
    async undo(): Promise<EditResult> {
      fake.undoCalls += 1;
      return fake.respondHistory();
    },
    async redo(): Promise<EditResult> {
      fake.redoCalls += 1;
      return fake.respondHistory();
    },
    /** The settings `setProject` was asked for. */
    settingsCalls: [] as ProjectSettings[],
    /** Set to make `setProject` refuse with this message. */
    refuseSettings: null as string | null,
    /**
     * Plays the core's part for `setProject`: the settings take effect on top
     * of earlier ones, as step 1, 2, 3… Throw (a string, as Tauri does) to refuse.
     */
    respondSettings: (settings: ProjectSettings): SettingsResult => {
      const changes: string[] = [];
      let after = settled;
      if (settings.lengthBars !== null) {
        changes.push(`Length ${after.lengthBars} → ${settings.lengthBars} bars`);
        after = { ...after, lengthBars: settings.lengthBars, lengthTicks: settings.lengthBars * after.ticksPerBar };
      }
      if (settings.loopStartBar !== null && settings.loopEndBar !== null) {
        changes.push(`Loop → bars ${settings.loopStartBar} to ${settings.loopEndBar}`);
        const loopRange = {
          startTick: (settings.loopStartBar - 1) * after.ticksPerBar,
          endTick: settings.loopEndBar * after.ticksPerBar,
        };
        after = { ...after, loopRange };
      }
      if (settings.tempoBpm !== null) {
        changes.push(`Tempo ${after.tempoBpm} → ${settings.tempoBpm} bpm`);
        after = { ...after, tempoBpm: settings.tempoBpm };
      }
      // The key in the core's words is the core's business: the fake names it by its numbers.
      if (settings.key !== null) {
        changes.push(`Key → root ${settings.key.root}, ${settings.key.scale}`);
        after = { ...after, key: { ...settings.key, pitchClasses: [] } };
      }
      if (settings.clearKey) {
        changes.push("Key → none");
        after = { ...after, key: null };
      }
      steps += 1;
      settled = { ...after, doneSteps: [...settled.doneSteps, steps], redoStep: null };
      return { summary: `Done: ${changes.join("; ")}.`, changes, step: steps, project: settled };
    },
    async setProject(settings: ProjectSettings): Promise<SettingsResult> {
      fake.settingsCalls.push(settings);
      if (fake.refuseSettings !== null) throw fake.refuseSettings;
      return fake.respondSettings(settings);
    },
    /** The changes `changeTrack` was asked for. */
    trackChanges: [] as TrackChange[],
    /** Set to make `changeTrack` refuse with this message. */
    refuseTrackChange: null as string | null,
    /**
     * Plays the core's part for `changeTrack`: the change takes effect on top
     * of earlier ones, as the next step, and the card's line says what was asked.
     */
    respondTrackChange: (change: TrackChange): SettingsResult => {
      const { tracks, notes, line } = changeTracks(settled, change);
      steps += 1;
      settled = { ...settled, tracks, notes, doneSteps: [...settled.doneSteps, steps], redoStep: null };
      return { summary: `Done: ${line}.`, changes: [line], step: steps, project: settled };
    },
    async changeTrack(change: TrackChange): Promise<SettingsResult> {
      fake.trackChanges.push(change);
      if (fake.refuseTrackChange !== null) throw fake.refuseTrackChange;
      return fake.respondTrackChange(change);
    },
    /** The steps `undoStep` was asked to undo. */
    stepUndoCalls: [] as number[],
    /** Plays the core's part for `undoStep`: by default the project is as it began, with that step ready to redo. */
    respondStepUndo: (step: number): StepUndoResult => ({
      project: { ...project, doneSteps: [], redoStep: step },
      notes: [],
      undone: true,
    }),
    async undoStep(step: number): Promise<StepUndoResult> {
      fake.stepUndoCalls.push(step);
      settled = project;
      return fake.respondStepUndo(step);
    },
    regionCalls: [] as { startBar: number; endBar: number }[],
    /** Plays the core's part for `readRegion`; throw to refuse a range. */
    region: (startBar: number, endBar: number): string => `notes in bars ${startBar} to ${endBar}`,
    writeCalls: [] as NotesWrite[],
    /** The notes of whatever the next `writeNotes` proposes; proposal ids count up from 1. Set `refuseWrite` to refuse instead. */
    nextProposal: { range: { startTick: 0, endTick: 3_840 }, removed: [], added: [] } as Omit<ProposalPart, "trackId">,
    /** The track the next proposal is for, when the write names a track the project has not got. */
    proposalTrack: 1,
    /** The parts of each variation of the open proposal, by its label. */
    partsOf: new Map<string, ProposalPart[]>(),
    /** The variation indexes `selectVariation` was asked for. */
    selectCalls: [] as number[],
    /** The proposal the fake core holds open, as the real one would. */
    openProposal: null as ProposalView | null,
    /** The sides `hear` was asked for. */
    hearCalls: [] as Hearing[],
    proposalsOpened: 0,
    refuseWrite: null as string | null,
    /** The proposal ids `acceptProposal` was called with. */
    acceptCalls: [] as number[],
    rejectCalls: 0,
    /** Plays the core's part for accepting: by default the project comes back unchanged, proposal gone. */
    respondAccept: (): AcceptResult => {
      const open = fake.openProposal;
      const variation = open && open.variations.length > 1 ? open.variations[open.selected].label : null;
      return { project, notes: [], accepted: true, variation };
    },
    async writeNotes(write: NotesWrite): Promise<WriteResult> {
      fake.writeCalls.push(write);
      // Tauri rejects with the command's error string.
      if (fake.refuseWrite !== null) throw fake.refuseWrite;
      const label = write.variation ?? NO_LABEL;
      // The track the write names, if the project has it; else the one a test set.
      const part: ProposalPart = { ...fake.nextProposal, trackId: idOfTrackNamed(project, write.track) ?? fake.proposalTrack };
      const open = fake.openProposal;
      fake.openProposal = open && write.into === open.id ? joined(open, label, part) : opened(label, part);
      return { summary: `Proposed ${part.added.length} notes.`, project: { ...project, proposal: fake.openProposal } };
    },
    /** The mix changes `mixTrack` was asked for. */
    mixCalls: [] as MixChange[],
    /** Set to make `mixTrack` refuse with this message. */
    refuseMix: null as string | null,
    /** As the core: the track's settings change at once, on top of earlier ones, with no undo step. */
    async mixTrack(change: MixChange): Promise<WriteResult> {
      fake.mixCalls.push(change);
      if (fake.refuseMix !== null) throw fake.refuseMix;
      const set: Partial<TrackView> = {
        ...(change.muted === null ? {} : { muted: change.muted }),
        ...(change.soloed === null ? {} : { soloed: change.soloed }),
        ...(change.volumePercent === null ? {} : { volume: (change.volumePercent / 100) * REST_VOLUME }),
      };
      mixed = { ...mixed, unsaved: true, tracks: mixed.tracks.map((t) => (t.name === change.track ? { ...t, ...set } : t)) };
      return { summary: `Done: "${change.track}" set.`, project: mixed };
    },
    /** The copies `copyBars` was asked for. */
    copyCalls: [] as BarsCopy[],
    /** Set to make `copyBars` refuse with this message. */
    refuseCopy: null as string | null,
    /** As the core: a copy is proposed as a write is, joining the proposal it names. The fake copies no notes. */
    async copyBars(copy: BarsCopy): Promise<WriteResult> {
      fake.copyCalls.push(copy);
      if (fake.refuseCopy !== null) throw fake.refuseCopy;
      // As the core: a track that is not there is refused.
      if (copy.track !== null && !project.tracks.some(named(copy.track))) {
        throw `nothing was copied: there is no track named "${copy.track}".`;
      }
      const proposed = await unrecordedWrites(() => writeEach(tracksCopied(project, copy), copy));
      return { summary: "Proposed a copy.", project: proposed ?? project };
    },
    /** The transforms `transformNotes` was asked for. */
    transformCalls: [] as NotesTransform[],
    /** Set to make `transformNotes` refuse with this message. */
    refuseTransform: null as string | null,
    /** As the core: a transform opens a proposal of its own (what `nextProposal` holds), in place of one that is open. */
    async transformNotes(request: NotesTransform): Promise<WriteResult> {
      fake.transformCalls.push(request);
      if (fake.refuseTransform !== null) throw fake.refuseTransform;
      // A plain proposal, which a plain write can join.
      fake.openProposal = opened(NO_LABEL, { ...fake.nextProposal, trackId: fake.proposalTrack });
      return { summary: "Proposed a transform.", project: { ...project, proposal: fake.openProposal } };
    },
    async acceptProposal(id: number): Promise<AcceptResult> {
      fake.acceptCalls.push(id);
      const result = fake.respondAccept();
      fake.openProposal = null;
      return result;
    },
    async rejectProposal(): Promise<ProjectView> {
      fake.rejectCalls += 1;
      fake.openProposal = null;
      return project;
    },
    async selectVariation(id: number, index: number): Promise<ProjectView> {
      fake.selectCalls.push(index);
      const open = fake.openProposal;
      if (open && open.id === id && index < open.variations.length) {
        const parts = fake.partsOf.get(open.variations[index].label) ?? open.parts;
        fake.openProposal = { ...open, selected: index, parts, hearing: "proposal" };
      }
      return { ...project, proposal: fake.openProposal };
    },
    async hear(side: Hearing): Promise<ProjectView> {
      fake.hearCalls.push(side);
      if (fake.openProposal) fake.openProposal = { ...fake.openProposal, hearing: side };
      return { ...project, proposal: fake.openProposal };
    },
    contextCalls: [] as NoteRef[][],
    /** The stored API key; null means none saved yet. */
    apiKey: "test-key" as string | null,
    async readRegion(startBar: number, endBar: number): Promise<string> {
      fake.regionCalls.push({ startBar, endBar });
      return fake.region(startBar, endBar);
    },
    /** The track each call of `chatContext` said was showing. */
    contextShowing: [] as (number | null)[],
    async chatContext(selection: NoteRef[], showing: number | null) {
      fake.contextCalls.push(selection);
      fake.contextShowing.push(showing);
      return selection.length === 0 ? "Nothing is selected." : `Selected: ${selection.length} notes`;
    },
    async getApiKey(): Promise<string | null> {
      return fake.apiKey;
    },
    async setApiKey(key: string) {
      fake.apiKey = key;
    },
    /** Plays the engine's part: report the playhead at `tick` to whoever is listening. */
    emitPlayhead: (_tick: number) => {},
    onPlayhead(callback: (tick: number) => void) {
      fake.emitPlayhead = callback;
      return () => {
        fake.emitPlayhead = () => {};
      };
    },
    emitTransport: (_transport: TransportView) => {},
    onTransport(callback: (transport: TransportView) => void) {
      fake.emitTransport = callback;
      return () => {
        fake.emitTransport = () => {};
      };
    },
  } satisfies Bridge & Record<string, unknown>;
  function joined(open: ProposalView, label: string, part: ProposalPart): ProposalView {
    const refusal = mixedLabelRefusal(open, label);
    if (refusal !== null) throw refusal;
    const parts = withPartFor(fake.partsOf.get(label) ?? [], part);
    fake.partsOf.set(label, parts);
    const variations = withVariation(open.variations, counted(label, parts));
    return { ...open, variations, parts: fake.partsOf.get(open.variations[open.selected].label) ?? parts };
  }
  function opened(label: string, part: ProposalPart): ProposalView {
    fake.proposalsOpened += 1;
    fake.partsOf = new Map([[label, [part]]]);
    return newProposal(fake.proposalsOpened, label, part);
  }
  async function writeEach(tracks: string[], copy: BarsCopy): Promise<ProjectView | null> {
    let proposed: ProjectView | null = null;
    let into = copy.into;
    for (const track of tracks) {
      proposed = (await fake.writeNotes(copyWrite(copy, track, into))).project;
      into = proposed.proposal?.id ?? null;
    }
    return proposed;
  }
  // The writes the copy made for itself are not ones the model made.
  async function unrecordedWrites<T>(writes: () => Promise<T>): Promise<T> {
    const recorded = fake.writeCalls.length;
    try {
      return await writes();
    } finally {
      fake.writeCalls.length = recorded;
    }
  }
  function reportPlaying(next: boolean) {
    if (next === playing) return;
    playing = next;
    fake.emitTransport({ playing });
  }
  return fake;
}
