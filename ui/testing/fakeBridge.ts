import { SAWS_FILTER, SAWS_REVERB, effectIdAt } from "../drawnEffects";
import { listed } from "../model/toldWords";
import type {
  AskFirst,
  PlaceRef,
  StressListTrouble,
  WordStressChange,
  EffectControl,
  EffectKnobsView,
  KnobView,
  EffectStrip,
  Preference,
  PreferenceChange,
  AiAppsView,
  PointAsked,
  CurvePoint,
  CurveSetting,
  NotesCopy,
  TrackId,
  AudioFileKey,
  PluginStopped,
  BounceFinished,
  ExportFinished,
  TrackExported,
  ExportProgress,
  PluginsTold,
  PluginsView,
  AudioPick,
  AudioPicked,
  ExamplesPicked,
  ToneAccepted,
  ToneExample,
  ToneReading,
  EditorAnswer,
  EditorAsk,
  EditorAsked,
  BarsAndBeats,
  BarsCopy,
  ChatSaved,
  ClipChange,
  ClipView,
  MixChange,
  MixResult,
  PeaksView,
  AcceptResult,
  Bridge,
  EditCommand,
  EditResult,
  EffectSlotId,
  FileMenuItem,
  KeptVersion,
  HandStep,
  Hearing,
  KeyboardName,
  KeyChoice,
  LiveSetting,
  KindOfChangeView,
  Selected,
  NotesTransform,
  WordsPut,
  NoteView,
  NotesWrite,
  NamedProject,
  OpenedProject,
  ProjectOpening,
  NoteRef,
  OutsideWork,
  ProjectSettings,
  PluginKey,
  Arrangement,
  LayoutChosen,
  ProjectView,
  MicHeardView,
  RecordAnswer,
  DictationAnswer,
  DictationEnded,
  RecordInput,
  LiveNotesView,
  RecordedView,
  ProposalPart,
  PickRow,
  ProposalView,
  BringBackRefused,
  SavedChatEntry,
  ChatSummary,
  LyricsCard,
  SetAsideView,
  SettingsResult,
  TimeSignature,
  PadView,
  Sound,
  SoundSettings,
  Taught,
  TaughtHitView,
  TaughtSoundView,
  TaughtView,
  TakeView,
  TeachingAnswer,
  TrackChange,
  TrackRow,
  TrackSetting,
  TrackView,
  StepUndoResult,
  TransportView,
  LevelView,
  BusLevelView,
  BusSetting,
  BusView,
  ProjectLens,
  LensBlend,
  SavedLensesRead,
  MasterSideView,
  Unsubscribe,
  VariationView,
  WhySetAside,
  WriteResult,
} from "../bridge";
import type { ToolbarHidden } from "../toolbar/toolbarItems";
import { HARD_SIDE, PAN_CENTRE, panInWords } from "../pan";
import { MOST_SENT, NOTHING_SENT } from "../sendAmount";
import { AUDIO, playsOneNoteAtATime } from "../bridge";
import { defaultsOf, SOUNDS } from "./fakeSounds";
import { withCycleChanged, withSectionsChanged } from "./fakeSections";
import type { ToolName } from "../model/toolRequests";
import type { MixCheckAsked } from "../model/mixCheck";
import { copyOf, duplicateShift, pasteAt } from "../pianoRoll/editing";
import { pitchName, positionText, positionTyped, type Meter } from "../pianoRoll/noteText";
import { withTrackAt } from "../trackOrder";
import { fakeCoreRequest } from "./fakeToolChecks";
import { CLICK_AS_BUILT, type ClickSound } from "../settings/click";
import { TRACK_HEADS_ALL_SHOWN, type TrackHeadPart, type TrackHeads } from "../trackHeads";
import type { TrackMenuChoice, TrackMenuLook } from "../trackMenuBar";
import { TRACK_COLOURS } from "../trackColours";
import { THEME_AS_BUILT, type Theme } from "../settings/theme";
import type { StripKept } from "../strip/stripChoice";
import { SAWS_OWN_COLOURS } from "../themes/gallery";
import type { KeptColourThemes, YourColourTheme } from "../themes/yours";
import { BRAIN_AS_BUILT, type Brain } from "../model/brain";
import { SMALL_JOBS_CHEAPER_AS_BUILT } from "../model/smallJobs";
import { CHAT_ON_REOPEN_AS_BUILT, type ChatOnReopen } from "../model/chatOnReopen";
import { DEFAULT_PANE_WIDTHS, SONG_MAP_HEIGHT_AS_BUILT, withinLimits, type PaneWidths } from "../paneSizes";
import { THE_KITS_PADS } from "./kitPads";
import { isKeepableWord, wordStressTyped } from "../model/wordStress/typedByHand";
import { MOST_TYPED_SYLLABLES, syllablesOf } from "../model/wordStress/splits";

export const REST_VOLUME = 1;
export const MASTER_AT_REST = 100;
const CORE_REFUSES_A_MASTER_PAST_THE_TOP =
  "nothing was changed: the master volume is from 0 (silent) to 100 (as written): it turns the whole song down and cannot make it louder";

export const KINDS_OF_CHANGE: KindOfChangeView[] = [
  { kind: "new", wording: "new" },
  { kind: "removed", wording: "removed" },
  { kind: "moved", wording: "moved" },
  { kind: "transposed", wording: "transposed" },
  { kind: "pad", wording: "on another pad" },
  { kind: "length", wording: "longer or shorter" },
  { kind: "louder", wording: "harder" },
  { kind: "quieter", wording: "softer" },
  { kind: "words", wording: "with other words" },
];

export const PADS: PadView[] = [
  { name: "kick", pitch: 36 },
  { name: "snare", pitch: 38 },
  { name: "clap", pitch: 39 },
  { name: "low tom", pitch: 45 },
  { name: "mid tom", pitch: 47 },
  { name: "high tom", pitch: 50 },
  { name: "closed hat", pitch: 42 },
  { name: "open hat", pitch: 46 },
];

type WordsByLanguage = Readonly<Record<string, Readonly<Record<string, string>>>>;

const spellsTheWord = (word: string, syllables: string): boolean => {
  const parts = syllablesOf(syllables);
  return parts.length <= MOST_TYPED_SYLLABLES && parts.every((part) => /[\p{L}\p{N}]/u.test(part)) && parts.join("") === word;
};

const isSyllableSplitTheCoreKeeps = (word: string, syllables: string): boolean => isKeepableWord(word) && (syllables === "" || spellsTheWord(word, syllables));

function withWord(all: WordsByLanguage, language: string, word: string, value: string): WordsByLanguage {
  const { [word]: _was, ...others } = all[language] ?? {};
  const words = value === "" ? others : { ...others, [word]: value };
  const { [language]: _before, ...otherLanguages } = all;
  return Object.keys(words).length === 0 ? otherLanguages : { ...otherLanguages, [language]: words };
}

const FAKE_PROJECT_BARS = 2;
const ONE_GREY_PIXEL_PNG_BASE64 = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAAAAAA6fptVAAAACklEQVR4nGNoAAAAggCBd81ytgAAAABJRU5ErkJggg==";
const windowPictured = () => Uint8Array.from(atob(ONE_GREY_PIXEL_PNG_BASE64), (byte) => byte.charCodeAt(0));
const GLIDE_AT_REST_MS = 50;
const FAKE_TICKS_PER_QUARTER = 960;
const FAKE_TICKS_PER_BAR = 4 * FAKE_TICKS_PER_QUARTER;


function liveSettingOn(project: ProjectView, setting: LiveSetting): Partial<ProjectView> {
  const onTrack = (trackId: number, moved: Partial<TrackView>) => ({
    tracks: project.tracks.map((track) => (track.id === trackId ? { ...track, ...moved } : track)),
  });
  switch (setting.type) {
    case "tempo":
      return { tempoBpm: setting.bpm };
    case "masterVolume":
      return { masterVolume: setting.percent };
    case "trackPan":
      return onTrack(setting.trackId, { pan: setting.pan });
    case "soundSettings":
      return onTrack(setting.trackId, soundSettingsSet(project, setting.trackId, setting.settings));
    case "send":
      return withSendsOf(project, setting.of, (shown) => ({ sends: shown.sends.map((send) => (send.busId === setting.busId ? { ...send, amount: setting.amount } : send)) }));
    case "busPan":
      return { buses: withBus(project.buses, setting.busId, { pan: setting.pan }) };
  }
}

type Sending = Pick<TrackView, "sends" | "busesItMaySendTo">;

const withBus = (buses: BusView[], busId: number, change: Partial<BusView>): BusView[] => buses.map((shown) => (shown.id === busId ? { ...shown, ...change } : shown));

function withSendsOf(project: ProjectView, of: EffectStrip, change: (shown: Sending) => Partial<Sending>): Partial<ProjectView> {
  return {
    tracks: project.tracks.map((shown) => (of.strip === "track" && shown.id === of.track ? { ...shown, ...change(shown) } : shown)),
    buses: project.buses.map((shown) => (of.strip === "bus" && shown.id === of.bus ? { ...shown, ...change(shown) } : shown)),
  };
}

function withSendsChanged(project: ProjectView, command: EditCommand): ProjectView {
  switch (command.type) {
    case "setSend":
      return { ...project, ...liveSettingOn(project, { type: "send", of: command.of, busId: command.busId, amount: command.amount }) };
    case "addSend":
      return {
        ...project,
        ...withSendsOf(project, command.of, (shown) => ({
          sends: [...shown.sends.slice(0, command.place), { busId: command.busId, amount: NOTHING_SENT, curve: [] }, ...shown.sends.slice(command.place)],
          busesItMaySendTo: shown.busesItMaySendTo.filter((bus) => bus !== command.busId),
        })),
      };
    case "removeSend":
      return {
        ...project,
        ...withSendsOf(project, command.of, (shown) => ({
          sends: shown.sends.filter((send) => send.busId !== command.busId),
          busesItMaySendTo: project.buses.map((bus) => bus.id).filter((bus) => bus === command.busId || shown.busesItMaySendTo.includes(bus)),
        })),
      };
    default:
      return project;
  }
}

const withoutSendsTo = <Shown extends Sending>(shown: Shown, busId: number): Shown => ({
  ...shown,
  sends: shown.sends.filter((send) => send.busId !== busId),
  busesItMaySendTo: shown.busesItMaySendTo.filter((bus) => bus !== busId),
});

function withBusesChanged(project: ProjectView, command: EditCommand): ProjectView {
  switch (command.type) {
    case "renameBus":
      return { ...project, buses: withBus(project.buses, command.busId, { name: command.name }) };
    case "removeBus":
      return {
        ...project,
        buses: project.buses.filter((shown) => shown.id !== command.busId).map((shown) => withoutSendsTo(shown, command.busId)),
        tracks: project.tracks.map((shown) => withoutSendsTo({ ...shown, outputBus: shown.outputBus === command.busId ? null : shown.outputBus }, command.busId)),
      };
    case "routeTrack":
      return { ...project, tracks: project.tracks.map((shown) => (shown.id === command.trackId ? { ...shown, outputBus: command.busId } : shown)) };
    case "setBusPan":
      return { ...project, buses: withBus(project.buses, command.busId, { pan: command.pan }) };
    default:
      return project;
  }
}

const firstFreeBusName = (buses: readonly BusView[]): string => {
  const taken = new Set(buses.map((shown) => shown.name));
  let n = 1;
  while (taken.has(`Bus ${n}`)) n += 1;
  return `Bus ${n}`;
};

export function bus(id: number, name: string, settings: Partial<BusView> = {}): BusView {
  return {
    id,
    name,
    volume: REST_VOLUME,
    pan: PAN_CENTRE,
    muted: false,
    soloed: false,
    keptHeardBy: [],
    effects: [],
    effectsOn: [],
    effectSlots: [],
    sends: [],
    busesItMaySendTo: [],
    ...settings,
  };
}

export function withANewBus(project: ProjectView, trackIds: readonly number[]): ProjectView {
  const id = nextId([...project.buses.map((shown) => shown.id), ...project.tracks.map((shown) => shown.id)]) + 100;
  const made = bus(id, firstFreeBusName(project.buses), { busesItMaySendTo: project.buses.map((shown) => shown.id) });
  return {
    ...project,
    buses: [...project.buses.map((shown) => ({ ...shown, busesItMaySendTo: [...shown.busesItMaySendTo, id] })), made],
    tracks: project.tracks.map((shown) => ({
      ...shown,
      outputBus: trackIds.includes(shown.id) ? id : shown.outputBus,
      busesItMaySendTo: [...shown.busesItMaySendTo, id],
    })),
  };
}

function soundSettingsSet(project: ProjectView, trackId: number, settings: SoundSettings | null): Partial<TrackView> {
  const sound = project.tracks.find((each) => each.id === trackId)?.sound;
  return { soundSettings: settings ?? (sound === undefined ? null : defaultsOf(sound)) };
}

function withSoundSettingsSet(project: ProjectView, command: EditCommand): ProjectView {
  if (command.type !== "setSoundSettings") return project;
  return { ...project, ...liveSettingOn(project, { type: "soundSettings", trackId: command.trackId, settings: command.settings }) };
}

function withTrackColourSet(project: ProjectView, command: EditCommand): ProjectView {
  if (command.type !== "setTrackColour") return project;
  return { ...project, tracks: project.tracks.map((shown) => (shown.id === command.trackId ? { ...shown, colour: command.colour } : shown)) };
}

function withTrackLockedSet(project: ProjectView, command: EditCommand): ProjectView {
  if (command.type !== "setTrackLocked") return project;
  return { ...project, tracks: project.tracks.map((shown) => (shown.id === command.trackId ? { ...shown, locked: command.locked } : shown)) };
}

function withTrackMoved(project: ProjectView, command: EditCommand): ProjectView {
  if (command.type !== "moveTrack") return project;
  return { ...project, tracks: withTrackAt(project.tracks, command.trackId, command.place) };
}

export function track(id: number, name: string, settings: Partial<TrackView> = {}): TrackView {
  return {
    id,
    name,
    sound: "synth",
    soundSettings: defaultsOf(settings.sound ?? "synth"),
    glideMs: GLIDE_AT_REST_MS,
    pan: PAN_CENTRE,
    panCurve: [],
    sends: [],
    busesItMaySendTo: [],
    outputBus: null,
    muted: false,
    soloed: false,
    volume: REST_VOLUME,
    volumeCurve: [],
    shownOnOthers: true,
    showsOthers: true,
    folded: false,
    colour: TRACK_COLOURS[(id - 1) % TRACK_COLOURS.length],
    locked: false,
    plugin: null,
    pluginSound: null,
    effects: [],
    effectsOn: [],
    effectSlots: [],
    clips: [clipOverBars(id, name, 1, FAKE_PROJECT_BARS, FAKE_TICKS_PER_BAR)],
    ...settings,
  };
}

export function clipOverBars(id: number, name: string, firstBar: number, bars: number, ticksPerBar: number): ClipView {
  return {
    id,
    name,
    startTick: (firstBar - 1) * ticksPerBar,
    lengthTicks: bars * ticksPerBar,
    endTick: (firstBar - 1 + bars) * ticksPerBar,
    offsetTicks: 0,
    loopEndTick: (firstBar - 1 + bars) * ticksPerBar,
    kind: "midi",
    waveform: null,
    audioReachTick: null,
    fades: null,
    crossfade: null,
  };
}

const fakePitchWords = (pitch: number) => [pitchName(pitch), ...PADS.filter((pad) => pad.pitch === pitch).map((pad) => pad.name.replace(" ", "-"))];

const fakePitchesNamed = (pitches: string) => pitches.split(",").map((name) => name.trim()).filter((name) => name !== "");

const isOfPitchesNamed = (pitch: number, pitches: string) => {
  const named = fakePitchesNamed(pitches);
  return named.length === 0 || fakePitchWords(pitch).some((word) => named.includes(word));
};

const FAKE_FIRST_BEAT = 1;

function fakeTicksOfBeats({ timeSignature, ticksPerBar, ticksPerBeat }: ProjectView, { startBar, startBeat, endBar, endBeat }: BarsAndBeats) {
  const beatsPerBar = timeSignature.numerator;
  const past = [startBeat, endBeat].find((beat) => beat !== null && (beat < FAKE_FIRST_BEAT || beat > beatsPerBar));
  if (past !== undefined) throw `a bar of ${beatsPerBar}/${timeSignature.denominator} has ${beatsPerBar} beats (got beat ${past}), so nothing is selected`;
  const first = startBeat ?? FAKE_FIRST_BEAT;
  const last = endBeat ?? beatsPerBar;
  if (startBar === endBar && first > last) throw `in bar ${startBar} the selection would start on beat ${first} and end after beat ${last}, so nothing is selected`;
  const tickOf = (bar: number, beat: number) => (bar - 1) * ticksPerBar + (beat - 1) * ticksPerBeat;
  return { startTick: tickOf(startBar, first), endTick: tickOf(endBar, last) + ticksPerBeat };
}

export function fakeNotesStartingIn(whole: ProjectView, trackId: number, span: BarsAndBeats, pitches: string): NoteRef[] {
  const { startTick, endTick } = fakeTicksOfBeats(whole, span);
  return whole.notes
    .filter((note) => note.trackId === trackId && note.startTick >= startTick && note.startTick < endTick && isOfPitchesNamed(note.pitch, pitches))
    .map(({ clipId, noteId }) => ({ clipId, noteId }));
}

const fakeLineFor = (note: ProjectView["notes"][number], whole: ProjectView) => `${positionText(note.startTick, whole)} ${pitchName(note.pitch)}`;

export function fakeNotesNamedByPitch(whole: ProjectView, trackId: number, lines: string): NoteRef[] {
  const named = lines.split("\n").map((line) => line.trim().split(/\s+/).slice(0, 2).join(" ")).filter((line) => line !== "");
  const unfound = named.filter((line) => !whole.notes.some((note) => note.trackId === trackId && fakeLineFor(note, whole) === line));
  if (named.length === 0 || unfound.length > 0) throw `the fake core finds no note for ${unfound.map((line) => `\`${line}\``).join(", ") || "no line"}`;
  return whole.notes
    .filter((note) => note.trackId === trackId && named.includes(fakeLineFor(note, whole)))
    .map(({ clipId, noteId }) => ({ clipId, noteId }));
}

export const emptyProject: ProjectView = {
  edition: 0,
  tempoBpm: 120,
  timeSignature: { numerator: 4, denominator: 4 },
  ticksPerBeat: 960,
  ticksPerBar: FAKE_TICKS_PER_BAR,
  lengthBars: FAKE_PROJECT_BARS,
  lengthTicks: FAKE_PROJECT_BARS * FAKE_TICKS_PER_BAR,
  cycleRange: { startTick: 0, endTick: FAKE_PROJECT_BARS * FAKE_TICKS_PER_BAR },
  cycleOn: true,
  key: null,
  tracks: [track(1, "Synth")],
  othersShown: true,
  recordInput: "keys",
  keySnap: false,
  metronomeOn: false,
  countInOn: true,
  recordSnap: false,
  lens: null,
  tone: null,
  songStresses: {},
  stressOverrides: {},
  syllableSplits: {},
  wordWays: {},
  placeStresses: [],
  clipsShown: false,
  soundMenus: false,
  gridTicks: 240,
  toolbarHidden: [],
  trackHeads: TRACK_HEADS_ALL_SHOWN,
  paneWidths: DEFAULT_PANE_WIDTHS,
  songMapHeight: SONG_MAP_HEIGHT_AS_BUILT,
  arrangement: "write",
  sections: [],
  masterVolume: MASTER_AT_REST,
  masterVolumeCurve: [],
  buses: [],
  masterEffects: [],
  masterEffectsOn: [],
  masterEffectSlots: [],
  effectKnobs: [],
  restVolume: REST_VOLUME,
  sounds: SOUNDS,
  pads: PADS,
  kindsOfChange: KINDS_OF_CHANGE,
  trackId: 1,
  notes: [],
  repeats: [],
  proposal: null,
  setAside: [],
  doneSteps: [],
  redoStep: null,
  unsaved: false,
};

const NO_LABEL = "";

interface FakeVersion {
  id: string;
  name: string;
  kept: string;
  state: "named";
  project: ProjectView;
  conversation: SavedChatEntry[];
}

const shownVersion = ({ id, name, kept, state }: FakeVersion): KeptVersion => ({ id, name, kept, state });

function versionNameChecked(typed: string, others: readonly string[]): string {
  const name = typed.trim();
  if (name === "") throw "Give the version a name.";
  const taken = others.find((other) => other.toLowerCase() === name.toLowerCase());
  if (taken !== undefined) throw `A version called “${taken}” is already kept.`;
  return name;
}

function unsavedIn(answer: unknown): boolean | null {
  if (typeof answer !== "object" || answer === null) return null;
  if ("unsaved" in answer && typeof answer.unsaved === "boolean") return answer.unsaved;
  return "project" in answer ? unsavedIn(answer.project) : null;
}

const calledWith = (method: Function, args: unknown[]): unknown => (method as (...args: unknown[]) => unknown)(...args);

function heedingWhetherTheMusicIsUnsaved(fake: { musicUnsaved: boolean } & Record<string, unknown>) {
  const heard = (answer: unknown) => {
    const unsaved = unsavedIn(answer);
    if (unsaved !== null) fake.musicUnsaved = unsaved;
    return answer;
  };
  for (const [name, method] of Object.entries(fake)) {
    if (typeof method !== "function") continue;
    fake[name] = (...args: unknown[]) => {
      const answer = calledWith(method, args);
      return answer instanceof Promise ? answer.then(heard) : answer;
    };
  }
}

function isAView(answer: unknown): answer is ProjectView {
  return typeof answer === "object" && answer !== null && "setAside" in answer && "notes" in answer;
}

export type CantBringBackReason = (now: ProjectView, kept: SetAsideView) => string | null;

interface KeepingAList {
  setAside: SetAsideView[];
  cantBringBackBecause: CantBringBackReason | null;
  viewLastAnswered: ProjectView;
}

function keptAsThingsStand(fake: KeepingAList, now: ProjectView): SetAsideView[] {
  const because = fake.cantBringBackBecause;
  if (because === null) return fake.setAside;
  return fake.setAside.map((kept) => {
    const reason = because(now, kept);
    return { ...kept, cantBringBack: reason === null ? null : `Can't bring back: ${reason}` };
  });
}

const holdsAView = (answer: unknown): answer is { project: ProjectView } =>
  typeof answer === "object" && answer !== null && "project" in answer && isAView(answer.project);

function viewWithTheKeptList(view: ProjectView, fake: KeepingAList): ProjectView {
  fake.viewLastAnswered = view;
  const setAside = keptAsThingsStand(fake, view);
  return view.setAside === setAside ? view : { ...view, setAside };
}

function withTheKeptList(answer: unknown, fake: KeepingAList): unknown {
  if (isAView(answer)) return viewWithTheKeptList(answer, fake);
  if (!holdsAView(answer)) return answer;
  const project = viewWithTheKeptList(answer.project, fake);
  return project === answer.project ? answer : { ...answer, project };
}

function showingTheKeptList(fake: KeepingAList & Record<string, unknown>) {
  for (const [name, method] of Object.entries(fake)) {
    if (typeof method !== "function") continue;
    fake[name] = (...args: unknown[]) => {
      const answer = calledWith(method, args);
      return answer instanceof Promise ? answer.then((settled) => withTheKeptList(settled, fake)) : answer;
    };
  }
}

function whetherInWords(fake: KeepingAList, kept: SetAsideView): string {
  const reason = fake.cantBringBackBecause?.(fake.viewLastAnswered, kept) ?? null;
  return reason === null ? "can be brought back" : `can't be brought back: ${reason}`;
}

interface Closed {
  proposal: ProposalView;
  partsOf: Map<string, FakePart[]>;
  picks: FakePicks;
}

interface KeptInTheChatFile {
  setAside: SetAsideView[];
  closed: Map<number, Closed>;
}

const MOST_KEPT = 10;

const isLabelled = (label: string) => label !== NO_LABEL;

const named = (name: string) => (strip: { name: string }) => strip.name === name;

const idOfTrackNamed = (project: ProjectView, name: string) => project.tracks.find(named(name))?.id;

function mixedLabelRefusal(open: ProposalView, label: string): string | null {
  if (!open.variations.some((v) => isLabelled(v.label) !== isLabelled(label))) return null;
  return isLabelled(label)
    ? "nothing was written: the open proposal is a single change with no variations, and this write has a variation label."
    : "nothing was written: the open proposal offers variations, and this write has no variation label.";
}

type FakePart = ProposalPart & { summary: string };

export type NextProposal = Omit<ProposalPart, "trackId" | "clips"> & Partial<Pick<ProposalPart, "clips">>;

const withItsClips = (next: NextProposal): Omit<ProposalPart, "trackId"> => ({ clips: [], ...next });

const onTrackOf = (part: FakePart) => (each: FakePart) => each.trackId === part.trackId;

function withPartFor(parts: FakePart[], part: FakePart): FakePart[] {
  const earlier = parts.find(onTrackOf(part))?.summary ?? "";
  return [...parts.filter((each) => !onTrackOf(part)(each)), { ...part, summary: part.summary || earlier }];
}

const asShown = ({ summary: _, ...part }: FakePart): ProposalPart => part;

type NameOf = (trackId: number) => string;

const rowOf = (name: string, { added, removed, summary }: FakePart): TrackRow & { summary: string } => ({
  name,
  summary,
  notes: added.length + removed.length,
  kinds: [
    { kind: "new", notes: added.length },
    { kind: "removed", notes: removed.length },
  ].filter((count) => count.notes > 0),
});

const withVariation = (variations: VariationView[], label: string): VariationView[] =>
  variations.some((v) => v.label === label) ? variations : [...variations, { label }];

interface TickSpan {
  startTick: number;
  endTick: number;
}

interface FakePicks {
  every: number;
  byTrack: ReadonlyMap<number, number>;
  leftOut: ReadonlySet<number>;
  keptOut?: ReadonlySet<number>;
  onlyBars?: TickSpan | null;
}

const PICK_THE_FIRST: FakePicks = { every: 0, byTrack: new Map(), leftOut: new Set(), onlyBars: null };

interface ProposalState {
  open: ProposalView | null;
  partsOf: Map<string, FakePart[]>;
  picks: FakePicks;
  setAside: SetAsideView[];
}

interface FakePiece {
  before: ProposalState;
  after: ProposalState;
}

const isOut = (picks: FakePicks, trackId: number) => picks.leftOut.has(trackId) || (picks.keptOut?.has(trackId) ?? false);

type StartOf = (note: NoteRef) => number | undefined;

const within = ({ startTick, endTick }: TickSpan, tick: number) => tick >= startTick && tick < endTick;

function cutAt(part: FakePart, bars: TickSpan, startOf: StartOf): { taken: FakePart | null; rest: FakePart | null } {
  const removedWithin = (note: NoteRef) => {
    const start = startOf(note);
    return start !== undefined && within(bars, start);
  };
  const side = (taken: boolean): FakePart | null => {
    const removed = part.removed.filter((note) => removedWithin(note) === taken);
    const added = part.added.filter((note) => within(bars, note.startTick) === taken);
    if (removed.length + added.length === 0) return null;
    const starts = [...removed.flatMap((note) => startOf(note) ?? []), ...added.map((note) => note.startTick)];
    const bar = FAKE_TICKS_PER_BAR;
    const range = { startTick: Math.min(...starts) - (Math.min(...starts) % bar), endTick: Math.max(...starts) - (Math.max(...starts) % bar) + bar };
    return { ...part, removed, added, range: starts.length > 0 ? range : part.range };
  };
  return { taken: side(true), rest: side(false) };
}

const pickOn = (picks: FakePicks, trackId: number) => picks.byTrack.get(trackId) ?? picks.every;

const withLeftOut = (picks: FakePicks, trackId: number, leftOut: boolean): FakePicks => ({
  ...picks,
  leftOut: new Set([...picks.leftOut].filter((each) => each !== trackId).concat(leftOut ? [trackId] : [])),
});

const withPick = (picks: FakePicks, trackId: number | null, index: number): FakePicks =>
  trackId === null
    ? { every: index, byTrack: new Map(), leftOut: new Set(), keptOut: picks.keptOut, onlyBars: picks.onlyBars }
    : { ...withLeftOut(picks, trackId, false), byTrack: new Map([...picks.byTrack, [trackId, index]]) };

function barsMarkedBy(label: string): readonly [number, number] | null | undefined {
  if (label === "every bar") return null;
  const bars = /^only bars? (\d+)(?: to (\d+))?$/.exec(label);
  return bars ? [Number(bars[1]), Number(bars[2] ?? bars[1])] : undefined;
}

export const LEFT_OUT = "left out";
export const TAKEN_IN = "taken in";
export const EVERY_TRACK_LEFT_OUT = "every track is left out, so accepting would change nothing; take a track back in";

export const keptOutWords = (names: readonly string[]) =>
  `the user keeps AI out of ${listed(names)}: leave ${names.length === 1 ? "it as it is" : "them as they are"}, and make any change again without ${names.length === 1 ? "it" : "them"}`;

type PickedView = Pick<ProposalView, "pickedForAll" | "tracks" | "parts" | "onlyBars">;

const NO_CHANGE = { notes: 0, kinds: [] };

const changesNotes = ({ added, removed }: ProposalPart) => added.length + removed.length > 0;

function pickedView(byVariation: readonly (readonly FakePart[])[], picks: FakePicks, nameOf: NameOf, startOf: StartOf = () => undefined): PickedView {
  const trackIds = [...new Set(byVariation.flat().map((part) => part.trackId))];
  const partOn = (trackId: number) => byVariation[pickOn(picks, trackId)]?.find((part) => part.trackId === trackId);
  const changes = (trackId: number) => byVariation.flat().some((part) => part.trackId === trackId && changesNotes(part));
  const rowOn = (trackId: number): PickRow => {
    const part = partOn(trackId);
    const row = part ? rowOf(nameOf(trackId), part) : { name: nameOf(trackId), ...NO_CHANGE, summary: "" };
    return { ...row, trackId, picked: pickOn(picks, trackId), leftOut: isOut(picks, trackId), keptOut: picks.keptOut?.has(trackId) ?? false };
  };
  const each = trackIds.map((trackId) => pickOn(picks, trackId));
  const first = each[0] ?? picks.every;
  const onlyBars = picks.onlyBars ?? null;
  const taken = (part: FakePart) => (onlyBars ? (cutAt(part, onlyBars, startOf).taken ?? []) : part);
  return {
    onlyBars: onlyBars ?? undefined,
    parts: trackIds.filter((trackId) => !isOut(picks, trackId)).flatMap((trackId) => partOn(trackId) ?? []).flatMap(taken).map(asShown),
    tracks: trackIds.filter(changes).map(rowOn),
    pickedForAll: each.every((index) => index === first) ? first : null,
  };
}

const newProposal = (id: number, label: string, part: FakePart, nameOf: NameOf): ProposalView => ({
  id,
  variations: [{ label }],
  ...pickedView([[part]], PICK_THE_FIRST, nameOf),
  hearing: "proposal",
  notApplied: null,
});

interface TrackLists {
  tracks: TrackView[];
  buses: BusView[];
  notes: NoteView[];
  ticksPerBar: number;
  ticksPerBeat: number;
  masterVolumeCurve: CurvePoint[];
  lastSlot: EffectSlotId;
}

type TracksChanged = Pick<TrackLists, "tracks" | "notes"> & { line: string; masterVolumeCurve?: CurvePoint[]; buses?: BusView[]; lastSlot?: EffectSlotId };

type Strips = Pick<TrackLists, "tracks" | "buses">;

function busNamedOrRefused(buses: readonly BusView[], name: string): BusView {
  const found = buses.find(named(name));
  if (found) return found;
  const known = buses.length === 0 ? "There are no buses." : `The buses are: ${buses.map((b) => `"${b.name}"`).join(", ")}.`;
  throw `nothing was changed: there is no bus named "${name}". ${known}`;
}

function stripNamedOrRefused({ tracks, buses }: Strips, name: string): TrackView | BusView {
  const found = tracks.find(named(name)) ?? buses.find(named(name));
  if (found) return found;
  const busesSaid = buses.length === 0 ? "There are no buses." : `The buses are: ${buses.map((b) => `"${b.name}"`).join(", ")}.`;
  throw `nothing was changed: there is no track or bus named "${name}". The tracks are: ${tracks.map((t) => `"${t.name}"`).join(", ")}. ${busesSaid}`;
}

type StripChange = Partial<Pick<BusView, "sends" | "busesItMaySendTo" | EffectListName>>;

type EffectListName = "effects" | "effectsOn" | "effectSlots";

type EffectLists = Pick<BusView, EffectListName>;

interface PlacedEffect {
  effect: string;
  on: boolean;
  slot: EffectSlotId;
}

interface EffectsPlaced {
  placed: PlacedEffect[];
  lastSlot: EffectSlotId;
}

const placedAt = (strip: EffectLists, { placed, lastSlot }: EffectsPlaced, effect: string, at: number): EffectsPlaced => {
  const slot = strip.effectSlots[at] ?? lastSlot + 1;
  return { placed: [...placed, { effect, on: strip.effectsOn[at] ?? true, slot }], lastSlot: Math.max(lastSlot, slot) };
};

const effectsPlaced = (strip: EffectLists, lastSlot: EffectSlotId): EffectsPlaced =>
  strip.effects.reduce<EffectsPlaced>((sofar, effect, at) => placedAt(strip, sofar, effect, at), { placed: [], lastSlot });

const lastSlotIn = ({ tracks, buses, masterEffectSlots }: Pick<ProjectView, "tracks" | "buses" | "masterEffectSlots">): EffectSlotId =>
  Math.max(0, ...masterEffectSlots, ...[...tracks, ...buses].flatMap((strip) => strip.effectSlots));

const effectLists = (placed: readonly PlacedEffect[]): EffectLists => ({
  effects: placed.map(({ effect }) => effect),
  effectsOn: placed.map(({ on }) => on),
  effectSlots: placed.map(({ slot }) => slot),
});

const stripWords = ({ tracks }: Strips, strip: TrackView | BusView): string => `${tracks.some((each) => each === strip) ? "the track" : "the bus"} "${strip.name}"`;

const withoutPlace = <T,>(list: readonly T[], place: number): T[] => list.filter((_, at) => at !== place);

const withStripChanged = ({ tracks, buses }: Strips, changed: TrackView | BusView, change: StripChange): Strips => ({
  tracks: tracks.map((t) => (t === changed ? { ...t, ...change } : t)),
  buses: buses.map((b) => (b === changed ? { ...b, ...change } : b)),
});

function withBusMade({ tracks, buses }: Strips, name: string): Strips {
  const id = nextId([...buses.map((shown) => shown.id), ...tracks.map((shown) => shown.id)]) + 100;
  const made = bus(id, name, { busesItMaySendTo: buses.map((shown) => shown.id) });
  return {
    buses: [...buses.map((shown) => ({ ...shown, busesItMaySendTo: [...shown.busesItMaySendTo, id] })), made],
    tracks: tracks.map((shown) => ({ ...shown, busesItMaySendTo: [...shown.busesItMaySendTo, id] })),
  };
}

const AUDIO_TRACK_NAME = "Audio";

const soundName = (id: Sound) => (id === AUDIO ? AUDIO_TRACK_NAME : (SOUNDS.find((sound) => sound.id === id)?.name ?? id));

const addedTrack = (id: number, name: string, sound: Sound): TrackView =>
  track(id, name, sound === AUDIO ? { sound, clips: [] } : { sound });

const nextId = (ids: number[]) => Math.max(0, ...ids) + 1;

const numberedTrackName = (tracks: readonly TrackView[]) => {
  const free = (place: number): string => (tracks.some(named(`Track ${place}`)) ? free(place + 1) : `Track ${place}`);
  return free(tracks.length + 1);
};

const notesCounted = (count: number) => `${count} ${count === 1 ? "note" : "notes"}`;

function trackNamedOrRefused(tracks: readonly TrackView[], name: string): TrackView {
  const found = tracks.find(named(name));
  if (!found) throw `nothing was changed: there is no track named "${name}". The tracks are: ${tracks.map((t) => `"${t.name}"`).join(", ")}.`;
  return found;
}

const trackChanges: { [T in TrackChange["type"]]: (before: TrackLists, change: Extract<TrackChange, { type: T }>) => TracksChanged } = {
  add: ({ tracks, notes }, change) => {
    const name = change.name ?? numberedTrackName(tracks);
    const added = addedTrack(nextId(tracks.map((t) => t.id)), name, change.sound);
    return { tracks: [...tracks, added], notes, line: `Added the track "${name}" (${soundName(change.sound)})` };
  },
  duplicate: ({ tracks, notes }, change) => {
    const place = tracks.findIndex(named(change.track));
    if (place < 0) throw `nothing was changed: there is no track named "${change.track}".`;
    const name = change.name ?? `${change.track} copy`;
    const id = nextId(tracks.map((t) => t.id));
    const clipId = nextId([...notes.map((note) => note.clipId), ...tracks.flatMap((t) => t.clips.map((clip) => clip.id))]);
    const copied = notes.filter((note) => note.trackId === tracks[place].id).map((note) => ({ ...note, trackId: id, clipId }));
    const clips = tracks[place].clips.map((clip, nth) => ({ ...clip, id: clipId + nth }));
    const withIts = copied.length === 0 ? "it has no notes" : `with its ${notesCounted(copied.length)}`;
    return {
      tracks: [...tracks.slice(0, place + 1), { ...tracks[place], id, name, clips }, ...tracks.slice(place + 1)],
      notes: [...notes, ...copied],
      line: `Duplicated the track "${change.track}" as "${name}" (${withIts})`,
    };
  },
  move: ({ tracks, notes }, change) => {
    const moving = trackNamedOrRefused(tracks, change.track);
    const was = tracks.indexOf(moving);
    if (change.place >= tracks.length) {
      const order = tracks.map((t) => `"${t.name}"`).join(", ");
      throw `nothing was changed: there is no place ${change.place + 1} among the ${tracks.length} tracks. From the top they are: ${order}.`;
    }
    if (change.place === was) throw "nothing was changed: the track is already as asked";
    return {
      tracks: withTrackAt(tracks, moving.id, change.place),
      notes,
      line: `Moved the track "${change.track}" to place ${change.place + 1} (it was in place ${was + 1})`,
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
    const kept = notes.filter((note) => note.trackId !== gone?.id);
    return { tracks: tracks.filter((t) => t !== gone), notes: kept, line: `Deleted the track "${change.track}"${withIt}` };
  },
  setSound: ({ tracks, notes }, change) => ({
    tracks: tracks.map((t) => (named(change.track)(t) ? { ...t, sound: change.sound, soundSettings: defaultsOf(change.sound) } : t)),
    notes,
    line: `The track "${change.track}" plays ${soundName(change.sound)}`,
  }),
  setGlide: ({ tracks, notes }, change) => {
    const gliding = tracks.find(named(change.track));
    if (!gliding) throw `nothing was changed: there is no track named "${change.track}".`;
    if (gliding.sound === AUDIO) throw `nothing was changed: "${change.track}" is an audio track, so it has no glide time to set`;
    if (!playsOneNoteAtATime(gliding, SOUNDS)) {
      throw `nothing was changed: "${change.track}" plays ${soundName(gliding.sound)}, which does not play one note at a time, so it has no glide time to set`;
    }
    return {
      tracks: tracks.map((t) => (t === gliding ? { ...t, glideMs: change.ms } : t)),
      notes,
      line: `The track "${change.track}" glides for ${change.ms} ms (it glided for ${gliding.glideMs} ms)`,
    };
  },
  setPan: ({ tracks, notes }, change) => {
    const panning = trackNamedOrRefused(tracks, change.track);
    if (Math.abs(change.pan) > HARD_SIDE) {
      throw `nothing was changed: a pan is a whole number from -${HARD_SIDE} (hard left) to ${HARD_SIDE} (hard right), 0 at the centre (got ${change.pan})`;
    }
    if (panning.pan === change.pan) throw "nothing was changed: the track is already as asked";
    return {
      tracks: tracks.map((t) => (t === panning ? { ...t, pan: change.pan } : t)),
      notes,
      line: `Panned "${change.track}" ${panInWords(panning.pan)} → ${panInWords(change.pan)}`,
    };
  },
  setCurve: (before, change) => {
    if (change.setting === "control") return knobCurveCarded(before, change);
    const setting = change.setting;
    return curveEdited(before, { ...change, setting }, (curve, meter) => curveWritten(curve, setting, curveOf(setting, change.track, change.to), wholesOf(change.points), meter));
  },
  changePoint: (before, change) => {
    if (change.setting === "control") return knobCurveCarded(before, change);
    const setting = change.setting;
    return curveEdited(before, { ...change, setting }, (curve, meter) => pointChanged(curve, setting, curveOf(setting, change.track, change.to), wholesOf(change.points), meter));
  },
  setPlugin: ({ tracks, notes }, change) => {
    const playing = trackNamedOrRefused(tracks, change.track);
    if (playing.plugin === change.plugin) throw "nothing was changed: the track is already as asked";
    return {
      tracks: tracks.map((t) => (t === playing ? { ...t, plugin: change.plugin, pluginSound: null } : t)),
      notes,
      line: `The track "${change.track}" plays the plugin "${change.plugin}"`,
    };
  },
  clearPlugin: ({ tracks, notes }, change) => {
    const playing = trackNamedOrRefused(tracks, change.track);
    if (playing.plugin === null) throw "nothing was changed: the track is already as asked";
    return {
      tracks: tracks.map((t) => (t === playing ? { ...t, plugin: null, pluginSound: null } : t)),
      notes,
      line: `The track "${change.track}" plays its built-in sound, ${soundName(playing.sound)}`,
    };
  },
  addEffect: ({ tracks, buses, notes, lastSlot }, change) => {
    const effected = stripNamedOrRefused({ tracks, buses }, change.track);
    const chain = effectsPlaced(effected, lastSlot);
    const slot = chain.lastSlot + 1;
    return {
      ...withStripChanged({ tracks, buses }, effected, effectLists([...chain.placed, { effect: change.plugin, on: true, slot }])),
      notes,
      lastSlot: slot,
      line: `Added the effect "${change.plugin}" to ${stripWords({ tracks, buses }, effected)}, in place ${chain.placed.length + 1}`,
    };
  },
  removeEffect: ({ tracks, buses, notes, lastSlot }, change) => {
    const effected = stripNamedOrRefused({ tracks, buses }, change.track);
    const chain = effectsPlaced(effected, lastSlot);
    const { placed } = chain;
    const removed = placed[change.place];
    if (removed === undefined) throw `nothing was changed: ${stripWords({ tracks, buses }, effected)} has no effect in place ${change.place + 1}.`;
    return {
      ...withStripChanged({ tracks, buses }, effected, effectLists(withoutPlace(placed, change.place))),
      notes,
      lastSlot: chain.lastSlot,
      line: `Removed the effect "${removed.effect}" from place ${change.place + 1} on ${stripWords({ tracks, buses }, effected)}`,
    };
  },
  moveEffect: ({ tracks, buses, notes, lastSlot }, change) => {
    const from = stripNamedOrRefused({ tracks, buses }, change.track);
    const fromChain = effectsPlaced(from, lastSlot);
    const { placed } = fromChain;
    const moved = placed[change.place];
    if (moved === undefined) throw `nothing was changed: ${stripWords({ tracks, buses }, from)} has no effect in place ${change.place + 1}.`;
    const onto = stripNamedOrRefused({ tracks, buses }, change.to);
    if (onto === from && change.place === placed.length - 1) throw `nothing was changed: the effect is already last on ${stripWords({ tracks, buses }, from)}.`;
    const left = withStripChanged({ tracks, buses }, from, effectLists(withoutPlace(placed, change.place)));
    const ontoNow = stripNamedOrRefused(left, change.to);
    const ontoChain = effectsPlaced(ontoNow, fromChain.lastSlot);
    return {
      ...withStripChanged(left, ontoNow, effectLists([...ontoChain.placed, moved])),
      notes,
      lastSlot: ontoChain.lastSlot,
      line: `Moved the effect "${moved.effect}" from place ${change.place + 1} on ${stripWords({ tracks, buses }, from)} to place ${ontoChain.placed.length + 1} on ${stripWords({ tracks, buses }, onto)}`,
    };
  },
  switchEffect: ({ tracks, buses, notes, lastSlot }, change) => {
    const effected = stripNamedOrRefused({ tracks, buses }, change.track);
    const chain = effectsPlaced(effected, lastSlot);
    const { placed } = chain;
    const switched = placed[change.place];
    if (switched === undefined) throw `nothing was changed: ${stripWords({ tracks, buses }, effected)} has no effect in place ${change.place + 1}.`;
    const word = change.on ? "on" : "off";
    if (switched.on === change.on) throw `nothing was changed: the effect "${switched.effect}" in place ${change.place + 1} on ${stripWords({ tracks, buses }, effected)} is already ${word}.`;
    return {
      ...withStripChanged({ tracks, buses }, effected, effectLists(placed.map((each, at) => (at === change.place ? { ...each, on: change.on } : each)))),
      notes,
      lastSlot: chain.lastSlot,
      line: `Switched ${word} the effect "${switched.effect}" in place ${change.place + 1} on ${stripWords({ tracks, buses }, effected)}`,
    };
  },
  setSoundSettings: ({ tracks, notes }, change) => {
    const tweaked = trackNamedOrRefused(tracks, change.track);
    if (tweaked.plugin !== null) throw `nothing was changed: the track "${change.track}" plays the plugin "${tweaked.plugin}" in place of its built-in sound`;
    if (tweaked.soundSettings === null) throw `nothing was changed: "${change.track}" has no sound settings`;
    return { tracks, notes, line: `Sound settings of "${change.track}": ${change.settings}` };
  },
  setPluginControls: ({ tracks, buses, notes }, change) => {
    const played = stripNamedOrRefused({ tracks, buses }, change.track);
    const plugin = change.place === 0 ? ("plugin" in played ? played.plugin : null) : played.effects[change.place - 1];
    if (plugin === null || plugin === undefined) throw `nothing was changed: "${change.track}" has no plugin in place ${change.place}.`;
    return { tracks, notes, line: `Controls of "${plugin}" on "${change.track}": ${change.controls}` };
  },
  addBus: ({ tracks, buses, notes }, change) => {
    const name = change.name ?? firstFreeBusName(buses);
    return { ...withBusMade({ tracks, buses }, name), notes, line: `Made the bus "${name}"` };
  },
  renameBus: ({ tracks, notes }, change) => ({ tracks, notes, line: `Renamed the bus "${change.bus}" to "${change.name}"` }),
  deleteBus: ({ tracks, notes }, change) => ({ tracks, notes, line: `Deleted the bus "${change.bus}"` }),
  route: ({ tracks, buses, notes }, change) => {
    const routed = trackNamedOrRefused(tracks, change.track);
    const onto = change.to === "" ? null : busNamedOrRefused(buses, change.to);
    const to = onto === null ? "Master" : `the bus "${onto.name}"`;
    return { tracks: tracks.map((t) => (t === routed ? { ...t, outputBus: onto?.id ?? null } : t)), notes, line: `"${change.track}" goes to ${to}` };
  },
  setSend: ({ tracks, buses, notes }, change) => {
    const from = stripNamedOrRefused({ tracks, buses }, change.track);
    const to = busNamedOrRefused(buses, change.to);
    const sends = `"${change.track}" sends ${change.amount}% to the bus "${to.name}"`;
    const was = from.sends.find((send) => send.busId === to.id);
    if (was === undefined) {
      if (!from.busesItMaySendTo.includes(to.id)) throw `nothing was changed: "${change.track}" cannot send to "${to.name}"`;
      const sent = { sends: [...from.sends, { busId: to.id, amount: change.amount, curve: [] }], busesItMaySendTo: from.busesItMaySendTo.filter((bus) => bus !== to.id) };
      return { ...withStripChanged({ tracks, buses }, from, sent), notes, line: sends };
    }
    if (was.amount === change.amount) throw `nothing was changed: "${change.track}" already sends ${change.amount}% to "${to.name}"`;
    const changed = { sends: from.sends.map((send) => (send === was ? { ...send, amount: change.amount } : send)) };
    return { ...withStripChanged({ tracks, buses }, from, changed), notes, line: `${sends} (it sent ${was.amount}%)` };
  },
  removeSend: ({ tracks, buses, notes }, change) => {
    const from = stripNamedOrRefused({ tracks, buses }, change.track);
    const to = busNamedOrRefused(buses, change.to);
    const was = from.sends.find((send) => send.busId === to.id);
    if (was === undefined) throw `nothing was changed: "${change.track}" sends nothing to "${to.name}"`;
    const taken = { sends: from.sends.filter((send) => send !== was), busesItMaySendTo: [...from.busesItMaySendTo, to.id] };
    return { ...withStripChanged({ tracks, buses }, from, taken), notes, line: `"${change.track}" no longer sends to the bus "${to.name}" (it sent ${was.amount}%)` };
  },
};

type WholeSetting = Exclude<CurveSetting, "control">;

type WholePoint = Omit<PointAsked, "value"> & { value: number };

const wholesOf = (points: readonly PointAsked[]): WholePoint[] => points.map((point) => ({ ...point, value: Number(point.value) }));

function knobCurveCarded({ tracks, notes, ticksPerBar, ticksPerBeat }: TrackLists, change: { track: string; to: string; place: number; points: readonly PointAsked[] }): TracksChanged {
  const strip = change.track === "" ? "the master" : `"${change.track}"`;
  const said = change.points.map((point) => {
    const typed = positionTyped(point.at, { ticksPerBar, ticksPerBeat }, Number.MAX_SAFE_INTEGER);
    return `${point.value} at ${"refused" in typed ? point.at : positionText(typed.tick, { ticksPerBar, ticksPerBeat })}`;
  });
  return { tracks, notes, line: `${change.to} curve of effect ${change.place} on ${strip}: ${said.join(" → ")}` };
}

const CURVE_RANGES: Readonly<Record<WholeSetting, readonly [number, number]>> = {
  volume: [0, 100],
  pan: [-HARD_SIDE, HARD_SIDE],
  master_volume: [0, 100],
  send: [0, MOST_SENT],
};

const CURVE_NAMES: Readonly<Record<WholeSetting, string>> = { volume: "volume", pan: "pan", master_volume: "master volume", send: "send" };

const TRACK_CURVES: Readonly<Record<Exclude<WholeSetting, "master_volume" | "send">, "volumeCurve" | "panCurve">> = {
  volume: "volumeCurve",
  pan: "panCurve",
};

const curveValueInWords = (setting: WholeSetting, value: number) =>
  setting === "pan" ? panInWords(value) : `${value}%`;

const curveOf = (setting: WholeSetting, track: string, to: string) => {
  if (setting === "master_volume") return "master volume curve";
  if (setting === "send") return `send to "${to}" curve on "${track}"`;
  return `${CURVE_NAMES[setting]} curve on "${track}"`;
};

type CurveEdited = { points: CurvePoint[]; line: string };

function curveEdited(
  { tracks, buses, notes, ticksPerBar, ticksPerBeat, masterVolumeCurve }: TrackLists,
  change: { track: string; setting: WholeSetting; to: string },
  edit: (curve: readonly CurvePoint[], meter: Meter) => CurveEdited,
): TracksChanged {
  const meter = { ticksPerBar, ticksPerBeat };
  if (change.setting === "master_volume") {
    const { points, line } = edit(masterVolumeCurve, meter);
    return { tracks, notes, line, masterVolumeCurve: points };
  }
  if (change.setting === "send") {
    const from = stripNamedOrRefused({ tracks, buses }, change.track);
    const to = busNamedOrRefused(buses, change.to);
    const sent = from.sends.find((send) => send.busId === to.id);
    if (sent === undefined) throw `nothing was changed: "${change.track}" sends nothing to "${to.name}"`;
    const { points, line } = edit(sent.curve, meter);
    return { ...withStripChanged({ tracks, buses }, from, { sends: from.sends.map((send) => (send === sent ? { ...send, curve: points } : send)) }), notes, line };
  }
  const curving = trackNamedOrRefused(tracks, change.track);
  const curve = TRACK_CURVES[change.setting];
  const { points, line } = edit(curving[curve], meter);
  if (points.length === 0 && curving[curve].length === 0) throw "nothing was changed: the track is already as asked";
  return { tracks: tracks.map((t) => (t === curving ? { ...t, [curve]: points } : t)), notes, line };
}

const curveCard = (whose: string, what: string) => {
  return `${whose[0].toUpperCase()}${whose.slice(1)}: ${what}`;
};

const wholeOf = (setting: WholeSetting, value: number) => Math.round(setting === "volume" ? value * 100 : value);

const pointSaid = (setting: WholeSetting, whole: number, tick: number, meter: Meter) => `${curveValueInWords(setting, whole)} at ${positionText(tick, meter)}`;

const whichWayBent = (bend: number) => `${bend > 0 ? "up" : "down"} ${Math.abs(bend)}%`;

const rampSaid = (bend: number) => (bend === 0 ? "" : ` (ramp bent ${whichWayBent(bend)})`);

const pointBentSaid = (setting: WholeSetting, point: WholePoint, tick: number, meter: Meter) => `${pointSaid(setting, point.value, tick, meter)}${rampSaid(point.bend)}`;

const asCurvePoint = (setting: WholeSetting, point: WholePoint, tick: number): CurvePoint =>
  point.bend === 0 ? { tick, value: curveValueOf(setting, point.value) } : { tick, value: curveValueOf(setting, point.value), bend: point.bend / 100 };

function tickAsked(setting: WholeSetting, point: WholePoint, meter: Meter): number {
  const typed = positionTyped(point.at, meter, Number.MAX_SAFE_INTEGER);
  if ("refused" in typed) throw `nothing was changed: a point's at is a moment written bar.beat.tick (got "${point.at}")`;
  const [least, most] = CURVE_RANGES[setting];
  if (point.value < least || point.value > most) {
    throw `nothing was changed: a ${CURVE_NAMES[setting]} curve's values are whole numbers from ${least} to ${most} (got ${point.value} at ${positionText(typed.tick, meter)})`;
  }
  return typed.tick;
}

const curveValueOf = (setting: WholeSetting, whole: number) => (setting === "volume" ? whole / 100 : whole);

function curveWritten(before: readonly CurvePoint[], setting: WholeSetting, whose: string, points: readonly WholePoint[], meter: Meter): CurveEdited {
  if (points.length === 0) return { points: [], line: `Cleared the ${whose}` };
  const written = points.map((point) => asCurvePoint(setting, point, tickAsked(setting, point, meter)));
  const [first, last] = [written[0].tick, written[written.length - 1].tick];
  const replaced = before.filter((point) => point.tick >= first && point.tick <= last);
  const said = points.map((point, at) => pointBentSaid(setting, point, written[at].tick, meter)).join(" → ");
  const inPlaceOf = replaced.length === 0 ? "" : `, in place of ${replaced.map((point) => pointSaid(setting, wholeOf(setting, point.value), point.tick, meter)).join(" and ")}`;
  return {
    points: [...before.filter((point) => point.tick < first), ...written, ...before.filter((point) => point.tick > last)],
    line: curveCard(whose, `${said}${inPlaceOf}`),
  };
}

function pointChanged(before: readonly CurvePoint[], setting: WholeSetting, whose: string, points: readonly WholePoint[], meter: Meter): CurveEdited {
  const [from, to] = points;
  const fromTick = tickAsked(setting, from, meter);
  const place = before.findIndex((point) => point.tick === fromTick && wholeOf(setting, point.value) === from.value);
  const was = pointSaid(setting, from.value, fromTick, meter);
  if (place < 0) throw `nothing was changed: the ${whose} has no point of ${was}`;
  const others = before.filter((_, at) => at !== place);
  if (to === undefined) return { points: others, line: curveCard(whose, `deleted ${was}`) };
  const moved = asCurvePoint(setting, to, tickAsked(setting, to, meter));
  const seen: PointChangeSeen = {
    bentOnly: moved.tick === fromTick && to.value === from.value,
    straightened: to.bend === 0 && (before[place].bend ?? 0) !== 0,
    bend: to.bend,
  };
  const what = pointChangeSaid(was, pointBentSaid(setting, to, moved.tick, meter), seen);
  return { points: [...others, moved].sort((a, b) => a.tick - b.tick), line: curveCard(whose, what) };
}

interface PointChangeSeen {
  bentOnly: boolean;
  straightened: boolean;
  bend: number;
}

function pointChangeSaid(was: string, pointNowSaid: string, { bentOnly, straightened, bend }: PointChangeSeen): string {
  if (!bentOnly) return `moved ${was} to ${pointNowSaid}${straightened ? ", its ramp straightened" : ""}`;
  if (bend === 0) return `straightened the ramp from ${was}`;
  return `bent the ramp from ${was} ${whichWayBent(bend)}`;
}

function changeTracks(before: TrackLists, change: TrackChange): TracksChanged {
  const applyChange = trackChanges[change.type] as (before: TrackLists, change: TrackChange) => TracksChanged;
  return applyChange(before, change);
}

const keyLine = (key: KeyChoice) => `Key → root ${key.root}, ${key.scale}`;

interface CycleSet {
  cycleStartBar: number;
  cycleEndBar: number;
  cycleStartBeat: number | null;
  cycleEndBeat: number | null;
}

const setsACycle = (settings: ProjectSettings): settings is ProjectSettings & CycleSet =>
  settings.cycleStartBar !== null && settings.cycleEndBar !== null;

const cycleBeatsWords = ({ cycleStartBeat, cycleEndBeat }: CycleSet) =>
  cycleStartBeat === null && cycleEndBeat === null ? "" : ` beats ${cycleStartBeat ?? 0} to ${cycleEndBeat ?? 0}`;

const cycleLine = (cycle: CycleSet) => `Cycle → bars ${cycle.cycleStartBar} to ${cycle.cycleEndBar}${cycleBeatsWords(cycle)}`;

const FIRST_BEAT = 1;

function cycleRangeOf(
  { cycleStartBar, cycleEndBar, cycleStartBeat, cycleEndBeat }: CycleSet,
  { ticksPerBar, ticksPerBeat }: Pick<ProjectView, "ticksPerBar" | "ticksPerBeat">,
) {
  const barStart = (bar: number) => (bar - 1) * ticksPerBar;
  const startTick = barStart(cycleStartBar) + ((cycleStartBeat ?? FIRST_BEAT) - 1) * ticksPerBeat;
  if (cycleEndBeat === null) return { startTick, endTick: cycleEndBar * ticksPerBar };
  return { startTick, endTick: barStart(cycleEndBar) + cycleEndBeat * ticksPerBeat };
}

const tracksCopied = (project: ProjectView, copy: BarsCopy) => (copy.track === null ? project.tracks.map((t) => t.name) : [copy.toTrack ?? copy.track]);

function copiesOfTheSelection(project: ProjectView, copy: NotesCopy): Omit<ProposalPart, "trackId"> & { trackId: TrackId | null } {
  const selected = project.notes.filter((note) => copy.notes.some((ref) => ref.clipId === note.clipId && ref.noteId === note.noteId));
  const apart = duplicateShift(selected, copy.gridTicks);
  const straightAfter = copy.toStartBar === 0 && copy.toBeat === 0;
  const aimedAt = straightAfter ? Math.min(...selected.map((note) => note.startTick)) + apart : (copy.toStartBar - 1) * project.ticksPerBar + Math.max(copy.toBeat - 1, 0) * project.ticksPerBeat;
  const once = pasteAt(copyOf(selected, copy.gridTicks), aimedAt, copy.gridTicks);
  const added = Array.from({ length: copy.times }, (_, time) => once.map((note) => ({ ...note, startTick: note.startTick + time * apart, lyric: note.lyric ?? "" }))).flat();
  const range = { startTick: Math.min(...added.map((note) => note.startTick)), endTick: Math.max(...added.map((note) => note.startTick + note.durationTicks)) };
  const onto = copy.toTrack === null ? selected[0]?.trackId : idOfTrackNamed(project, copy.toTrack);
  return { trackId: onto ?? null, range, removed: [], added, clips: [] };
}

const copyWrite = (copy: BarsCopy, track: string, into: number | null): NotesWrite => ({
  track,
  startBar: copy.toStartBar,
  endBar: copy.toStartBar,
  notes: "",
  variation: copy.variation,
  into,
  summary: copy.summary,
});

const onOrOff = (on: boolean) => (on ? "on" : "off");

const cycleOnAsked = (settings: ProjectSettings) => settings.cycleOn ?? (setsACycle(settings) ? true : null);

function cycleSwitched(was: boolean, asked: boolean | null): { on: boolean; line: string } | null {
  if (asked === null || asked === was) return null;
  return { on: asked, line: `Cycle ${onOrOff(was)} → ${onOrOff(asked)}` };
}

export const settingsAsked = (changed: Partial<ProjectSettings>): ProjectSettings => ({
  timeSignature: null,
  lengthBars: null,
  cycleStartBar: null,
  cycleEndBar: null,
  cycleStartBeat: null,
  cycleEndBeat: null,
  cycleOn: null,
  tempoBpm: null,
  key: null,
  clearKey: false,
  masterVolume: null,
  ...changed,
});

export const CLAUDE_WAITS = "The user is recording. Say what you would do, and do it once they stop.";

const MIX_SETTINGS: readonly (keyof ProjectSettings)[] = ["masterVolume"];

const settingsOnlyMix = (settings: ProjectSettings) =>
  Object.entries(settingsAsked({})).every(([field, empty]) => MIX_SETTINGS.includes(field as keyof ProjectSettings) || settings[field as keyof ProjectSettings] === empty);

const MIX_TRACK_CHANGES: readonly TrackChange["type"][] = ["setPan", "setGlide", "setCurve"];

const trackChangeOnlyMix = (change: TrackChange) => MIX_TRACK_CHANGES.includes(change.type);

const ALWAYS_LEAVES_THE_NOTES_ALONE: Record<EditCommand["type"], boolean> = {
  addNote: false,
  moveNotes: false,
  resizeNotes: false,
  deleteNotes: false,
  quantiseNotes: false,
  snapNoteEnds: false,
  swingNotes: false,
  setVelocities: false,
  setLyrics: false,
  setLength: true,
  setCycle: true,
  setCycling: true,
  setKey: true,
  renameTrack: true,
  setTrackColour: true,
  setTrackLocked: true,
  setTrackSound: true,
  setTrackPlugin: true,
  addEffect: true,
  removeEffect: true,
  moveEffect: true,
  switchEffect: true,
  setGlideTime: true,
  setTrackPan: true,
  setSoundSettings: true,
  removeTrack: false,
  moveTrack: true,
  setTempo: true,
  setTimeSignature: true,
  setMasterVolume: true,
  splitClip: false,
  renameClip: true,
  deleteClip: false,
  moveClip: false,
  duplicateClip: false,
  resizeClip: false,
  loopClip: false,
  fadeClip: true,
  crossfadeClips: true,
  createClip: false,
  fillGaps: false,
  editCurve: true,
  addSend: true,
  removeSend: true,
  setSend: true,
  renameBus: true,
  removeBus: true,
  routeTrack: true,
  setBusPan: true,
  addSection: true,
  renameSection: true,
  setSectionRange: true,
  removeSection: true,
};

const CLIP_EDITS_THAT_LEAVE_AUDIO_CLIPS_NOTES_ALONE: ReadonlySet<EditCommand["type"]> = new Set(["moveClip", "deleteClip", "duplicateClip", "splitClip", "resizeClip", "loopClip"]);

function commandsOf(step: HandStep): EditCommand[] | null {
  if (step.type === "command") return [step.command];
  if (step.type === "commands") return step.commands;
  return null;
}

const audioClipIds = (project: ProjectView): ReadonlySet<number> =>
  new Set(project.tracks.flatMap((each) => each.clips).filter((clip) => clip.kind !== "midi").map((clip) => clip.id));

function leavesTheNotesAlone(command: EditCommand, audioClips: ReadonlySet<number>): boolean {
  if (CLIP_EDITS_THAT_LEAVE_AUDIO_CLIPS_NOTES_ALONE.has(command.type) && "clipId" in command) {
    return audioClips.has(command.clipId);
  }
  return ALWAYS_LEAVES_THE_NOTES_ALONE[command.type];
}

function keepsAProposalOpen(step: HandStep, project: ProjectView): boolean {
  if (step.type === "duplicateTrack" || step.type === "newBus") return true;
  const commands = commandsOf(step);
  const audioClips = audioClipIds(project);
  return commands !== null && commands.length > 0 && commands.every((command) => leavesTheNotesAlone(command, audioClips));
}

function cannedClipChangeLine(change: ClipChange): string {
  switch (change.type) {
    case "split":
      return `Split the clip on "${change.track}" at bar ${change.bar}`;
    case "rename":
      return `Renamed the clip at bar ${change.bar} of "${change.track}" to "${change.name}"`;
    case "delete":
      return `Deleted the clip at bar ${change.bar} of "${change.track}"`;
    case "move":
      return `Moved the clip at bar ${change.bar} of "${change.track}" to bar ${change.toBar}${change.toTrack === null ? "" : ` of "${change.toTrack}"`}`;
    case "duplicate":
      if (change.toTrack !== null) return `Copied the clip at bar ${change.bar} of "${change.track}" to "${change.toTrack}"${change.toBar === null ? "" : `, bar ${change.toBar}`}`;
      return `Duplicated the clip at bar ${change.bar} of "${change.track}" ${change.toBar === null ? "straight after it" : `to bar ${change.toBar}`}`;
    case "resize":
      return `Resized the clip at bar ${change.bar} of "${change.track}" ${change.startBar === null ? "keeping its start" : `to start at bar ${change.startBar}`} and ${change.endBar === null ? "keeping its end" : `to end at bar ${change.endBar}`}`;
    case "loop":
      return `Looped the clip at bar ${change.bar} of "${change.track}" to bar ${change.endBar}`;
    case "unloop":
      return `Unlooped the clip at bar ${change.bar} of "${change.track}"`;
    case "fade":
      return `The clip at bar ${change.bar} of "${change.track}" ${change.seconds === 0 ? `no longer fades ${change.end}` : `now fades ${change.end} over ${change.seconds} seconds`}`;
    case "crossfade":
      return `The clip at bar ${change.bar} of "${change.track}" ${change.seconds === 0 ? "no longer crossfades" : `now crossfades over ${change.seconds} seconds`}`;
    case "create":
      return `Made an empty clip "${change.name || change.track}" on "${change.track}", bars ${change.startBar} to ${change.endBar}`;
    case "import":
      return `Imported "Vox" onto ${change.track === null ? 'a new audio track "Audio"' : `"${change.track}"`}, bar ${change.bar}`;
  }
}

const NOBODY_LISTENING = () => {};

const NO_OUTSIDE_WORK = { proposal: null, broughtBackFrom: null, settings: [], mixed: [] };

function listenedBy<T>(setEmit: (emit: (value: T) => void) => void) {
  return (callback: (value: T) => void): Unsubscribe => {
    setEmit(callback);
    return () => setEmit(NOBODY_LISTENING);
  };
}

function mixLines({ track, muted, soloed, volumePercent }: MixChange, was: TrackView | undefined): string[] {
  const named = `"${track}"`;
  const wasPercent = Math.round(((was?.volume ?? REST_VOLUME) / REST_VOLUME) * 100);
  return [
    muted === null || muted === was?.muted ? null : `${muted ? "Muted" : "Unmuted"} ${named}`,
    soloed === null || soloed === was?.soloed ? null : `${soloed ? "Soloed" : "Unsoloed"} ${named}`,
    volumePercent === null || volumePercent === wasPercent ? null : `Volume ${named} ${wasPercent}% → ${volumePercent}%`,
  ].filter((line) => line !== null);
}

export const FAKE_HELPER = "/Users/ada/Library/Application Support/com.saw.app/saw-mcp-helper";

export const NO_AI_APPS: AiAppsView = { on: false, notice: null, apps: [], helper: { path: FAKE_HELPER } };

const READY_MADE: Record<string, Arrangement> = { write: "write", mix: "mix" };

const readyMadeNamed = (name: string): Arrangement | null => READY_MADE[name.trim().toLowerCase()] ?? null;

export type FakeLayout = Pick<ProjectView, "toolbarHidden" | "trackHeads" | "othersShown" | "clipsShown" | "soundMenus" | "paneWidths" | "songMapHeight" | "arrangement">;

export const fakeLayoutOf = ({ toolbarHidden, trackHeads, othersShown, clipsShown, soundMenus, paneWidths, songMapHeight, arrangement }: ProjectView): FakeLayout => ({
  toolbarHidden,
  trackHeads,
  othersShown,
  clipsShown,
  soundMenus,
  paneWidths,
  songMapHeight,
  arrangement,
});


export interface FakeHit {
  pad: string;
  seconds: number;
  like?: number;
}

const drawnAt = (of: EffectStrip, place: number) => `${JSON.stringify(of)}:${place}`;

export function sawsReverbControls(size: number, mix: number): EffectControl[] {
  return [
    { id: 0, name: "Size", unit: "", least: 0, most: 100, value: size, rest: 50, valueNames: [], row: 0 },
    { id: 1, name: "Mix", unit: "%", least: 0, most: 100, value: mix, rest: 40, valueNames: [], row: 0 },
  ];
}

export const WOBBLE_RATES = ["Off", "1/1", "1/2", "1/4", "1/8", "1/16", "1/4T", "1/8T", "1/16T", "1/8."];
export const WOBBLE_SHAPES = ["Sine", "Triangle", "Saw down", "Square"];
const STILL: readonly [number, number, number] = [0, 50, 0];

export function sawsFilterControls(mode: number, cutoff: number, resonance: number, [rate, depth, shape] = STILL): EffectControl[] {
  return [
    { id: 0, name: "Mode", unit: "", least: 0, most: 2, value: mode, rest: 0, valueNames: ["Low-pass", "Band-pass", "High-pass"], row: 0 },
    { id: 1, name: "Cutoff", unit: "Hz", least: 20, most: 20000, value: cutoff, rest: 20000, valueNames: [], row: 0 },
    { id: 2, name: "Resonance", unit: "", least: 0, most: 100, value: resonance, rest: 0, valueNames: [], row: 0 },
    { id: 3, name: "Wobble Rate", unit: "", least: 0, most: WOBBLE_RATES.length - 1, value: rate, rest: 0, valueNames: WOBBLE_RATES, row: 1 },
    { id: 4, name: "Wobble Depth", unit: "", least: 0, most: 100, value: depth, rest: 50, valueNames: [], row: 1 },
    { id: 5, name: "Wobble Shape", unit: "", least: 0, most: WOBBLE_SHAPES.length - 1, value: shape, rest: 0, valueNames: WOBBLE_SHAPES, row: 1 },
  ];
}

export const knobsOf = (controls: readonly EffectControl[], curves: Readonly<Record<number, CurvePoint[]>> = {}): KnobView[] =>
  controls.map(({ id, name, unit, least, most, valueNames, value }) => ({ id, name, unit, least, most, logarithmic: unit === "Hz", valueNames, value, offered: true, curve: curves[id] ?? [] }));

export const knobNotOffered = (id: number, curve: CurvePoint[]): KnobView => ({ id, name: "", unit: "", least: 0, most: 1, logarithmic: false, valueNames: [], value: 0, offered: false, curve });

export const effectKnobsOf = (
  of: EffectStrip,
  place: number,
  slot: number,
  effect: string,
  controls: readonly EffectControl[],
  curves: Readonly<Record<number, CurvePoint[]>> = {},
): EffectKnobsView => ({ of, place, slot, effect, state: "read", knobs: knobsOf(controls, curves) });

const BUILT_INS_AS_ADDED: ReadonlyMap<string, () => EffectControl[]> = new Map([
  [SAWS_REVERB, () => sawsReverbControls(50, 40)],
  [SAWS_FILTER, () => sawsFilterControls(0, 20000, 0)],
]);

function controlsAsAdded(id: string | undefined): EffectControl[] {
  const asAdded = BUILT_INS_AS_ADDED.get(id ?? "");
  if (asAdded === undefined) throw new Error(`SAW draws no window for ${id ?? "an empty place"}`);
  return asAdded();
}

export const FAKE_BARS_COUNTED_AFRESH = "Nothing moved: the notes, clips and cycle sound where they did, and the bars are counted afresh";

export function withTimeSignature(project: ProjectView, timeSignature: TimeSignature): ProjectView {
  const ticksPerBeat = (FAKE_TICKS_PER_QUARTER * 4) / timeSignature.denominator;
  const ticksPerBar = ticksPerBeat * timeSignature.numerator;
  const lengthBars = Math.ceil(project.lengthTicks / ticksPerBar);
  return { ...project, unsaved: true, timeSignature, ticksPerBeat, ticksPerBar, lengthBars, lengthTicks: lengthBars * ticksPerBar };
}

const CHANGES_THE_FAKE_MAKES: readonly ((project: ProjectView, command: EditCommand) => ProjectView)[] = [
  withSoundSettingsSet,
  withTrackMoved,
  withTrackColourSet,
  withTrackLockedSet,
  withSendsChanged,
  withBusesChanged,
  withSectionsChanged,
];

export function createFakeBridge(project: ProjectView = emptyProject) {
  let transport: TransportView = { playing: false, recording: false, countInBeat: null };
  let afterSteps = project;
  let afterMixing = project;
  let stepsMade = 0;
  let slotsGiven = 0;
  const fake = {
    toggleCalls: 0,
    commands: [] as EditCommand[],
    appliesTheCycle: false,
    respond: (command: EditCommand): EditResult => {
      afterMixing = command.type === "setTimeSignature" ? withTimeSignature(afterMixing, command.timeSignature) : afterMixing;
      afterMixing = CHANGES_THE_FAKE_MAKES.reduce((project, change) => change(project, command), afterMixing);
      afterMixing = fake.appliesTheCycle ? withCycleChanged(afterMixing, command) : afterMixing;
      if (command.type === "setTrackLocked") keepLockedTracksOut();
      return { project: { ...afterMixing, proposal: fake.openProposal }, notes: [] };
    },
    projectCalls: 0,
    undoCalls: 0,
    redoCalls: 0,
    respondHistory: (): EditResult => ({ project: afterMixing, notes: [] }),
    async toggle() {
      fake.toggleCalls += 1;
      reportTransport({ playing: !transport.playing && transport.countInBeat === null, recording: false, countInBeat: null });
    },
    recordCalls: [] as number[],
    recordCountIns: [] as boolean[],
    countsIn(beat: number) {
      reportTransport({ playing: false, recording: false, countInBeat: beat });
    },
    micNamed: "Built-in Microphone" as string | null,
    async record(trackId: number, countIn: boolean): Promise<RecordAnswer> {
      fake.recordCalls.push(trackId);
      fake.recordCountIns.push(countIn);
      const showing = afterMixing.tracks.find((track) => track.id === trackId);
      const hums = afterMixing.recordInput === "voice" && showing !== undefined && showing.sound !== "audio";
      if (hums && fake.micNamed === null) return "noMicrophone";
      reportTransport({ playing: true, recording: true, countInBeat: null });
      return "recording";
    },
    recordInputCalls: [] as RecordInput[],
    async setRecordInput(input: RecordInput): Promise<ProjectView> {
      fake.recordInputCalls.push(input);
      afterMixing = { ...afterMixing, unsaved: true, recordInput: input };
      return afterMixing;
    },
    keySnapCalls: [] as boolean[],
    async setKeySnap(on: boolean): Promise<ProjectView> {
      fake.keySnapCalls.push(on);
      afterMixing = { ...afterMixing, unsaved: true, keySnap: on };
      return afterMixing;
    },
    metronomeCalls: [] as boolean[],
    async setMetronome(on: boolean): Promise<ProjectView> {
      fake.metronomeCalls.push(on);
      afterMixing = { ...afterMixing, unsaved: true, metronomeOn: on };
      return afterMixing;
    },
    countInCalls: [] as boolean[],
    async setCountIn(on: boolean): Promise<ProjectView> {
      fake.countInCalls.push(on);
      afterMixing = { ...afterMixing, unsaved: true, countInOn: on };
      return afterMixing;
    },
    recordSnapCalls: [] as boolean[],
    async setRecordSnap(on: boolean): Promise<ProjectView> {
      fake.recordSnapCalls.push(on);
      afterMixing = { ...afterMixing, unsaved: true, recordSnap: on };
      return afterMixing;
    },
    lensCalls: [] as ProjectLens[],
    async setLens(lens: ProjectLens): Promise<ProjectView> {
      fake.lensCalls.push(lens);
      afterMixing = { ...afterMixing, unsaved: true, lens };
      return afterMixing;
    },
    wordStresses: {} as Record<string, Record<string, string>>,
    wordStressListTrouble: null as StressListTrouble | null,
    async wordStressesKept(language: string): Promise<Record<string, string>> {
      if (fake.wordStressListTrouble !== null && fake.wordStressListTrouble.cause !== "unwritable") throw fake.wordStressListTrouble;
      return { ...fake.wordStresses[language] };
    },
    keepWordStressesCalls: [] as { language: string; stresses: Record<string, string> }[],
    async keepWordStresses(language: string, stresses: Record<string, string>): Promise<void> {
      fake.keepWordStressesCalls.push({ language, stresses });
      if (fake.wordStressListTrouble !== null) throw fake.wordStressListTrouble;
      fake.wordStresses = { ...fake.wordStresses, [language]: { ...stresses, ...fake.wordStresses[language] } };
    },
    startNewWordStressListCalls: 0,
    damagedWordStressListKeptAs: "word-stresses.damaged-2026-12-23.json",
    async startNewWordStressList(): Promise<string | null> {
      fake.startNewWordStressListCalls += 1;
      const trouble = fake.wordStressListTrouble;
      if (trouble === null || trouble.cause === "unwritable") return null;
      if (trouble.cause === "newer") throw `${trouble.why}, so it is left as it is`;
      if (trouble.cause === "no_folder") throw trouble.why;
      fake.wordStressListTrouble = null;
      fake.wordStresses = {};
      return fake.damagedWordStressListKeptAs;
    },
    changeWordStressesCalls: [] as { language: string; change: WordStressChange }[],
    wordStressChangeRefused: null as string | null,
    async changeWordStresses(language: string, change: WordStressChange): Promise<Record<string, string>> {
      fake.changeWordStressesCalls.push({ language, change });
      if (fake.wordStressListTrouble !== null) throw fake.wordStressListTrouble;
      if (fake.wordStressChangeRefused !== null) throw fake.wordStressChangeRefused;
      const words = { ...fake.wordStresses[language] };
      if (change.action === "clear") {
        fake.wordStresses = { ...fake.wordStresses, [language]: {} };
        return {};
      }
      if (change.action === "remove") delete words[change.word];
      else {
        const typed = wordStressTyped(change.word, change.stresses);
        if ("refused" in typed) throw typed.refused;
        words[typed.word] = typed.stresses;
      }
      fake.wordStresses = { ...fake.wordStresses, [language]: words };
      return { ...words };
    },
    savedLensesKept: { lenses: [], trouble: null } as SavedLensesRead,
    async savedLenses(): Promise<SavedLensesRead> {
      return structuredClone(fake.savedLensesKept);
    },
    keepSavedLensesCalls: [] as LensBlend[][],
    async keepSavedLenses(lenses: LensBlend[]): Promise<void> {
      fake.keepSavedLensesCalls.push(lenses);
      if (fake.savedLensesKept.trouble !== null) throw new Error(fake.savedLensesKept.trouble.said);
      fake.savedLensesKept = { lenses: structuredClone(lenses), trouble: null };
    },
    startNewSavedLensesCalls: 0,
    async startNewSavedLenses(): Promise<void> {
      fake.startNewSavedLensesCalls += 1;
      if (fake.savedLensesKept.trouble?.cause !== "damaged") throw new Error(fake.savedLensesKept.trouble?.said ?? "nothing to start anew");
      fake.savedLensesKept = { lenses: [], trouble: null };
    },
    stressOverrideCalls: [] as { language: string; word: string; stresses: string }[],
    async setStressOverride(language: string, word: string, stresses: string): Promise<ProjectView> {
      fake.stressOverrideCalls.push({ language, word, stresses });
      afterMixing = { ...afterMixing, unsaved: true, stressOverrides: withWord(afterMixing.stressOverrides, language, word, stresses) };
      return afterMixing;
    },
    syllableSplitCalls: [] as { language: string; word: string; syllables: string }[],
    async setSyllableSplit(language: string, word: string, syllables: string): Promise<ProjectView> {
      fake.syllableSplitCalls.push({ language, word, syllables });
      if (!isSyllableSplitTheCoreKeeps(word, syllables)) throw new Error(`"${syllables}" cannot be the syllables of "${word}"`);
      afterMixing = { ...afterMixing, unsaved: true, syllableSplits: withWord(afterMixing.syllableSplits, language, word, syllables) };
      return afterMixing;
    },
    wordWayCalls: [] as { language: string; word: string; sounds: string }[],
    async setWordWay(language: string, word: string, sounds: string): Promise<ProjectView> {
      fake.wordWayCalls.push({ language, word, sounds });
      afterMixing = { ...afterMixing, unsaved: true, wordWays: withWord(afterMixing.wordWays, language, word, sounds) };
      return afterMixing;
    },
    placeStressCalls: [] as { place: PlaceRef; language: string; word: string; stresses: string }[],
    async setPlaceStress(place: PlaceRef, language: string, word: string, stresses: string): Promise<ProjectView> {
      fake.placeStressCalls.push({ place, language, word, stresses });
      const at = (mark: PlaceRef) => mark.trackId === place.trackId && mark.clipId === place.clipId && mark.noteId === place.noteId;
      if (!afterMixing.notes.some(at)) throw new Error("No note on that track starts a sung word there");
      const others = afterMixing.placeStresses.filter((mark) => !at(mark));
      const marked = stresses === "" ? others : [...others, { ...place, language, word, stresses }];
      afterMixing = { ...afterMixing, unsaved: true, placeStresses: marked };
      return afterMixing;
    },
    clipsShownCalls: [] as boolean[],
    async setClipsShown(shown: boolean): Promise<ProjectView> {
      fake.clipsShownCalls.push(shown);
      afterMixing = { ...afterMixing, unsaved: true, clipsShown: shown };
      return afterMixing;
    },
    paneWidthsCalls: [] as PaneWidths[],
    async setPaneWidths(widths: PaneWidths): Promise<ProjectView> {
      fake.paneWidthsCalls.push(widths);
      const kept = { trackList: withinLimits("trackList", widths.trackList), chat: withinLimits("chat", widths.chat) };
      const changed = kept.trackList !== afterMixing.paneWidths.trackList || kept.chat !== afterMixing.paneWidths.chat;
      afterMixing = { ...afterMixing, unsaved: afterMixing.unsaved || changed, paneWidths: kept };
      return afterMixing;
    },
    songMapHeightCalls: [] as number[],
    async setSongMapHeight(height: number): Promise<ProjectView> {
      fake.songMapHeightCalls.push(height);
      const kept = withinLimits("songMap", height);
      afterMixing = { ...afterMixing, unsaved: afterMixing.unsaved || kept !== afterMixing.songMapHeight, songMapHeight: kept };
      return afterMixing;
    },
    soundMenusCalls: [] as boolean[],
    async setSoundMenus(shown: boolean): Promise<ProjectView> {
      fake.soundMenusCalls.push(shown);
      afterMixing = { ...afterMixing, unsaved: true, soundMenus: shown };
      return afterMixing;
    },
    gridCalls: [] as number[],
    async setGrid(ticks: number): Promise<ProjectView> {
      fake.gridCalls.push(ticks);
      afterMixing = { ...afterMixing, unsaved: true, gridTicks: ticks };
      return afterMixing;
    },
    toolbarHiddenCalls: [] as ToolbarHidden[],
    async setToolbarHidden(hidden: ToolbarHidden): Promise<ProjectView> {
      fake.toolbarHiddenCalls.push(hidden);
      afterMixing = { ...afterMixing, unsaved: true, toolbarHidden: hidden };
      return afterMixing;
    },
    settingTrackHeadsCalls: [] as TrackHeads[],
    trackHeadsRefusal: null as string | null,
    async setTrackHeads(heads: TrackHeads): Promise<ProjectView> {
      fake.settingTrackHeadsCalls.push(heads);
      if (fake.trackHeadsRefusal !== null) throw new Error(fake.trackHeadsRefusal);
      afterMixing = { ...afterMixing, unsaved: true, trackHeads: heads };
      return afterMixing;
    },
    ticked: [] as TrackHeads[],
    async tickTrackHeads(heads: TrackHeads): Promise<void> {
      fake.ticked.push(heads);
    },
    trackHeadChosenListeners: new Set<(part: TrackHeadPart) => void>(),
    onTrackHeadChosen(callback: (part: TrackHeadPart) => void) {
      fake.trackHeadChosenListeners.add(callback);
      return () => {
        fake.trackHeadChosenListeners.delete(callback);
      };
    },
    chooseTrackHeadFromMenu(part: TrackHeadPart) {
      fake.trackHeadChosenListeners.forEach((listener) => listener(part));
    },
    trackMenuLooks: [] as TrackMenuLook[],
    async showTrackMenu(look: TrackMenuLook): Promise<void> {
      fake.trackMenuLooks.push(look);
    },
    trackMenuListeners: new Set<(choice: TrackMenuChoice) => void>(),
    onTrackMenuChosen(callback: (choice: TrackMenuChoice) => void) {
      fake.trackMenuListeners.add(callback);
      return () => {
        fake.trackMenuListeners.delete(callback);
      };
    },
    chooseFromTheTrackMenu(choice: TrackMenuChoice) {
      fake.trackMenuListeners.forEach((listener) => listener(choice));
    },
    savedLayouts: [] as { name: string; layout: FakeLayout }[],
    savingLayoutCalls: [] as string[],
    async saveLayoutAs(name: string): Promise<void> {
      fake.savingLayoutCalls.push(name);
      const trimmed = name.trim();
      if (trimmed === "") throw new Error("nothing was changed: a layout needs a name.");
      if (readyMadeNamed(trimmed) !== null) throw new Error(`nothing was changed: "${trimmed}" is one of SAW’s own layouts, "Write" and "Mix": choose another name.`);
      const taken = fake.savedLayouts.find((saved) => saved.name.toLowerCase() === trimmed.toLowerCase());
      if (taken) throw new Error(`nothing was changed: a layout is already named "${taken.name}": choose another name, or use View ▸ Layouts ▸ Update Layout to change it.`);
      fake.savedLayouts = [...fake.savedLayouts, { name: trimmed, layout: fakeLayoutOf(afterMixing) }];
    },
    async updateLayout(name: string): Promise<void> {
      const saved = fake.savedLayouts.find((each) => each.name.toLowerCase() === name.trim().toLowerCase());
      if (!saved) throw new Error(`nothing was changed: no layout is named "${name}".`);
      fake.savedLayouts = fake.savedLayouts.map((each) => (each === saved ? { ...each, layout: fakeLayoutOf(afterMixing) } : each));
    },
    async deleteLayout(name: string): Promise<void> {
      const kept = fake.savedLayouts.filter((each) => each.name.toLowerCase() !== name.trim().toLowerCase());
      if (kept.length === fake.savedLayouts.length) throw new Error(`nothing was changed: no layout is named "${name}".`);
      fake.savedLayouts = kept;
    },
    applyingLayoutCalls: [] as string[],
    async applyLayout(name: string): Promise<ProjectView> {
      fake.applyingLayoutCalls.push(name);
      const readyMade = readyMadeNamed(name);
      if (readyMade !== null) return fake.setArrangement(readyMade);
      const saved = fake.savedLayouts.find((each) => each.name.toLowerCase() === name.trim().toLowerCase());
      if (!saved) {
        const names = fake.savedLayouts.map((each) => `"${each.name}"`).join(", ");
        throw new Error(`nothing was changed: no layout is named "${name}". SAW’s own are "Write" and "Mix"; the saved layouts are: ${names}.`);
      }
      afterMixing = { ...afterMixing, ...saved.layout, unsaved: true };
      return afterMixing;
    },
    layoutChosenListeners: new Set<(chosen: LayoutChosen) => void>(),
    onLayoutChosen(callback: (chosen: LayoutChosen) => void) {
      fake.layoutChosenListeners.add(callback);
      return () => {
        fake.layoutChosenListeners.delete(callback);
      };
    },
    chooseLayoutFromMenu(chosen: LayoutChosen) {
      fake.layoutChosenListeners.forEach((listener) => listener(chosen));
    },
    arrangementCalls: [] as Arrangement[],
    async setArrangement(arrangement: Arrangement): Promise<ProjectView> {
      fake.arrangementCalls.push(arrangement);
      afterMixing = { ...afterMixing, arrangement };
      return afterMixing;
    },
    arrangementChosenListeners: new Set<(arrangement: Arrangement) => void>(),
    onArrangementChosen(callback: (arrangement: Arrangement) => void) {
      fake.arrangementChosenListeners.add(callback);
      return () => {
        fake.arrangementChosenListeners.delete(callback);
      };
    },
    chooseArrangementFromMenu(arrangement: Arrangement) {
      fake.arrangementChosenListeners.forEach((listener) => listener(arrangement));
    },
    gridSteps: [] as number[],
    async setGridStep(step: number): Promise<void> {
      fake.gridSteps.push(step);
    },
    async micName(): Promise<string | null> {
      return fake.micNamed;
    },
    dictationAnswer: "listening" as DictationAnswer,
    dictationStarts: 0,
    dictationStops: 0,
    dictating: false,
    async startDictation(): Promise<DictationAnswer> {
      fake.dictationStarts += 1;
      const answer = transport.recording ? "recording" : fake.dictationAnswer;
      fake.dictating = answer === "listening";
      return answer;
    },
    async stopDictation() {
      fake.dictationStops += 1;
      fake.dictating = false;
    },
    hears: (_words: string) => {},
    onDictationHeard: listenedBy<string>((emit) => {
      fake.hears = (words) => {
        if (fake.dictating) emit(words);
      };
    }),
    endsDictation: (_why: DictationEnded) => {},
    onDictationEnded: listenedBy<DictationEnded>((emit) => {
      fake.endsDictation = (why) => {
        fake.dictating = false;
        emit(why);
      };
    }),
    seekCalls: [] as number[],
    async seek(tick: number) {
      fake.seekCalls.push(tick);
    },
    auditions: [] as number[],
    async auditionPad(pitch: number) {
      fake.auditions.push(pitch);
    },
    tracksShowing: [] as (number | null)[],
    async trackShowing(trackId: number | null) {
      fake.tracksShowing.push(trackId);
    },
    keyboardsOpened: [] as KeyboardName[],
    async keyboards(): Promise<KeyboardName[]> {
      return fake.keyboardsOpened;
    },
    async getProject() {
      fake.projectCalls += 1;
      return project;
    },
    leavingForNewLettingUnsavedGo: [] as boolean[],
    async leavingForNew(unsavedLetGo: boolean): Promise<void> {
      fake.leavingForNewLettingUnsavedGo.push(unsavedLetGo);
    },
    newProjectCalls: [] as TimeSignature[],
    noticeOnNew: null as string | null,
    async newProject(meter: TimeSignature): Promise<OpenedProject | AskFirst> {
      fake.newProjectCalls.push(meter);
      const changedLate = fake.changedLateSoAskFirst.shift();
      if (changedLate) return { askFirst: changedLate };
      fake.reopenForgone = true;
      anotherProjectSwappedIn();
      savedIn(null);
      reportStopped();
      forgetProposals();
      const ticksPerBeat = (960 * 4) / meter.denominator;
      const ticksPerBar = ticksPerBeat * meter.numerator;
      const made = {
        ...emptyProject,
        timeSignature: meter,
        ticksPerBeat,
        ticksPerBar,
        lengthBars: 4,
        lengthTicks: 4 * ticksPerBar,
        cycleRange: { startTick: 0, endTick: 4 * ticksPerBar },
      };
      return { project: made, name: null, notice: fake.noticeOnNew };
    },
    demoCalls: 0,
    demo: {
      ...emptyProject,
      tempoBpm: 110,
      notes: [{ clipId: 1, noteId: 1, trackId: 1, pitch: 57, startTick: 0, durationTicks: 420, velocity: 100, lyric: "" }],
    } as ProjectView,
    async newFromDemo(): Promise<OpenedProject | AskFirst> {
      fake.demoCalls += 1;
      const changedLate = fake.changedLateSoAskFirst.shift();
      if (changedLate) return { askFirst: changedLate };
      fake.reopenForgone = true;
      anotherProjectSwappedIn();
      savedIn(null);
      reportStopped();
      forgetProposals();
      return { project: fake.demo, name: null, notice: fake.noticeOnNew };
    },
    savedAs: null as string | null,
    async projectName(): Promise<string | null> {
      return fake.savedAs;
    },
    saveCalls: [] as boolean[],
    nameInSavePanel: "My Song" as string | null,
    refuseSave: null as string | null,
    afterSave: { ...project, unsaved: false } as ProjectView,
    saveGate: null as Promise<void> | null,
    async saveProject(saveAs: boolean): Promise<NamedProject | null> {
      fake.saveCalls.push(saveAs);
      if (fake.saveGate) await fake.saveGate;
      const name = saveAs || fake.savedAs === null ? fake.nameInSavePanel : fake.savedAs;
      if (name === null) return null;
      if (fake.refuseSave !== null) throw fake.refuseSave;
      savedIn(name);
      return { name, project: fake.afterSave };
    },
    chats: {} as Record<string, SavedChatEntry[]>,
    lyricsIn: {} as Record<string, LyricsCard[]>,
    copied: [] as string[],
    async copyText(text: string): Promise<void> {
      fake.copied.push(text);
    },
    async loadLyrics(): Promise<LyricsCard[]> {
      return fake.readFromTheChatFile(fake.lyricsIn, []);
    },
    summariesIn: {} as Record<string, ChatSummary | null>,
    async loadChatSummary(): Promise<ChatSummary | null> {
      return fake.readFromTheChatFile(fake.summariesIn, null);
    },
    keptIn: {} as Record<string, KeptInTheChatFile>,
    chatSaves: [] as SavedChatEntry[][],
    conversationWaiting: false,
    musicUnsaved: project.unsaved,
    refuseChat: null as string | null,
    chatLoadGate: null as Promise<void> | null,
    async readFromTheChatFile<T>(keptByName: Record<string, T>, none: T): Promise<T> {
      if (fake.chatLoadGate) await fake.chatLoadGate;
      if (fake.refuseChat !== null) throw fake.refuseChat;
      return fake.savedAs === null ? none : (keptByName[fake.savedAs] ?? none);
    },
    async loadChat(): Promise<SavedChatEntry[]> {
      if (fake.broughtBackConversation !== null) return fake.broughtBackConversation;
      return fake.readFromTheChatFile(fake.chats, []);
    },
    async saveChat(entries: SavedChatEntry[], lyrics: LyricsCard[], summary: ChatSummary | null): Promise<ChatSaved> {
      fake.chatSaves.push(entries);
      if (fake.savedAs === null) {
        fake.conversationWaiting = entries.length > 0 || lyrics.length > 0;
        return "waitingForFirstSave";
      }
      if (fake.musicUnsaved) return "waitingForMusicSave";
      fake.chats[fake.savedAs] = entries;
      fake.lyricsIn[fake.savedAs] = lyrics;
      fake.summariesIn[fake.savedAs] = summary;
      fake.keptIn[fake.savedAs] = keptToSave();
      return "written";
    },
    lastProject: null as NamedProject | null,
    notReopened: null as string | null,
    noticeOnReopen: null as string | null,
    settingsSetAside: null as string | null,
    async settingsSetAsideNotice(): Promise<string | null> {
      const told = fake.settingsSetAside;
      fake.settingsSetAside = null;
      return told;
    },
    reopenForgone: false,
    reopenCalls: 0,
    holdReopen: false,
    finishReopen: () => {},
    broughtBackAtLaunch: null as { project: ProjectView; conversation: SavedChatEntry[] } | null,
    broughtBackConversation: null as SavedChatEntry[] | null,
    async reopenLastProject(): Promise<OpenedProject | null> {
      fake.reopenCalls += 1;
      if (fake.reopenForgone) return null;
      fake.reopenForgone = true;
      const broughtBack = fake.broughtBackAtLaunch;
      if (broughtBack !== null) {
        savedIn(null);
        anotherProjectSwappedIn();
        fake.broughtBackConversation = broughtBack.conversation;
        fake.musicUnsaved = true;
        return { project: broughtBack.project, name: null, notice: null };
      }
      if (fake.holdReopen) await new Promise<void>((finished) => (fake.finishReopen = finished));
      if (fake.notReopened !== null) throw fake.notReopened;
      const last = fake.lastProject;
      if (last === null) return null;
      anotherProjectSwappedIn();
      savedIn(last.name);
      keepWhatTheChatFileKept(last.name);
      return { ...last, notice: fake.noticeOnReopen };
    },
    titles: [] as string[],
    async setWindowTitle(title: string) {
      fake.titles.push(title);
    },
    quitCalls: 0,
    async quit() {
      fake.quitCalls += 1;
    },
    refusedQuits: 0,
    async quitIfSaved(): Promise<boolean> {
      if (fake.musicUnsaved || fake.conversationWaiting) {
        fake.refusedQuits += 1;
        return false;
      }
      fake.quitCalls += 1;
      return true;
    },
    async musicUnsavedNow(): Promise<boolean> {
      return fake.musicUnsaved;
    },
    callOffQuitCalls: 0,
    async callOffQuit() {
      fake.callOffQuitCalls += 1;
    },
    quitPromptShownCalls: 0,
    async quitPromptShown() {
      fake.quitPromptShownCalls += 1;
    },
    requestQuit: () => {},
    onQuitRequested: listenedBy<void>((emit) => {
      fake.requestQuit = emit;
    }),
    asking: true,
    async askingBeforeDiscarding(): Promise<boolean> {
      return fake.asking;
    },
    settingAskingCalls: [] as boolean[],
    async setAskingBeforeDiscarding(asking: boolean): Promise<void> {
      fake.settingAskingCalls.push(asking);
      fake.askingChangeHeard(asking);
    },
    askingListeners: new Set<(asking: boolean) => void>(),
    askingChangeHeard(asking: boolean) {
      fake.asking = asking;
      fake.askingListeners.forEach((listener) => listener(asking));
    },
    onAskingBeforeDiscarding(callback: (asking: boolean) => void) {
      fake.askingListeners.add(callback);
      return () => {
        fake.askingListeners.delete(callback);
      };
    },
    velocityShownAsYouDrag: true,
    async velocityAsYouDrag(): Promise<boolean> {
      return fake.velocityShownAsYouDrag;
    },
    settingVelocityAsYouDragCalls: [] as boolean[],
    async setVelocityAsYouDrag(on: boolean): Promise<void> {
      fake.settingVelocityAsYouDragCalls.push(on);
      fake.velocityAsYouDragHeard(on);
    },
    velocityAsYouDragListeners: new Set<(on: boolean) => void>(),
    velocityAsYouDragHeard(on: boolean) {
      fake.velocityShownAsYouDrag = on;
      fake.velocityAsYouDragListeners.forEach((listener) => listener(on));
    },
    onVelocityAsYouDrag(callback: (on: boolean) => void) {
      fake.velocityAsYouDragListeners.add(callback);
      return () => {
        fake.velocityAsYouDragListeners.delete(callback);
      };
    },
    mixUndo: false,
    async undoingClaudesMixChanges(): Promise<boolean> {
      return fake.mixUndo;
    },
    settingMixUndoCalls: [] as boolean[],
    async setUndoingClaudesMixChanges(undoable: boolean): Promise<void> {
      fake.settingMixUndoCalls.push(undoable);
      fake.mixUndo = undoable;
    },
    remembering: false,
    async rememberingPreferences(): Promise<boolean> {
      return fake.remembering;
    },
    async setRememberingPreferences(on: boolean): Promise<void> {
      fake.remembering = on;
    },
    preferencesKept: [] as Preference[],
    preferencesRefused: null as string | null,
    async preferences(): Promise<Preference[]> {
      if (fake.preferencesRefused !== null) throw fake.preferencesRefused;
      return [...fake.preferencesKept];
    },
    preferenceChanges: [] as PreferenceChange[],
    async changePreferences(change: PreferenceChange): Promise<Preference[]> {
      if (fake.preferencesRefused !== null) throw fake.preferencesRefused;
      fake.preferenceChanges.push(change);
      fake.preferencesKept = preferencesChanged(fake.preferencesKept, change);
      return [...fake.preferencesKept];
    },
    click: CLICK_AS_BUILT,
    clickRefused: null as string | null,
    async clickSound(): Promise<ClickSound> {
      return fake.click;
    },
    settingClickCalls: [] as ClickSound[],
    async setClickSound(sound: ClickSound): Promise<void> {
      if (fake.clickRefused !== null) throw new Error(fake.clickRefused);
      fake.settingClickCalls.push(sound);
      fake.click = sound;
      fake.clickListeners.forEach((listener) => listener(sound));
    },
    clickListeners: new Set<(sound: ClickSound) => void>(),
    onClickSound(callback: (sound: ClickSound) => void) {
      fake.clickListeners.add(callback);
      return () => {
        fake.clickListeners.delete(callback);
      };
    },
    keptTheme: THEME_AS_BUILT as Theme,
    async theme(): Promise<Theme> {
      return fake.keptTheme;
    },
    settingThemeCalls: [] as Theme[],
    themeRefusal: null as string | null,
    async setTheme(theme: Theme): Promise<void> {
      fake.settingThemeCalls.push(theme);
      if (fake.themeRefusal !== null) throw new Error(fake.themeRefusal);
      fake.keptTheme = theme;
      fake.themeListeners.forEach((listener) => listener(theme));
    },
    themeListeners: new Set<(theme: Theme) => void>(),
    onTheme(callback: (theme: Theme) => void) {
      fake.themeListeners.add(callback);
      return () => {
        fake.themeListeners.delete(callback);
      };
    },
    keptColourTheme: SAWS_OWN_COLOURS.name,
    async colourTheme(): Promise<string> {
      return fake.keptColourTheme;
    },
    settingColourThemeCalls: [] as string[],
    colourThemeRefusal: null as string | null,
    async setColourTheme(name: string): Promise<void> {
      fake.settingColourThemeCalls.push(name);
      if (fake.colourThemeRefusal !== null) throw new Error(fake.colourThemeRefusal);
      fake.keptColourTheme = name;
      fake.colourThemeListeners.forEach((listener) => listener(name));
    },
    colourThemeListeners: new Set<(name: string) => void>(),
    onColourTheme(callback: (name: string) => void) {
      fake.colourThemeListeners.add(callback);
      return () => {
        fake.colourThemeListeners.delete(callback);
      };
    },
    yourColourThemesKept: [] as YourColourTheme[],
    async yourColourThemes(): Promise<YourColourTheme[]> {
      return fake.yourColourThemesKept.map((each) => ({ ...each }));
    },
    keepingYourColourThemesCalls: [] as KeptColourThemes[],
    yourColourThemesRefusal: null as string | null,
    async keepYourColourThemes(kept: KeptColourThemes): Promise<void> {
      fake.keepingYourColourThemesCalls.push(kept);
      if (fake.yourColourThemesRefusal !== null) throw new Error(fake.yourColourThemesRefusal);
      fake.yourColourThemesKept = kept.themes.map((each) => ({ ...each }));
      fake.keptColourTheme = kept.colourTheme;
      fake.yourColourThemesListeners.forEach((listener) => listener(kept.themes.map((each) => ({ ...each }))));
      fake.colourThemeListeners.forEach((listener) => listener(kept.colourTheme));
    },
    yourColourThemesListeners: new Set<(themes: YourColourTheme[]) => void>(),
    onYourColourThemes(callback: (themes: YourColourTheme[]) => void) {
      fake.yourColourThemesListeners.add(callback);
      return () => {
        fake.yourColourThemesListeners.delete(callback);
      };
    },
    keptStrip: [] as StripKept,
    async strip(): Promise<StripKept> {
      return fake.keptStrip.map((each) => ({ ...each }));
    },
    settingStripCalls: [] as StripKept[],
    stripRefusal: null as string | null,
    async setStrip(strip: StripKept): Promise<void> {
      fake.settingStripCalls.push(strip);
      if (fake.stripRefusal !== null) throw new Error(fake.stripRefusal);
      const kept = strip.map((each) => ({ ...each }));
      fake.keptStrip = kept;
      await Promise.resolve();
      fake.stripListeners.forEach((listener) => listener(kept));
    },
    stripListeners: new Set<(strip: StripKept) => void>(),
    onStrip(callback: (strip: StripKept) => void) {
      fake.stripListeners.add(callback);
      return () => {
        fake.stripListeners.delete(callback);
      };
    },
    keptBrain: BRAIN_AS_BUILT as Brain,
    brainRefusal: null as string | null,
    async brain(): Promise<Brain> {
      return fake.keptBrain;
    },
    async setBrain(brain: Brain): Promise<void> {
      if (fake.brainRefusal !== null) throw new Error(fake.brainRefusal);
      fake.keptBrain = brain;
    },
    keptSmallJobsCheaper: SMALL_JOBS_CHEAPER_AS_BUILT as boolean,
    smallJobsCheaperRefusal: null as string | null,
    async smallJobsCheaper(): Promise<boolean> {
      return fake.keptSmallJobsCheaper;
    },
    async setSmallJobsCheaper(on: boolean): Promise<void> {
      if (fake.smallJobsCheaperRefusal !== null) throw new Error(fake.smallJobsCheaperRefusal);
      fake.keptSmallJobsCheaper = on;
    },
    keptChatOnReopen: CHAT_ON_REOPEN_AS_BUILT as ChatOnReopen,
    chatOnReopenRefusal: null as string | null,
    async chatOnReopen(): Promise<ChatOnReopen> {
      return fake.keptChatOnReopen;
    },
    async setChatOnReopen(choice: ChatOnReopen): Promise<void> {
      if (fake.chatOnReopenRefusal !== null) throw new Error(fake.chatOnReopenRefusal);
      fake.keptChatOnReopen = choice;
    },
    taughtSoundsKept: [] as TaughtView["sounds"],
    taughtSoundsRefused: null as string | null,
    nextTaughtId: 0,
    phraseWillTeach: [] as FakeHit[],
    teachingAnswer: "listening" as TeachingAnswer,
    teachingFor: undefined as string | null | undefined,
    teachingCalls: [] as (string | null)[],
    teachingCancelled: 0,
    taughtSoundsPlayed: [] as number[],
    taughtHitsPlayed: [] as [number, number][],
    taughtPadsPlayed: [] as string[],
    takeKept: null as Omit<TakeView, "taught"> | null,
    takeHitsTaught: [] as [number, string][],
    takeHitsPlayed: [] as number[],
    takesFixed: 0,
    takeFixedGives: null as ProjectView | null,
    takeView(): TakeView | null {
      return fake.takeKept && { ...fake.takeKept, hits: fake.takeKept.hits.map((hit) => ({ ...hit })), taught: fake.taughtView() };
    },
    taughtView(): TaughtView {
      return {
        sounds: fake.taughtSoundsKept.map((sound) => ({ ...sound, hits: sound.hits.map((hit) => ({ ...hit })) })),
        pads: [...THE_KITS_PADS],
        refused: fake.taughtSoundsRefused,
      };
    },
    keptTaughtSounds(change: () => void): TaughtView {
      if (fake.taughtSoundsRefused !== null) throw new Error(fake.taughtSoundsRefused);
      change();
      return fake.taughtView();
    },
    soundTaught(pad: string, hits: TaughtHitView[]): TaughtSoundView {
      const taken = new Set(fake.taughtSoundsKept.map((sound) => sound.colour));
      let colour = 0;
      while (taken.has(colour)) colour += 1;
      const sound = { id: fake.nextTaughtId++, pad, colour, name: null, hits };
      fake.taughtSoundsKept.push(sound);
      return sound;
    },
    async taughtSounds(): Promise<TaughtView> {
      return fake.taughtView();
    },
    async startTeaching(onPad: string | null): Promise<TeachingAnswer> {
      fake.teachingCalls.push(onPad);
      if (fake.teachingAnswer === "listening") fake.teachingFor = onPad;
      return fake.teachingAnswer;
    },
    async stopTeaching(): Promise<Taught> {
      const onPad = fake.teachingFor;
      fake.teachingFor = undefined;
      if (onPad === undefined) return { ended: "notListening", taught: fake.taughtView() };
      if (fake.phraseWillTeach.length === 0) return { ended: "noHits", taught: fake.taughtView() };
      const phrase = Math.max(-1, ...fake.taughtSoundsKept.flatMap((sound) => sound.hits.map((hit) => hit.phrase ?? -1))) + 1;
      const heard = fake.phraseWillTeach.map((hit) => ({ ...hit, pad: onPad ?? hit.pad }));
      const taught = fake.keptTaughtSounds(() => {
        const groups = new Map<string, { pad: string; like: TaughtSoundView | undefined; hits: TaughtHitView[] }>();
        for (const hit of heard) {
          const like = fake.taughtSoundsKept.find((sound) => sound.id === hit.like && (onPad === null || sound.pad === onPad));
          const key = onPad ?? (like ? `like ${like.id}` : hit.pad);
          const group = groups.get(key) ?? { pad: hit.pad, like, hits: [] };
          group.hits.push({ phrase, seconds: hit.seconds });
          groups.set(key, group);
        }
        for (const group of groups.values()) {
          if (group.like) group.like.hits.push(...group.hits);
          else fake.soundTaught(group.pad, group.hits);
        }
      });
      return { ended: "taught", taught };
    },
    async cancelTeaching(): Promise<void> {
      fake.teachingFor = undefined;
      fake.teachingCancelled += 1;
    },
    async moveTaughtSound(id: number, pad: string): Promise<TaughtView> {
      return fake.keptTaughtSounds(() => {
        fake.taughtSoundsKept = fake.taughtSoundsKept.map((sound) => (sound.id === id ? { ...sound, pad } : sound));
      });
    },
    async renameTaughtSound(id: number, name: string): Promise<TaughtView> {
      return fake.keptTaughtSounds(() => {
        const named = name.trim() === "" ? null : name.trim();
        fake.taughtSoundsKept = fake.taughtSoundsKept.map((sound) => (sound.id === id ? { ...sound, name: named } : sound));
      });
    },
    async deleteTaughtSound(id: number): Promise<TaughtView> {
      return fake.keptTaughtSounds(() => {
        fake.taughtSoundsKept = fake.taughtSoundsKept.filter((sound) => sound.id !== id);
      });
    },
    taughtRecordingsRemoved: [] as (number | null)[],
    async removeTaughtRecording(recording: number | null): Promise<TaughtView> {
      fake.taughtRecordingsRemoved.push(recording);
      return fake.keptTaughtSounds(() => {
        fake.taughtSoundsKept = fake.taughtSoundsKept
          .map((sound) => ({ ...sound, hits: sound.hits.filter((hit) => hit.phrase !== recording) }))
          .filter((sound) => sound.hits.length > 0);
      });
    },
    async splitTaughtHit(id: number, hit: number): Promise<TaughtView> {
      return fake.keptTaughtSounds(() => {
        const sound = fake.taughtSoundsKept.find((each) => each.id === id);
        if (!sound || sound.hits.length < 2 || hit >= sound.hits.length) return;
        const [alone] = sound.hits.splice(hit, 1);
        fake.soundTaught(sound.pad, [alone]);
      });
    },
    async playTaughtSound(id: number): Promise<void> {
      fake.taughtSoundsPlayed.push(id);
    },
    async playTaughtHit(id: number, hit: number): Promise<void> {
      fake.taughtHitsPlayed.push([id, hit]);
    },
    async playTaughtPad(pad: string): Promise<void> {
      fake.taughtPadsPlayed.push(pad);
    },
    async takeToFix(): Promise<TakeView | null> {
      return fake.takeView();
    },
    async teachTakeHit(hit: number, pad: string): Promise<TakeView | null> {
      fake.takeHitsTaught.push([hit, pad]);
      const kept = fake.takeKept;
      if (kept === null || hit >= kept.hits.length) return fake.takeView();
      fake.keptTaughtSounds(() => {
        const sound = fake.soundTaught(pad, [{ phrase: null, seconds: null }]);
        kept.hits[hit] = { ...kept.hits[hit], pad, sound: sound.id, colour: sound.colour, unclear: false };
      });
      return fake.takeView();
    },
    async playTakeHit(hit: number): Promise<void> {
      fake.takeHitsPlayed.push(hit);
    },
    async takeFixed(): Promise<ProjectView | null> {
      fake.takesFixed += 1;
      fake.takeKept = null;
      return fake.takeFixedGives;
    },
    clicksTried: 0,
    async tryTheClick(): Promise<void> {
      fake.clicksTried += 1;
    },
    chooseSettingsFromMenu: () => {},
    onOpenSettings: listenedBy<void>((emit) => {
      fake.chooseSettingsFromMenu = emit;
    }),
    chooseCustomizeToolbarFromMenu: () => {},
    onOpenCustomizeToolbar: listenedBy<void>((emit) => {
      fake.chooseCustomizeToolbarFromMenu = emit;
    }),
    chooseCustomizeStripFromMenu: () => {},
    onOpenCustomizeStrip: listenedBy<void>((emit) => {
      fake.chooseCustomizeStripFromMenu = emit;
    }),
    chooseTeachSoundsFromMenu: () => {},
    onOpenTeachSounds: listenedBy<void>((emit) => {
      fake.chooseTeachSoundsFromMenu = emit;
    }),
    chooseAboutFromMenu: () => {},
    onOpenAbout: listenedBy<void>((emit) => {
      fake.chooseAboutFromMenu = emit;
    }),
    chooseFromFileMenu: (_item: FileMenuItem) => {},
    onFileMenu: listenedBy<FileMenuItem>((emit) => {
      fake.chooseFromFileMenu = emit;
    }),
    chooseRevertToFromMenu: (_backup: string) => {},
    onRevertTo: listenedBy<string>((emit) => {
      fake.chooseRevertToFromMenu = emit;
    }),
    revertCalls: [] as string[],
    backupsKept: {} as Record<string, { project: ProjectView; conversation: SavedChatEntry[] }>,
    revertConfirmed: true,
    async revertToBackup(backup: string): Promise<OpenedProject | null> {
      fake.revertCalls.push(backup);
      const kept = fake.backupsKept[backup];
      if (kept === undefined) throw `Could not revert: “${backup}” is not one of the song's backups`;
      if (!fake.revertConfirmed) return null;
      anotherProjectSwappedIn();
      fake.broughtBackConversation = kept.conversation;
      fake.musicUnsaved = true;
      return { project: kept.project, name: fake.savedAs, notice: null };
    },
    versionsKept: {} as Record<string, FakeVersion[]>,
    keptVersionsOfTheSong: (): FakeVersion[] => (fake.savedAs === null ? [] : (fake.versionsKept[fake.savedAs] ??= [])),
    versionKeptAt: "Dec 30, 2026 at 11:44:02 AM",
    async keptVersions(): Promise<KeptVersion[]> {
      return fake.keptVersionsOfTheSong().map(shownVersion);
    },
    async keepVersion(typed: string): Promise<KeptVersion[]> {
      if (fake.savedAs === null) throw "Save the song first: its versions are kept in its folder.";
      const versions = fake.keptVersionsOfTheSong();
      const name = versionNameChecked(typed, versions.map((version) => version.name));
      versions.unshift({ id: `version ${versions.length + 1}`, name, kept: fake.versionKeptAt, state: "named", project, conversation: fake.chatSaves.at(-1) ?? [] });
      return versions.map(shownVersion);
    },
    async renameKeptVersion(id: string, typed: string): Promise<KeptVersion[]> {
      const versions = fake.keptVersionsOfTheSong();
      const renamed = versions.find((version) => version.id === id);
      if (renamed === undefined) throw "that version is no longer kept";
      renamed.name = versionNameChecked(typed, versions.filter((version) => version !== renamed).map((version) => version.name));
      return versions.map(shownVersion);
    },
    async deleteKeptVersion(id: string): Promise<KeptVersion[]> {
      const versions = fake.keptVersionsOfTheSong();
      const at = versions.findIndex((version) => version.id === id);
      if (at < 0) throw "Could not delete the version: that version is no longer kept";
      versions.splice(at, 1);
      return versions.map(shownVersion);
    },
    openVersionCalls: [] as string[],
    async openKeptVersion(id: string): Promise<OpenedProject | null> {
      fake.openVersionCalls.push(id);
      const kept = fake.keptVersionsOfTheSong().find((version) => version.id === id);
      if (kept === undefined) throw "Could not open the version: that version is no longer kept";
      if (!fake.revertConfirmed) return null;
      anotherProjectSwappedIn();
      fake.broughtBackConversation = kept.conversation;
      fake.musicUnsaved = true;
      return { project: { ...kept.project, unsaved: true }, name: fake.savedAs, notice: null };
    },
    openCalls: 0,
    pickedInOpenPanel: null as NamedProject | null,
    refuseOpen: null as string | null,
    noticeOnOpen: null as string | null,
    holdOpen: false,
    finishOpen: () => {},
    opensLettingUnsavedGo: [] as boolean[],
    changedLateSoAskFirst: [] as ProjectView[],
    async openProject(unsavedLetGo: boolean): Promise<OpenedProject | AskFirst | null> {
      fake.openCalls += 1;
      fake.opensLettingUnsavedGo.push(unsavedLetGo);
      return openedUnlessAskingFirst(fake.pickedInOpenPanel);
    },
    chosenOpensLettingUnsavedGo: [] as boolean[],
    async openChosenProject(unsavedLetGo: boolean): Promise<OpenedProject | AskFirst | null> {
      fake.chosenOpensLettingUnsavedGo.push(unsavedLetGo);
      return openedUnlessAskingFirst(folderAskedAbout);
    },
    tellOpening: (_opening: ProjectOpening) => {},
    onProjectOpening: listenedBy<ProjectOpening>((emit) => {
      fake.tellOpening = emit;
    }),
    exportCalls: 0,
    exportedSilent: [] as boolean[],
    noticeOnExport: "Exporting to “Untitled Export”…" as string | null,
    refuseExport: null as string | null,
    finishedBeforeReplying: null as ExportFinished | null,
    progressBeforeReplying: null as ExportProgress | null,
    async exportToLogic(includeSilent: boolean): Promise<string | null> {
      fake.exportCalls += 1;
      fake.exportedSilent.push(includeSilent);
      if (fake.refuseExport !== null) throw fake.refuseExport;
      if (fake.progressBeforeReplying !== null) fake.tellExportProgress(fake.progressBeforeReplying);
      if (fake.finishedBeforeReplying !== null) fake.finishExport(fake.finishedBeforeReplying);
      return fake.noticeOnExport;
    },
    songWavCalls: 0,
    noticeOnSongWav: "Exporting “Untitled.wav”…" as string | null,
    refuseSongWav: null as string | null,
    async exportSongWav(): Promise<string | null> {
      fake.songWavCalls += 1;
      if (fake.refuseSongWav !== null) throw fake.refuseSongWav;
      return fake.noticeOnSongWav;
    },
    tellExportProgress: (_progress: ExportProgress) => {},
    onExportProgress: listenedBy<ExportProgress>((emit) => {
      fake.tellExportProgress = emit;
    }),
    finishExport: (_finished: ExportFinished) => {},
    onExportFinished: listenedBy<ExportFinished>((emit) => {
      fake.finishExport = emit;
    }),
    tracksExported: [] as (TrackId | string)[],
    trackExported: { words: "Exported “Vocal Guide.mid”.", fileName: "Vocal Guide.mid", inFinder: "/Songs/Vocal Guide.mid" } as TrackExported | null,
    refuseTrackExport: null as string | null,
    exportedTrack(track: TrackId | string): TrackExported | null {
      fake.tracksExported.push(track);
      if (fake.refuseTrackExport !== null) throw fake.refuseTrackExport;
      return fake.trackExported;
    },
    async exportTrack(trackId: TrackId): Promise<TrackExported | null> {
      const exported = fake.exportedTrack(trackId);
      if (exported !== null) fake.finishExport({ words: exported.words, inFinder: exported.inFinder });
      return exported;
    },
    async exportTrackNamed(name: string): Promise<TrackExported | null> {
      return fake.exportedTrack(name);
    },
    tracksBounced: [] as TrackId[],
    refuseBounce: null as string | null,
    async bounceTrack(trackId: TrackId): Promise<string> {
      fake.tracksBounced.push(trackId);
      if (fake.refuseBounce !== null) throw fake.refuseBounce;
      return `Bouncing “${afterMixing.tracks.find((track) => track.id === trackId)?.name ?? ""}”…`;
    },
    finishBounce: (_finished: BounceFinished) => {},
    onBounceFinished: listenedBy<BounceFinished>((emit) => {
      fake.finishBounce = emit;
    }),
    shownInFinder: [] as string[],
    async showInFinder(path: string) {
      fake.shownInFinder.push(path);
    },
    stopPlugin: (_stopped: EffectStrip & { notice: string }, _project?: number) => {},
    onPluginStopped: listenedBy<PluginStopped>((emit) => {
      fake.stopPlugin = (stopped, project = fake.pluginsProject) => emit({ ...stopped, project });
    }),
    restartPluginCalls: [] as EffectStrip[],
    async restartPlugin(of: EffectStrip) {
      fake.restartPluginCalls.push(of);
    },
    openEffectWindowCalls: [] as [EffectStrip, number][],
    async openEffectWindow(of: EffectStrip, place: number) {
      fake.openEffectWindowCalls.push([of, place]);
    },
    drawnControls: new Map<string, EffectControl[]>(),
    async effectControls(of: EffectStrip, place: number): Promise<EffectControl[]> {
      return fake.drawnControls.get(drawnAt(of, place)) ?? controlsAsAdded(effectIdAt(afterMixing, { of, place }));
    },
    dragEffectControlCalls: [] as [EffectStrip, number, number, number][],
    async dragEffectControl(of: EffectStrip, place: number, control: number, value: number): Promise<ProjectView> {
      fake.dragEffectControlCalls.push([of, place, control, value]);
      const now = await fake.effectControls(of, place);
      fake.drawnControls.set(
        drawnAt(of, place),
        now.map((shown) => (shown.id === control ? { ...shown, value: Math.round(Math.min(shown.most, Math.max(shown.least, value))) } : shown)),
      );
      afterMixing = { ...afterMixing, unsaved: true };
      return { ...afterMixing, proposal: fake.openProposal };
    },
    openPluginWindowCalls: [] as number[],
    async openPluginWindow(trackId: number) {
      fake.openPluginWindowCalls.push(trackId);
    },
    settleBeforeLeavingCalls: 0,
    settledProject: null as ProjectView | null,
    async settleBeforeLeaving(): Promise<ProjectView> {
      fake.settleBeforeLeavingCalls += 1;
      return fake.settledProject ?? project;
    },
    editInPlugin: (_project: ProjectView) => {},
    onPluginEdited: listenedBy<ProjectView>((emit) => {
      fake.editInPlugin = emit;
    }),
    grabACurvedKnob: (_note: string) => {},
    onPluginKnobFollows: listenedBy<string>((emit) => {
      fake.grabACurvedKnob = emit;
    }),
    pressInPlugin: (_key: PluginKey) => {},
    onPluginKey: listenedBy<PluginKey>((emit) => {
      fake.pressInPlugin = emit;
    }),
    pluginsView: { scanning: false, found: [], effects: [], notRunning: [] } as PluginsView,
    pluginsProject: 0,
    pluginsGate: null as Promise<void> | null,
    async plugins(): Promise<PluginsTold> {
      const asked = fake.pluginsProject;
      if (fake.pluginsGate) await fake.pluginsGate;
      return { ...fake.pluginsView, project: asked };
    },
    rescanPluginsCalls: 0,
    async rescanPlugins(): Promise<PluginsTold> {
      fake.rescanPluginsCalls += 1;
      fake.pluginsView = { ...fake.pluginsView, scanning: true };
      return { ...fake.pluginsView, project: fake.pluginsProject };
    },
    changePlugins: (_plugins: PluginsView, _project?: number) => {},
    onPluginsChanged: listenedBy<PluginsTold>((emit) => {
      fake.changePlugins = (plugins, project = fake.pluginsProject) => emit({ ...plugins, project });
    }),
    pickAudioCalls: 0,
    pickedInAudioPanel: { pick: 1, name: "Vox" } as AudioPicked | null,
    refusePickAudio: null as string | null,
    audioPanelGate: null as Promise<void> | null,
    async pickAudio(): Promise<AudioPicked | null> {
      fake.pickAudioCalls += 1;
      if (fake.audioPanelGate) await fake.audioPanelGate;
      if (fake.refusePickAudio !== null) throw fake.refusePickAudio;
      return fake.pickedInAudioPanel;
    },
    pickedExamples: null as ExamplesPicked | null,
    pickExamplesCalls: 0,
    examplesPanelGate: null as Promise<void> | null,
    async pickExamples(): Promise<ExamplesPicked | null> {
      fake.pickExamplesCalls += 1;
      if (fake.examplesPanelGate) await fake.examplesPanelGate;
      return fake.pickedExamples;
    },
    measuredExamples: [] as ToneExample[],
    refuseMeasuring: null as string | null,
    measureGate: null as Promise<void> | null,
    measureCalls: [] as { pick: number; index: number }[],
    async measureToneExample(pick: number, index: number): Promise<ToneExample> {
      fake.measureCalls.push({ pick, index });
      if (fake.measureGate) await fake.measureGate;
      if (fake.refuseMeasuring !== null) throw fake.refuseMeasuring;
      const measured = fake.measuredExamples[index];
      if (!measured) throw "The examples are no longer waiting to be measured: choose Set the Tone again.";
      return measured;
    },
    readingOf: (_examples: ToneExample[]): ToneReading => {
      throw "the fake core was given no tone reading";
    },
    toneReadingCalls: [] as ToneExample[][],
    async toneReading(examples: ToneExample[]): Promise<ToneReading> {
      fake.toneReadingCalls.push(examples);
      return fake.readingOf(examples);
    },
    forgetToneExamplesCalls: 0,
    async forgetToneExamples(): Promise<void> {
      fake.forgetToneExamplesCalls += 1;
    },
    acceptToneCalls: [] as ToneAccepted[],
    refuseAcceptTone: null as string | null,
    async acceptTone(accepted: ToneAccepted): Promise<SettingsResult> {
      fake.acceptToneCalls.push(accepted);
      if (fake.refuseAcceptTone !== null) throw fake.refuseAcceptTone;
      const changes: string[] = [];
      let after = afterSteps;
      if (accepted.tempoBpm !== null) {
        changes.push(`Tempo ${after.tempoBpm} → ${accepted.tempoBpm} bpm`);
        after = { ...after, tempoBpm: accepted.tempoBpm };
      }
      if (accepted.key !== null) {
        changes.push(keyLine(accepted.key));
        after = { ...after, key: { ...accepted.key, pitchClasses: [] } };
      }
      if (accepted.lensChanged) after = { ...after, lens: accepted.lens };
      changes.push(`the tone kept, measured from ${accepted.examples.length} examples`);
      after = { ...after, tone: { examples: accepted.examples, swing: accepted.swing, swingOn: true, reading: fake.readingOf(accepted.examples) } };
      stepsMade += 1;
      afterSteps = { ...after, unsaved: true, doneSteps: [...afterSteps.doneSteps, stepsMade], redoStep: null };
      afterMixing = afterSteps;
      return { summary: `Done: ${changes.join("; ")}.`, changes, step: stepsMade, project: afterSteps };
    },
    setToneSwingOnCalls: [] as boolean[],
    async setToneSwingOn(on: boolean): Promise<SettingsResult> {
      fake.setToneSwingOnCalls.push(on);
      const tone = afterSteps.tone;
      if (tone === null || tone.swing === null) throw "nothing was changed: this project keeps no swing as the tone's: accept a tone with its swing row ticked first";
      if (tone.swingOn === on) throw `nothing was changed: the tone's swing is already switched ${on ? "on" : "off"}`;
      const changes = [`the tone's swing switched ${on ? "on" : "off"}`];
      stepsMade += 1;
      afterSteps = { ...afterSteps, tone: { ...tone, swingOn: on }, unsaved: true, doneSteps: [...afterSteps.doneSteps, stepsMade], redoStep: null };
      afterMixing = afterSteps;
      return { summary: `Done: ${changes.join("; ")}.`, changes, step: stepsMade, project: afterSteps };
    },
    importAudioCalls: [] as { pick: AudioPick; trackId: number | null; bar: number }[],
    respondImportAudio: (trackId: number | null): EditResult => {
      stepsMade += 1;
      const tracks = trackId === null ? [...afterSteps.tracks, addedTrack(nextId(afterSteps.tracks.map((t) => t.id)), "Audio", AUDIO)] : afterSteps.tracks;
      afterSteps = { ...afterSteps, tracks, unsaved: true, doneSteps: [...afterSteps.doneSteps, stepsMade], redoStep: null };
      return { project: { ...afterSteps, proposal: null }, notes: [] };
    },
    async importAudio(pick: AudioPick, trackId: number | null, bar: number): Promise<EditResult> {
      fake.importAudioCalls.push({ pick, trackId, bar });
      if (fake.openProposal !== null) setOpenAside("handEdit");
      return fake.respondImportAudio(trackId);
    },
    peaksOfFiles: new Map<AudioFileKey, PeaksView>(),
    audioPeaksCalls: [] as AudioFileKey[],
    async audioPeaks(fileKey: AudioFileKey): Promise<PeaksView | null> {
      fake.audioPeaksCalls.push(fileKey);
      return fake.peaksOfFiles.get(fileKey) ?? null;
    },
    async scales() {
      return [
        { id: "major", name: "Major" },
        { id: "minor", name: "Minor" },
        { id: "dorian", name: "Dorian" },
      ];
    },
    trackSettingCalls: [] as { trackId: number; setting: TrackSetting }[],
    refuseTrackSetting: null as string | null,
    async setTrackSetting(trackId: number, setting: TrackSetting): Promise<ProjectView> {
      fake.trackSettingCalls.push({ trackId, setting });
      if (fake.refuseTrackSetting !== null) throw fake.refuseTrackSetting;
      const changed: Partial<TrackView> =
        setting.type === "volume" ? { volume: setting.volume } : { [setting.type]: setting.on };
      afterMixing = { ...afterMixing, unsaved: true, tracks: afterMixing.tracks.map((t) => (t.id === trackId ? { ...t, ...changed } : t)) };
      return afterMixing;
    },
    busSettingCalls: [] as { busId: number; setting: BusSetting }[],
    async setBusSetting(busId: number, setting: BusSetting): Promise<ProjectView> {
      fake.busSettingCalls.push({ busId, setting });
      const changed: Partial<BusView> = setting.type === "volume" ? { volume: setting.volume } : { [setting.type]: setting.on };
      afterMixing = { ...afterMixing, unsaved: true, buses: withBus(afterMixing.buses, busId, changed) };
      return afterMixing;
    },
    dragCalls: [] as LiveSetting[],
    refuseDrag: null as string | null,
    async dragSetting(setting: LiveSetting): Promise<ProjectView> {
      fake.dragCalls.push(setting);
      if (fake.refuseDrag !== null) throw fake.refuseDrag;
      afterMixing = { ...afterMixing, unsaved: true, ...liveSettingOn(afterMixing, setting) };
      return { ...afterMixing, proposal: fake.openProposal };
    },
    endDragCalls: 0,
    async endDrag(): Promise<ProjectView> {
      fake.endDragCalls += 1;
      stepsMade += 1;
      afterMixing = { ...afterMixing, doneSteps: [...afterMixing.doneSteps, stepsMade], redoStep: null };
      return { ...afterMixing, proposal: fake.openProposal };
    },
    othersShownCalls: [] as boolean[],
    async setOthersShown(shown: boolean): Promise<ProjectView> {
      fake.othersShownCalls.push(shown);
      afterMixing = { ...afterMixing, unsaved: true, othersShown: shown };
      return afterMixing;
    },
    addTrackCalls: 0,
    addTrackSounds: [] as Sound[],
    respondAddTrack: (sound: Sound): EditResult => ({
      project: {
        ...project,
        tracks: [...project.tracks, addedTrack(2, sound === "synth" ? "Synth 2" : soundName(sound), sound)],
        doneSteps: [1],
      },
      notes: [],
    }),
    async addTrack(sound: Sound): Promise<EditResult> {
      fake.addTrackCalls += 1;
      fake.addTrackSounds.push(sound);
      return fake.respondAddTrack(sound);
    },
    duplicateCalls: [] as number[],
    respondDuplicate: (trackId: number): EditResult => {
      const place = project.tracks.findIndex((t) => t.id === trackId);
      if (place < 0) throw `there is no track ${trackId}`;
      const original = project.tracks[place];
      const id = Math.max(...project.tracks.map((t) => t.id)) + 1;
      const clipId = nextId(project.notes.map((note) => note.clipId));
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
    newBusCalls: [] as number[][],
    async newBus(trackIds: number[]): Promise<EditResult> {
      fake.newBusCalls.push(trackIds);
      stepsMade += 1;
      afterMixing = { ...withANewBus(afterMixing, trackIds), doneSteps: [...afterMixing.doneSteps, stepsMade], redoStep: null };
      return { project: afterMixing, notes: [] };
    },
    async applyCommand(command: EditCommand): Promise<EditResult> {
      fake.commands.push(command);
      return fake.respond(command);
    },
    batches: [] as EditCommand[][],
    respondBatch: (_commands: EditCommand[]): EditResult => ({ project: afterMixing, notes: [] }),
    async applyCommands(commands: EditCommand[]): Promise<EditResult> {
      fake.batches.push(commands);
      return fake.respondBatch(commands);
    },
    async undo(): Promise<EditResult> {
      fake.undoCalls += 1;
      return withAPieceUndone(fake.respondHistory());
    },
    async redo(): Promise<EditResult> {
      fake.redoCalls += 1;
      const piece = pieceToRedo();
      if (!piece) return fake.respondHistory();
      fake.piecesUndone.pop();
      fake.pieces.push(piece);
      return withProposalAt(fake.respondHistory(), piece.after);
    },
    pieces: [] as FakePiece[],
    piecesUndone: [] as FakePiece[],
    settingsCalls: [] as ProjectSettings[],
    refuseSettings: null as string | null,
    respondSettings: (settings: ProjectSettings): SettingsResult => {
      const changes: string[] = [];
      let after = afterSteps;
      if (settings.timeSignature !== null) {
        const was = after;
        after = withTimeSignature(after, settings.timeSignature);
        changes.push(`Time signature ${was.timeSignature.numerator}/${was.timeSignature.denominator} → ${settings.timeSignature.numerator}/${settings.timeSignature.denominator}`);
        if (after.lengthBars !== was.lengthBars) changes.push(`Length ${was.lengthBars} → ${after.lengthBars} bars`);
      }
      if (settings.lengthBars !== null) {
        changes.push(`Length ${after.lengthBars} → ${settings.lengthBars} bars`);
        after = { ...after, lengthBars: settings.lengthBars, lengthTicks: settings.lengthBars * after.ticksPerBar };
      }
      if (setsACycle(settings)) {
        changes.push(cycleLine(settings));
        after = { ...after, cycleRange: cycleRangeOf(settings, after) };
      }
      const switched = cycleSwitched(after.cycleOn, cycleOnAsked(settings));
      if (switched) {
        changes.push(switched.line);
        after = { ...after, cycleOn: switched.on };
      }
      if (settings.tempoBpm !== null) {
        changes.push(`Tempo ${after.tempoBpm} → ${settings.tempoBpm} bpm`);
        after = { ...after, tempoBpm: settings.tempoBpm };
      }
      if (settings.key !== null) {
        changes.push(keyLine(settings.key));
        after = { ...after, key: { ...settings.key, pitchClasses: [] } };
      }
      if (settings.clearKey) {
        changes.push("Key → none");
        after = { ...after, key: null };
      }
      if (settings.masterVolume !== null && settings.masterVolume > MASTER_AT_REST) throw CORE_REFUSES_A_MASTER_PAST_THE_TOP;
      if (settings.masterVolume !== null) {
        changes.push(`Master volume ${after.masterVolume}% → ${settings.masterVolume}%`);
        after = { ...after, masterVolume: settings.masterVolume };
      }
      if (settings.timeSignature !== null) changes.push(FAKE_BARS_COUNTED_AFRESH);
      stepsMade += 1;
      afterSteps = { ...after, doneSteps: [...afterSteps.doneSteps, stepsMade], redoStep: null };
      return { summary: `Done: ${changes.join("; ")}.`, changes, step: stepsMade, project: afterSteps };
    },
    recording: false,
    claudeWaits() {
      if (fake.recording) throw CLAUDE_WAITS;
    },
    claudeWaitsUnless(onlyMix: boolean) {
      if (!onlyMix) fake.claudeWaits();
    },
    async setProject(settings: ProjectSettings): Promise<SettingsResult> {
      fake.settingsCalls.push(settings);
      fake.claudeWaitsUnless(settingsOnlyMix(settings));
      if (fake.refuseSettings !== null) throw fake.refuseSettings;
      return fake.respondSettings(settings);
    },
    trackChanges: [] as TrackChange[],
    refuseTrackChange: null as string | null,
    respondTrackChange: (change: TrackChange): SettingsResult => {
      const changed = changeTracks({ ...afterSteps, lastSlot: Math.max(slotsGiven, lastSlotIn(afterSteps)) }, change);
      const { tracks, notes, line, masterVolumeCurve = afterSteps.masterVolumeCurve, buses = afterSteps.buses } = changed;
      slotsGiven = changed.lastSlot ?? slotsGiven;
      stepsMade += 1;
      afterSteps = { ...afterSteps, tracks, buses, notes, masterVolumeCurve, doneSteps: [...afterSteps.doneSteps, stepsMade], redoStep: null };
      return { summary: `Done: ${line}.`, changes: [line], step: stepsMade, project: afterSteps };
    },
    async changeTrack(change: TrackChange): Promise<SettingsResult> {
      fake.trackChanges.push(change);
      fake.claudeWaitsUnless(trackChangeOnlyMix(change));
      if (fake.refuseTrackChange !== null) throw fake.refuseTrackChange;
      return fake.respondTrackChange(change);
    },
    clipChanges: [] as ClipChange[],
    refuseClipChange: null as string | null,
    respondClipChange: (change: ClipChange): SettingsResult => {
      const line = cannedClipChangeLine(change);
      stepsMade += 1;
      afterSteps = { ...afterSteps, doneSteps: [...afterSteps.doneSteps, stepsMade], redoStep: null };
      return { summary: `Done: ${line}.`, changes: [line], step: stepsMade, project: afterSteps };
    },
    async changeClip(change: ClipChange): Promise<SettingsResult> {
      fake.clipChanges.push(change);
      fake.claudeWaits();
      if (fake.refuseClipChange !== null) throw fake.refuseClipChange;
      return fake.respondClipChange(change);
    },
    stepUndoCalls: [] as number[],
    respondStepUndo: (step: number): StepUndoResult => ({
      project: { ...project, doneSteps: [], redoStep: step },
      notes: [],
      undone: true,
    }),
    async undoStep(step: number): Promise<StepUndoResult> {
      fake.stepUndoCalls.push(step);
      afterSteps = project;
      return withAPieceUndone(fake.respondStepUndo(step));
    },
    wouldSetAsideCalls: [] as HandStep[],
    respondWouldSetAside: (step: HandStep): boolean => !undoesOrRedoesAPiece(step) && !keepsAProposalOpen(step, afterSteps),
    async wouldSetAside(step: HandStep): Promise<boolean> {
      fake.wouldSetAsideCalls.push(step);
      return fake.respondWouldSetAside(step);
    },
    regionCalls: [] as { startBar: number; endBar: number }[],
    region: (startBar: number, endBar: number): string => `notes in bars ${startBar} to ${endBar}`,
    writeCalls: [] as NotesWrite[],
    nextProposal: { range: { startTick: 0, endTick: 3_840 }, removed: [], added: [] } as NextProposal,
    proposalTrack: 1,
    partsOf: new Map<string, FakePart[]>(),
    pickCalls: [] as { trackId: number | null; index: number }[],
    pickNamedCalls: [] as { track: string; variation: string }[],
    picks: PICK_THE_FIRST,
    openProposal: null as ProposalView | null,
    hearCalls: [] as Hearing[],
    proposalsOpened: Math.max(0, ...project.setAside.map((kept) => kept.id)),
    refuseWrite: null as string | null,
    acceptCalls: [] as number[],
    refuseAccept: null as string | null,
    rejectCalls: 0,
    respondAccept: (): AcceptResult => {
      const open = fake.openProposal;
      const picked = open && open.variations.length > 1 ? open.pickedForAll : null;
      const variation = open && picked !== null ? open.variations[picked].label : null;
      return { project, notes: [], accepted: true, variation, tracks: open?.tracks ?? [] };
    },
    async writeNotes(write: NotesWrite): Promise<WriteResult> {
      fake.writeCalls.push(write);
      fake.claudeWaits();
      if (fake.refuseWrite !== null) throw fake.refuseWrite;
      const label = write.variation ?? NO_LABEL;
      const part: FakePart = { ...withItsClips(fake.nextProposal), trackId: idOfTrackNamed(project, write.track) ?? fake.proposalTrack, summary: write.summary };
      const open = fake.openProposal;
      fake.openProposal = open && write.into === open.id ? joined(open, label, part) : opened(label, part);
      return { summary: `Proposed ${part.added.length} notes.`, project: { ...afterSteps, proposal: fake.openProposal } };
    },
    mixCalls: [] as MixChange[],
    refuseMix: null as string | null,
    mixChangesUndoable: false,
    async mixTrack(change: MixChange): Promise<MixResult> {
      fake.mixCalls.push(change);
      if (fake.refuseMix !== null) throw fake.refuseMix;
      const set: Partial<TrackView> = {
        ...(change.muted === null ? {} : { muted: change.muted }),
        ...(change.soloed === null ? {} : { soloed: change.soloed }),
        ...(change.volumePercent === null ? {} : { volume: (change.volumePercent / 100) * REST_VOLUME }),
      };
      const changes = mixLines(change, afterMixing.tracks.find(named(change.track)));
      afterMixing = { ...afterMixing, unsaved: true, tracks: afterMixing.tracks.map((t) => (t.name === change.track ? { ...t, ...set } : t)) };
      const summary = `Done: "${change.track}" set.`;
      if (!fake.mixChangesUndoable) return { summary, changes, step: null, project: afterMixing };
      stepsMade += 1;
      afterMixing = { ...afterMixing, doneSteps: [...afterMixing.doneSteps, stepsMade], redoStep: null };
      return { summary, changes, step: stepsMade, project: afterMixing };
    },
    copyCalls: [] as BarsCopy[],
    refuseCopy: null as string | null,
    async copyBars(copy: BarsCopy): Promise<WriteResult> {
      fake.copyCalls.push(copy);
      fake.claudeWaits();
      if (fake.refuseCopy !== null) throw fake.refuseCopy;
      for (const track of [copy.track, copy.toTrack]) {
        if (track !== null && !project.tracks.some(named(track))) throw `nothing was copied: there is no track named "${track}".`;
      }
      const proposed = await unrecordedWrites(() => writeEach(tracksCopied(project, copy), copy));
      return { summary: "Proposed a copy.", project: proposed ?? project };
    },
    copyNotesCalls: [] as NotesCopy[],
    async copyNotes(copy: NotesCopy): Promise<WriteResult> {
      fake.copyNotesCalls.push(copy);
      fake.claudeWaits();
      if (fake.refuseCopy !== null) throw fake.refuseCopy;
      if (copy.toTrack !== null && !project.tracks.some(named(copy.toTrack))) throw `nothing was copied: there is no track named "${copy.toTrack}".`;
      const { trackId, ...copied } = copiesOfTheSelection(project, copy);
      if (trackId === null) throw "nothing was copied: some of the selected notes are no longer there.";
      const part: FakePart = { ...copied, trackId, summary: copy.summary };
      const open = fake.openProposal;
      const label = copy.variation ?? NO_LABEL;
      fake.openProposal = open && copy.into === open.id ? joined(open, label, part) : opened(label, part);
      return { summary: `Proposed: added ${copied.added.length} note(s) on top.`, project: { ...project, proposal: fake.openProposal } };
    },
    transformCalls: [] as NotesTransform[],
    refuseTransform: null as string | null,
    async transformNotes(request: NotesTransform): Promise<WriteResult> {
      fake.transformCalls.push(request);
      fake.claudeWaits();
      if (fake.refuseTransform !== null) throw fake.refuseTransform;
      const part: FakePart = { ...withItsClips(fake.nextProposal), trackId: request.track === null ? fake.proposalTrack : (idOfTrackNamed(project, request.track) ?? fake.proposalTrack), summary: request.summary };
      const open = fake.openProposal;
      fake.openProposal = open && request.into === open.id ? joined(open, NO_LABEL, part) : opened(NO_LABEL, part);
      return { summary: "Proposed a transform.", project: { ...project, proposal: fake.openProposal } };
    },
    putWordsCalls: [] as WordsPut[],
    refusePutWords: null as string | null,
    async putWordsOnNotes(request: WordsPut): Promise<WriteResult> {
      fake.putWordsCalls.push(request);
      fake.claudeWaits();
      if (fake.refusePutWords !== null) throw fake.refusePutWords;
      fake.openProposal = opened(NO_LABEL, { ...withItsClips(fake.nextProposal), trackId: fake.proposalTrack, summary: request.summary });
      return { summary: "Proposed: the words on the notes.", project: { ...project, proposal: fake.openProposal } };
    },
    async acceptProposal(id: number): Promise<AcceptResult> {
      fake.acceptCalls.push(id);
      if (fake.refuseAccept !== null) {
        if (fake.openProposal?.id === id) fake.openProposal = { ...fake.openProposal, notApplied: fake.refuseAccept };
        throw fake.refuseAccept;
      }
      const open = fake.openProposal;
      const keptOut = open?.tracks.filter((row) => row.keptOut).map((row) => `"${row.name}"`) ?? [];
      if (open?.id === id && open.tracks.length > 0 && open.tracks.every((row) => row.leftOut)) throw keptOut.length > 0 ? keptOutWords(keptOut) : EVERY_TRACK_LEFT_OUT;
      const onlyBars = fake.picks.onlyBars;
      if (open?.id === id && onlyBars) return barsAccepted(open, onlyBars);
      const result = fake.respondAccept();
      fake.openProposal = null;
      if (open?.id === id) setTheLeftOutAside(open);
      return result;
    },
    onlyBarsCalls: [] as (readonly [number, number] | null)[],
    async takeOnlyBars(id: number, bars: readonly [number, number] | null): Promise<ProjectView> {
      fake.onlyBarsCalls.push(bars);
      const open = fake.openProposal;
      if (open && open.id === id) {
        const onlyBars = bars && { startTick: (bars[0] - 1) * project.ticksPerBar, endTick: bars[1] * project.ticksPerBar };
        fake.picks = { ...fake.picks, onlyBars };
        fake.openProposal = { ...open, ...picksShown(open.variations), hearing: "proposal", notApplied: null };
      }
      return { ...project, proposal: fake.openProposal };
    },
    leaveOutCalls: [] as { trackId: number; leftOut: boolean }[],
    async leaveOut(id: number, trackId: number, leftOut: boolean): Promise<ProjectView> {
      fake.leaveOutCalls.push({ trackId, leftOut });
      const open = fake.openProposal;
      if (open && open.id === id && open.tracks.length > 1 && open.tracks.some((row) => row.trackId === trackId)) {
        fake.picks = withLeftOut(fake.picks, trackId, leftOut);
        fake.openProposal = { ...open, ...picksShown(open.variations), hearing: "proposal", notApplied: null };
      }
      return { ...project, proposal: fake.openProposal };
    },
    async rejectProposal(): Promise<ProjectView> {
      fake.rejectCalls += 1;
      setOpenAside("rejected");
      return { ...afterSteps, proposal: null };
    },
    setAside: project.setAside,
    cantBringBackBecause: null as CantBringBackReason | null,
    viewLastAnswered: project,
    closed: new Map<number, Closed>(),
    bringBackCalls: [] as number[],
    refuseBringBack: null as BringBackRefused | null,
    async bringBack(id: number): Promise<WriteResult> {
      fake.bringBackCalls.push(id);
      if (fake.refuseBringBack !== null) throw fake.refuseBringBack;
      const kept = fake.closed.get(id);
      if (!kept || !fake.setAside.some((each) => each.id === id)) {
        const notKept = `Can't bring back: no proposal numbered ${id} is set aside.`;
        throw { said: notKept, shown: notKept } satisfies BringBackRefused;
      }
      fake.setAside = fake.setAside.filter((each) => each.id !== id);
      setOpenAside("replaced");
      fake.proposalsOpened += 1;
      fake.partsOf = kept.partsOf;
      fake.picks = kept.picks;
      fake.openProposal = { ...kept.proposal, id: fake.proposalsOpened, hearing: "proposal", notApplied: null };
      const summary = `Brought back proposal ${id} as proposal ${fake.proposalsOpened}, which is now open.`;
      return { summary, project: { ...project, proposal: fake.openProposal } };
    },
    listCalls: 0,
    async claudeBringsBack(id: number): Promise<WriteResult> {
      try {
        fake.claudeWaits();
      } catch (waits) {
        throw { said: String(waits), shown: String(waits) } satisfies BringBackRefused;
      }
      return fake.bringBack(id);
    },
    importChecks: [] as { track: string | null; bar: number }[],
    refuseImport: null as string | null,
    async claudeMayImport(track: string | null, bar: number): Promise<void> {
      fake.importChecks.push({ track, bar });
      fake.claudeWaits();
      if (fake.refuseImport !== null) throw fake.refuseImport;
    },
    async listSetAside(): Promise<string> {
      fake.listCalls += 1;
      if (fake.setAside.length === 0) return "No proposals are set aside.";
      return fake.setAside.map((kept) => `${kept.id}: ${kept.why}; ${whetherInWords(fake, kept)}`).join("\n");
    },
    async pickVariation(id: number, trackId: number | null, index: number): Promise<ProjectView> {
      fake.pickCalls.push({ trackId, index });
      const open = fake.openProposal;
      const onARow = trackId === null || open?.tracks.some((row) => row.trackId === trackId);
      if (open && open.id === id && index < open.variations.length && onARow) {
        fake.picks = withPick(fake.picks, trackId, index);
        fake.openProposal = { ...open, ...picksShown(open.variations), hearing: "proposal", notApplied: null };
      }
      return { ...project, proposal: fake.openProposal };
    },
    refusePick: null as string | null,
    async pickVariationNamed(track: string, variation: string): Promise<WriteResult> {
      fake.pickNamedCalls.push({ track, variation });
      if (fake.refusePick !== null) throw fake.refusePick;
      const open = fake.openProposal;
      const index = open?.variations.findIndex((v) => v.label === variation) ?? -1;
      if (open && index < 0 && (variation === LEFT_OUT || variation === TAKEN_IN)) return leftOutByName(open, track, variation === LEFT_OUT);
      const marked = barsMarkedBy(variation);
      if (open && index < 0 && marked !== undefined) {
        const proposal = await fake.takeOnlyBars(open.id, marked);
        return { summary: marked ? `Marked ${variation.slice("only ".length)}.` : "Marked every bar again.", project: proposal };
      }
      if (!open || index < 0) throw `nothing was picked: the open proposal has no variation "${variation}".`;
      const trackId = track === "" ? null : open.tracks.find((row) => row.name === track)?.trackId;
      if (trackId === undefined) throw `nothing was picked: the open proposal does not change a track named "${track}".`;
      const proposal = await fake.pickVariation(open.id, trackId, index);
      return { summary: `Picked variation "${variation}".`, project: proposal };
    },
    async hear(side: Hearing): Promise<ProjectView> {
      fake.hearCalls.push(side);
      if (fake.openProposal) fake.openProposal = { ...fake.openProposal, hearing: side };
      return { ...project, proposal: fake.openProposal };
    },
    contextCalls: [] as Selected[],
    apiKey: "test-key" as string | null,
    toolRequestCalls: [] as { tool: string; fields: Readonly<Record<string, unknown>>; said: string }[],
    async toolRequest(tool: string, fields: Readonly<Record<string, unknown>>, said: string): Promise<unknown> {
      fake.toolRequestCalls.push({ tool, fields, said });
      return fakeCoreRequest(tool as ToolName, fields, said);
    },
    lookAtWindowCalls: 0,
    async lookAtWindow(): Promise<Blob> {
      fake.lookAtWindowCalls += 1;
      return new Blob([windowPictured()], { type: "image/png" });
    },
    restartPluginNamedCalls: [] as string[],
    restartPluginTold: 'Restarted the plugins on "Vocal Guide": they are running now.' as string,
    async restartPluginNamed(track: string): Promise<string> {
      fake.restartPluginNamedCalls.push(track);
      return fake.restartPluginTold;
    },
    checkMixCalls: [] as MixCheckAsked[],
    mixChecked: "Masking around 63 Hz (45 Hz–89 Hz): “Bass” (−18.0 dB) and “Kick” (−19.5 dB) are both strong there at once for 3.6 s of the 4.0 s either is heard, from bar 1 beat 1." as string,
    async checkMix(asked: MixCheckAsked): Promise<string> {
      fake.checkMixCalls.push(asked);
      return fake.mixChecked;
    },
    pluginControlsCalls: [] as { track: string; place: number; words: string }[],
    pluginControlsListed: "\"Fake EQ\", effect 1 on \"Bass\", has 1 control:\nGain: -24 to 24 dB, now 0\n" as string,
    async pluginControls(track: string, place: number, words: string): Promise<string> {
      fake.pluginControlsCalls.push({ track, place, words });
      return fake.pluginControlsListed;
    },
    async readRegion(startBar: number, endBar: number): Promise<string> {
      fake.regionCalls.push({ startBar, endBar });
      return fake.region(startBar, endBar);
    },
    contextShowing: [] as (number | null)[],
    async chatContext(selected: Selected, showing: number | null) {
      fake.contextCalls.push(selected);
      fake.contextShowing.push(showing);
      if ("clip" in selected) return `Selected: clip ${selected.clip}`;
      return selected.notes.length === 0 ? "Nothing is selected." : `Selected: ${selected.notes.length} notes`;
    },
    clipAtCalls: [] as { trackId: number; tick: number }[],
    async clipAt(trackId: number, tick: number): Promise<number> {
      fake.clipAtCalls.push({ trackId, tick });
      const clips = afterSteps.tracks.find((each) => each.id === trackId)?.clips ?? [];
      const playing = clips.find((clip) => clip.startTick <= tick && tick < clip.endTick);
      if (!playing) throw `the fake core has no clip at tick ${tick} of track ${trackId}`;
      return playing.id;
    },
    async notesStartingIn(trackId: number, span: BarsAndBeats, pitches: string): Promise<NoteRef[]> {
      if (!afterSteps.tracks.some((each) => each.id === trackId)) throw `the fake core has no track ${trackId}`;
      return fakeNotesStartingIn(afterSteps, trackId, span, pitches);
    },
    async notesNamed(trackId: number, lines: string): Promise<NoteRef[]> {
      if (!afterSteps.tracks.some((each) => each.id === trackId)) throw `the fake core has no track ${trackId}`;
      return fakeNotesNamedByPitch(afterSteps, trackId, lines);
    },
    async selectionInWords(notes: NoteRef[]): Promise<string> {
      return notes.length === 0 ? "Nothing is selected.\n" : `Selected: ${notes.length} notes\n`;
    },
    async getApiKey(): Promise<string | null> {
      return fake.apiKey;
    },
    async setApiKey(key: string) {
      fake.apiKey = key;
    },
    setOpenProposalAside: (why: WhySetAside) => setOpenAside(why),
    emitPlayhead: (_tick: number) => {},
    onPlayhead: listenedBy<number>((emit) => {
      fake.emitPlayhead = emit;
    }),
    emitLevels: (_levels: readonly LevelView[]) => {},
    onLevels: listenedBy<readonly LevelView[]>((emit) => {
      fake.emitLevels = emit;
    }),
    emitBusLevels: (_levels: readonly BusLevelView[]) => {},
    onBusLevels: listenedBy<readonly BusLevelView[]>((emit) => {
      fake.emitBusLevels = emit;
    }),
    emitMasterLevel: (_sides: readonly MasterSideView[]) => {},
    onMasterLevel: listenedBy<readonly MasterSideView[]>((emit) => {
      fake.emitMasterLevel = emit;
    }),
    emitSoundStopped: (_stopped: boolean) => {},
    onSoundStopped: listenedBy<boolean>((emit) => {
      fake.emitSoundStopped = emit;
    }),
    emitTransport: (_transport: TransportView) => {},
    onTransport: listenedBy<TransportView>((emit) => {
      fake.emitTransport = emit;
    }),
    emitRecorded: (_recorded: RecordedView) => {},
    emitMicRefused: () => {},
    onMicRefused: listenedBy<void>((emit) => {
      fake.emitMicRefused = () => emit(undefined);
    }),
    emitMicHeard: (_heard: MicHeardView) => {},
    onMicHeard: listenedBy<MicHeardView>((emit) => {
      fake.emitMicHeard = emit;
    }),
    onRecorded: listenedBy<RecordedView>((emit) => {
      fake.emitRecorded = emit;
    }),
    emitLiveNotes: (_live: LiveNotesView) => {},
    onLiveNotes: listenedBy<LiveNotesView>((emit) => {
      fake.emitLiveNotes = emit;
    }),
    emitKeyboards: (_opened: KeyboardName[]) => {},
    onKeyboards: listenedBy<KeyboardName[]>((emit) => {
      fake.emitKeyboards = emit;
    }),
    editorAsks: 0,
    editorAnswers: new Map<number, (answer: EditorAnswer) => void>(),
    askEditor: (_ask: EditorAsk): Promise<EditorAnswer> => Promise.reject(new Error("nothing listens for the shell's asks")),
    onEditorAsked: listenedBy<EditorAsked>((emit) => {
      fake.askEditor = (ask) =>
        new Promise((answered) => {
          const id = fake.editorAsks++;
          fake.editorAnswers.set(id, answered);
          emit({ id, ask });
        });
    }),
    async answerEditor(id: number, answer: EditorAnswer) {
      fake.editorAnswers.get(id)?.(answer);
      fake.editorAnswers.delete(id);
    },
    emitOutsideWork: (_work: OutsideWork) => {},
    onOutsideWork: listenedBy<OutsideWork>((emit) => {
      fake.emitOutsideWork = emit;
    }),
    async outsideWrites(app: string, write: NotesWrite): Promise<void> {
      const { project: view } = await fake.writeNotes(write);
      fake.emitOutsideWork({ ...NO_OUTSIDE_WORK, app, proposal: view.proposal?.id ?? null, project: view });
    },
    async outsideBringsBack(app: string, from: number): Promise<void> {
      const { project: view } = await fake.bringBack(from);
      fake.emitOutsideWork({ ...NO_OUTSIDE_WORK, app, proposal: view.proposal?.id ?? null, broughtBackFrom: from, project: view });
    },
    async outsideSets(app: string, settings: ProjectSettings): Promise<void> {
      const { step, changes, project: view } = await fake.setProject(settings);
      fake.emitOutsideWork({ ...NO_OUTSIDE_WORK, app, settings: [{ step, changes }], project: view });
    },
    aiAppsNow: NO_AI_APPS,
    refuseListening: null as string | null,
    async aiApps(): Promise<AiAppsView> {
      return fake.aiAppsNow;
    },
    async setLettingAiAppsConnect(on: boolean): Promise<AiAppsView> {
      const refused = on ? fake.refuseListening : null;
      fake.aiAppsNow = { ...fake.aiAppsNow, on: on && refused === null, notice: null };
      return { ...fake.aiAppsNow, notice: refused };
    },
    async takeBackAiApp(name: string): Promise<AiAppsView> {
      fake.aiAppsNow = { ...fake.aiAppsNow, apps: fake.aiAppsNow.apps.filter((app) => app.name !== name) };
      return fake.aiAppsNow;
    },
    installs: 0,
    refuseInstall: null as string | null,
    async installInClaudeDesktop(): Promise<void> {
      if (fake.refuseInstall !== null) throw fake.refuseInstall;
      fake.installs += 1;
    },
    emitAiAppsChanged: (_apps: AiAppsView) => {},
    onAiAppsChanged: listenedBy<AiAppsView>((emit) => {
      fake.emitAiAppsChanged = emit;
    }),
    aiAppsChange(apps: AiAppsView) {
      fake.aiAppsNow = apps;
      fake.emitAiAppsChanged(apps);
    },
  } satisfies Bridge & Record<string, unknown>;
  heedingWhetherTheMusicIsUnsaved(fake);
  showingTheKeptList(fake);
  function setOpenAside(why: WhySetAside) {
    const open = fake.openProposal;
    fake.openProposal = null;
    if (!open) return;
    fake.closed.set(open.id, { proposal: open, partsOf: fake.partsOf, picks: fake.picks });
    fake.setAside = [keptView(open, why), ...fake.setAside];
  }
  async function leftOutByName(open: ProposalView, track: string, leftOut: boolean): Promise<WriteResult> {
    if (open.tracks.length < 2) throw "nothing was left out: the open proposal changes one track only.";
    const trackId = open.tracks.find((row) => row.name === track)?.trackId;
    if (trackId === undefined) throw "nothing was left out: name the track to leave out or take back in.";
    const proposal = await fake.leaveOut(open.id, trackId, leftOut);
    return { summary: leftOut ? `Left the track "${track}" out.` : `Took the track "${track}" back in.`, project: proposal };
  }
  function setTheLeftOutAside(accepted: ProposalView) {
    const leftOut = fake.picks.leftOut;
    if (leftOut.size === 0) return;
    const partsOf = new Map([...fake.partsOf].map(([label, parts]) => [label, parts.filter((part) => leftOut.has(part.trackId))]));
    const picks = { ...fake.picks, leftOut: new Set<number>() };
    const shown = pickedView(accepted.variations.map(({ label }) => partsOf.get(label) ?? []), picks, nameOf);
    const rest: ProposalView = { ...accepted, ...shown, notApplied: null };
    fake.closed.set(accepted.id, { proposal: rest, partsOf, picks });
    fake.setAside = [keptView(rest, "leftOut"), ...fake.setAside];
  }
  function nameOf(trackId: number) {
    return project.tracks.find((t) => t.id === trackId)?.name ?? `Track ${trackId}`;
  }
  function keptView(open: ProposalView, why: WhySetAside): SetAsideView {
    const { id, pickedForAll, variations, tracks } = open;
    return { id, why, pickedForAll, variations, tracks, cantBringBack: null };
  }
  function keepLockedTracksOut() {
    const open = fake.openProposal;
    if (!open) return;
    fake.picks = { ...fake.picks, keptOut: new Set(afterMixing.tracks.filter((shown) => shown.locked).map((shown) => shown.id)) };
    fake.openProposal = { ...open, ...picksShown(open.variations) };
  }
  function picksShown(variations: readonly VariationView[]): PickedView {
    return pickedView(
      variations.map(({ label }) => fake.partsOf.get(label) ?? []),
      fake.picks,
      nameOf,
      startOf,
    );
  }
  function startOf(note: NoteRef): number | undefined {
    return project.notes.find((each) => each.clipId === note.clipId && each.noteId === note.noteId)?.startTick;
  }
  function proposalState(): ProposalState {
    return { open: fake.openProposal, partsOf: fake.partsOf, picks: fake.picks, setAside: fake.setAside };
  }
  function pieceToUndo(): FakePiece | undefined {
    const piece = fake.pieces.at(-1);
    return piece && fake.openProposal === piece.after.open ? piece : undefined;
  }
  function pieceToRedo(): FakePiece | undefined {
    const piece = fake.piecesUndone.at(-1);
    return piece && fake.openProposal === piece.before.open ? piece : undefined;
  }
  function withAPieceUndone<Result extends EditResult>(result: Result): Result {
    const piece = pieceToUndo();
    if (!piece) return result;
    fake.pieces.pop();
    fake.piecesUndone.push(piece);
    return withProposalAt(result, piece.before);
  }
  function undoesOrRedoesAPiece(step: HandStep): boolean {
    if (step.type === "undo" || step.type === "undoStep") return pieceToUndo() !== undefined;
    return step.type === "redo" && pieceToRedo() !== undefined;
  }
  function withProposalAt<Result extends EditResult>(result: Result, state: ProposalState): Result {
    fake.openProposal = state.open;
    fake.partsOf = state.partsOf;
    fake.picks = state.picks;
    fake.setAside = state.setAside;
    return { ...result, project: { ...result.project, proposal: state.open, setAside: state.setAside } };
  }
  function barsAccepted(open: ProposalView, onlyBars: TickSpan): AcceptResult {
    const before = proposalState();
    const result = fake.respondAccept();
    const restOf = (part: FakePart) => (fake.picks.leftOut.has(part.trackId) ? part : cutAt(part, onlyBars, startOf).rest);
    fake.partsOf = new Map([...fake.partsOf].map(([label, parts]) => [label, parts.flatMap((part) => restOf(part) ?? [])]));
    fake.picks = { ...fake.picks, onlyBars: null };
    const rest: ProposalView = { ...open, ...picksShown(open.variations), barsAccepted: [...(open.barsAccepted ?? []), onlyBars], hearing: "proposal", notApplied: null };
    const stillTaking = rest.tracks.some((row) => !row.leftOut && row.notes > 0);
    fake.openProposal = stillTaking ? rest : null;
    if (!stillTaking) setTheLeftOutAside(rest);
    fake.pieces.push({ before, after: proposalState() });
    fake.piecesUndone = [];
    return { ...result, project: { ...result.project, proposal: fake.openProposal } };
  }
  function keptToSave(): KeptInTheChatFile {
    const open = fake.openProposal;
    const closed = new Map(fake.closed);
    if (!open) return { setAside: fake.setAside.slice(0, MOST_KEPT), closed };
    closed.set(open.id, { proposal: open, partsOf: new Map(fake.partsOf), picks: fake.picks });
    return { setAside: [keptView(open, "saved"), ...fake.setAside].slice(0, MOST_KEPT), closed };
  }
  function keepWhatTheChatFileKept(name: string) {
    const kept = fake.keptIn[name];
    if (!kept) return;
    fake.setAside = [...kept.setAside];
    kept.closed.forEach((closed, id) => fake.closed.set(id, closed));
    const named = (fake.chats[name] ?? []).flatMap(({ proposal }) => (proposal?.outcome === "setaside" ? [proposal.id] : []));
    fake.proposalsOpened = Math.max(fake.proposalsOpened, ...kept.setAside.map((each) => each.id), ...named);
  }
  function forgetProposals() {
    fake.openProposal = null;
    fake.setAside = [];
    fake.closed.clear();
  }
  function joined(open: ProposalView, label: string, part: FakePart): ProposalView {
    const refusal = mixedLabelRefusal(open, label);
    if (refusal !== null) throw refusal;
    fake.partsOf.set(label, withPartFor(fake.partsOf.get(label) ?? [], part));
    const variations = withVariation(open.variations, label);
    return { ...open, variations, ...picksShown(variations), notApplied: null };
  }
  function opened(label: string, part: FakePart): ProposalView {
    setOpenAside("replaced");
    fake.proposalsOpened += 1;
    fake.partsOf = new Map([[label, [part]]]);
    fake.picks = PICK_THE_FIRST;
    return newProposal(fake.proposalsOpened, label, part, nameOf);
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
  async function unrecordedWrites<T>(writes: () => Promise<T>): Promise<T> {
    const recorded = fake.writeCalls.length;
    try {
      return await writes();
    } finally {
      fake.writeCalls.length = recorded;
    }
  }
  let folderAskedAbout: NamedProject | null = null;

  async function openedUnlessAskingFirst(chosen: NamedProject | null): Promise<OpenedProject | AskFirst | null> {
    if (chosen === null) return null;
    if (fake.holdOpen) await new Promise<void>((finished) => (fake.finishOpen = finished));
    const changedLate = fake.changedLateSoAskFirst.shift();
    folderAskedAbout = changedLate ? chosen : null;
    if (changedLate) return { askFirst: changedLate };
    if (fake.refuseOpen !== null) throw fake.refuseOpen;
    fake.reopenForgone = true;
    anotherProjectSwappedIn();
    savedIn(chosen.name);
    reportStopped();
    forgetProposals();
    keepWhatTheChatFileKept(chosen.name);
    return { ...chosen, notice: fake.noticeOnOpen };
  }

  function anotherProjectSwappedIn() {
    fake.pluginsProject += 1;
  }

  function savedIn(name: string | null) {
    fake.savedAs = name;
    fake.conversationWaiting = false;
  }

  function reportTransport(next: TransportView) {
    if (next.playing === transport.playing && next.recording === transport.recording && next.countInBeat === transport.countInBeat) return;
    transport = next;
    fake.emitTransport(transport);
  }
  function reportStopped() {
    reportTransport({ playing: false, recording: false, countInBeat: null });
  }
  return fake;
}

function preferencesChanged(kept: readonly Preference[], change: PreferenceChange): Preference[] {
  if (change.action === "add") return [...kept, { text: change.text.trim(), added: change.added }];
  if (change.action === "edit") return kept.map((each, at) => (at === change.at ? { ...each, text: change.text.trim() } : each));
  if (change.action === "delete") return kept.filter((_, at) => at !== change.at);
  return [];
}
