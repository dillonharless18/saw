import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Brain } from "./model/brain";
import type { ChatOnReopen } from "./model/chatOnReopen";
import type { Checklist } from "./model/checklist";
import type { MixCheckAsked } from "./model/mixCheck";
import type { Picture } from "./model/provider";
import type { ClickSound } from "./settings/click";
import type { KeptColourThemes, YourColourTheme } from "./themes/yours";
import type { PaneWidths } from "./paneSizes";
import type { TrackHeadPart, TrackHeads } from "./trackHeads";
import type { TrackColour } from "./trackColours";
import type { TrackMenuChoice, TrackMenuLook } from "./trackMenuBar";
import type { Theme } from "./settings/theme";
import type { StripKept } from "./strip/stripChoice";
import type { ToolbarHidden } from "./toolbar/toolbarItems";

export type EffectStrip = { strip: "track"; track: TrackId } | { strip: "bus"; bus: BusId } | { strip: "master" };

export type PluginStopped = EffectStrip & { notice: string; project: number };

export interface EffectControl {
  id: number;
  name: string;
  unit: string;
  least: number;
  most: number;
  value: number;
  rest: number;
  valueNames: string[];
  row: number;
}

export interface KnobView {
  id: number;
  name: string;
  unit: string;
  least: number;
  most: number;
  logarithmic: boolean;
  valueNames: string[];
  value: number;
  offered: boolean;
  curve: CurvePoint[];
}

export type KnobsState = "read" | "missing" | "notRunning";

export interface EffectKnobsView {
  of: EffectStrip;
  place: number;
  slot: number;
  effect: string;
  state: KnobsState;
  knobs: KnobView[];
}

export interface ExportProgress {
  now: string;
  still: string;
}

export interface ExportFinished {
  words: string;
  inFinder: string | null;
}

export interface BounceFinished {
  words: string;
  project: ProjectView | null;
}

export interface TrackExported {
  words: string;
  fileName: string;
  inFinder: string;
}

export type FoundPlugin = { id: string; name: string; maker: string };

export const EFFECT_KINDS = ["EQ", "Dynamics", "Delay", "Reverb", "Modulation", "Distortion", "Filter", "Pitch", "Other"] as const;

export type EffectKind = (typeof EFFECT_KINDS)[number];

export type FoundEffect = FoundPlugin & { kind: EffectKind; drawn: boolean };

export type EffectSlotId = number;

export type PluginNotRunning = { of: EffectStrip; effect?: number; slot?: EffectSlotId; state: "starting" | "late" | "missing" };

export interface PluginsView {
  scanning: boolean;
  found: FoundPlugin[];
  effects: FoundEffect[];
  notRunning: PluginNotRunning[];
}

export type PluginsTold = PluginsView & { readonly project: number };

export type Tick = number;

export interface CurvePoint {
  tick: Tick;
  value: number;
  bend?: number;
}

export type Pitch = number;

export type PitchClass = number;

export type TrackId = number;
export type BusId = number;

export type StepId = number;

export type ProposalId = number;

export type ScaleId = string;

export type Sound = string;

export const AUDIO: Sound = "audio";

export const isAudioTrack = (track: Pick<TrackView, "sound">): boolean => track.sound === AUDIO;

export const playsOneNoteAtATime = (track: Pick<TrackView, "sound">, sounds: readonly SoundView[]): boolean =>
  sounds.some((sound) => sound.id === track.sound && sound.oneNoteAtATime);

export type Velocity = number;

export type FaderLevel = number;

export type KeyboardName = string;

export type LeftAsItIs = null;

export type Unsubscribe = () => void;

export interface Preference {
  text: string;
  added: string;
}

export type PreferenceChange =
  | { action: "add"; text: string; added: string }
  | { action: "edit"; at: number; text: string }
  | { action: "delete"; at: number }
  | { action: "deleteAll" };

export type RecordInput = "keys" | "voice";

export type RecordAnswer = "recording" | "noMicrophone";
export type DictationAnswer = "listening" | "refused" | "notOnDevice" | "noMicrophone" | "recording";
export type DictationEnded = "micRefused" | "failed" | "dictationOff" | { stopped: string };

export interface MicHeardView {
  level: number;
  pitch: Pitch | null;
}

export type LayoutChosen = { type: "apply"; name: string } | { type: "saveAs" } | { type: "update"; name: string };

export type Arrangement = "write" | "mix";

type WordsByLanguage = Readonly<Record<string, Readonly<Record<string, string>>>>;

export type StressOverrides = WordsByLanguage;

export type SongStresses = WordsByLanguage;

export type WordStressChange = { action: "set"; word: string; stresses: string } | { action: "remove"; word: string } | { action: "clear" };

export type SyllableSplits = WordsByLanguage;

export type WordWays = WordsByLanguage;

export interface PlaceRef extends NoteRef {
  trackId: TrackId;
}

export interface PlaceMark extends PlaceRef {
  language: string;
  word: string;
  stresses: string;
}

export type SectionKind = "intro" | "verse" | "preChorus" | "chorus" | "bridge" | "break" | "tag" | "outro" | "other";

export interface SectionView {
  id: number;
  name: string;
  kind: SectionKind;
  startTick: Tick;
  endTick: Tick;
}

export interface ProjectView {
  edition: number;
  tempoBpm: number;
  timeSignature: TimeSignature;
  ticksPerBeat: number;
  ticksPerBar: number;
  lengthBars: number;
  lengthTicks: Tick;
  cycleRange: { startTick: Tick; endTick: Tick };
  cycleOn: boolean;
  key: KeyView | null;
  tracks: TrackView[];
  othersShown: boolean;
  recordInput: RecordInput;
  keySnap: boolean;
  metronomeOn: boolean;
  countInOn: boolean;
  recordSnap: boolean;
  lens: ProjectLens;
  tone: KeptTone | null;
  songStresses: SongStresses;
  stressOverrides: StressOverrides;
  syllableSplits: SyllableSplits;
  wordWays: WordWays;
  placeStresses: readonly PlaceMark[];
  clipsShown: boolean;
  soundMenus: boolean;
  gridTicks: Tick;
  toolbarHidden: ToolbarHidden;
  trackHeads: TrackHeads;
  paneWidths: PaneWidths;
  songMapHeight: number;
  arrangement: Arrangement;
  sections: SectionView[];
  masterVolume: number;
  masterVolumeCurve: CurvePoint[];
  buses: BusView[];
  masterEffects: string[];
  masterEffectsOn: boolean[];
  masterEffectSlots: EffectSlotId[];
  effectKnobs: EffectKnobsView[];
  restVolume: FaderLevel;
  sounds: SoundView[];
  pads: PadView[];
  kindsOfChange: KindOfChangeView[];
  trackId: TrackId | null;
  notes: NoteView[];
  repeats: RepeatView[];
  proposal: ProposalView | null;
  setAside: SetAsideView[];
  doneSteps: StepId[];
  redoStep: StepId | null;
  unsaved: boolean;
}

export interface BusView {
  id: BusId;
  name: string;
  volume: FaderLevel;
  pan: number;
  muted: boolean;
  soloed: boolean;
  keptHeardBy: string[];
  effects: string[];
  effectsOn: boolean[];
  effectSlots: EffectSlotId[];
  sends: SendView[];
  busesItMaySendTo: BusId[];
}

export type BusSetting = { type: "muted"; on: boolean } | { type: "soloed"; on: boolean } | { type: "volume"; volume: FaderLevel };

export interface SendView {
  busId: BusId;
  amount: number;
  curve: CurvePoint[];
}

export interface SoundView {
  id: Sound;
  name: string;
  kit: boolean;
  oneNoteAtATime: boolean;
  lowPitch: Pitch;
  highPitch: Pitch;
  defaults: SoundSettings | null;
}

export type Wave =
  | { type: "saw" }
  | { type: "twoSaws"; apart: number }
  | { type: "pulse"; width: number }
  | { type: "fm"; depth: number; ratio: number }
  | { type: "sines"; levels: number[] };

export interface SoundSettings {
  wave: Wave;
  gain: number;
  attackS: number;
  decayS: number;
  sustainLevel: number;
  releaseS: number;
  settledCutoffHz: number;
  openingCutoffHz: number;
  openingFadesS: number;
  sineUnder: number;
  vibratoDepth: number;
  breath: number;
}

export interface PadView {
  pitch: Pitch;
  name: string;
}

export interface KindOfChangeView {
  kind: string;
  wording: string;
}

export interface TrackView {
  id: TrackId;
  name: string;
  sound: Sound;
  soundSettings: SoundSettings | null;
  glideMs: number;
  pan: number;
  panCurve: CurvePoint[];
  sends: SendView[];
  busesItMaySendTo: BusId[];
  outputBus: BusId | null;
  muted: boolean;
  soloed: boolean;
  volume: FaderLevel;
  volumeCurve: CurvePoint[];
  shownOnOthers: boolean;
  showsOthers: boolean;
  folded: boolean;
  colour: TrackColour;
  locked: boolean;
  plugin: string | null;
  pluginSound: string | null;
  effects: string[];
  effectsOn: boolean[];
  effectSlots: EffectSlotId[];
  clips: ClipView[];
}

export type ClipId = number;

export type ClipKind = "midi" | "audio" | "missingAudio";

export type AudioFileKey = number;

export interface WaveformSource {
  fileKey: AudioFileKey;
  rate: number;
  sourceStartFrame: number;
  firstFrame: number;
  endFrame: number;
  framesATick: number;
}

export interface PeaksView {
  peaksASecond: number;
  lows: number[];
  highs: number[];
}

export interface ClipView {
  id: ClipId;
  name: string;
  startTick: Tick;
  lengthTicks: Tick;
  endTick: Tick;
  loopEndTick: Tick;
  offsetTicks: Tick;
  kind: ClipKind;
  waveform: WaveformSource | null;
  audioReachTick: Tick | null;
  fades: ClipFades | null;
  crossfade: ClipCrossfade | null;
}

export type ClipPlacement = Pick<ClipView, "id" | "name" | "kind" | "startTick" | "endTick" | "loopEndTick">;

export interface ClipCrossfade {
  nextClipId: ClipId;
  joinTick: Tick;
  heardFrames: number;
  longestFrames: number;
  rate: number;
  refused: string | null;
}

export interface ClipFades {
  inFrames: number;
  outFrames: number;
  rate: number;
  roomFrames: number;
  crossfadeInFrames: number;
  crossfadeOutFrames: number;
  soundEndTick: Tick;
}

export type TrackSetting =
  | { type: "muted"; on: boolean }
  | { type: "soloed"; on: boolean }
  | { type: "volume"; volume: FaderLevel }
  | { type: "shownOnOthers"; on: boolean }
  | { type: "showsOthers"; on: boolean }
  | { type: "folded"; on: boolean };

export interface KeyChoice {
  root: PitchClass;
  scale: ScaleId;
}

export interface KeyView extends KeyChoice {
  pitchClasses: PitchClass[];
}

export type ToneStep = "1/4" | "1/8" | "1/16" | "1/32";

export interface ToneSwing {
  step: ToneStep;
  percent: number;
}

export interface ToneKey {
  root: PitchClass;
  minor: boolean;
  strength: number;
  relativeStrength: number;
}

export interface DrumShares {
  low: number[];
  mid: number[];
  high: number[];
}

export interface ToneExample {
  seconds: number;
  tempoBpm: number | null;
  key: ToneKey | null;
  swing: ToneSwing | null;
  drums: { asRead: DrumShares | null; half: DrumShares | null; double: DrumShares | null };
  integratedLufs: number | null;
  crestDb: number | null;
  centroidHz: number | null;
  bandsDb: (number | null)[];
}

export type Fold = "asRead" | "half" | "double";

export interface StepShare {
  share: number;
  faint: boolean;
}

export interface DrumsReading {
  examples: number[];
  low: StepShare[];
  mid: StepShare[];
  high: StepShare[];
}

export interface TempoChoice {
  bpm: number;
  group: number;
  fold: Fold;
  examples: number[];
  drums: DrumsReading | null;
}

export interface KeyGroup {
  root: PitchClass;
  minor: boolean;
  examples: number[];
  strength: number;
  relativeRoot: PitchClass;
}

export interface SwingGroup {
  step: ToneStep;
  percent: number;
  low: number;
  high: number;
  examples: number[];
}

export interface Spread {
  median: number;
  low: number;
  high: number;
}

export interface ToneReading {
  examples: number;
  tempo: TempoChoice[];
  tempoSelected: number | null;
  key: KeyGroup[];
  keySelected: number | null;
  swing: SwingGroup[];
  swingSelected: number | null;
  integratedLufs: Spread | null;
  crestDb: Spread | null;
  centroidHz: Spread | null;
  bandsDb: (number | null)[];
}

export interface KeptTone {
  examples: ToneExample[];
  swing: ToneSwing | null;
  swingOn: boolean;
  reading: ToneReading;
}

export interface LensBlend {
  name: string;
  parts: string[];
}

export type ProjectLens = string | LensBlend | null;

export type SavedLensesTroubleCause = "damaged" | "newer" | "unreadable" | "no_folder";

export interface SavedLensesTrouble {
  cause: SavedLensesTroubleCause;
  said: string;
}

export interface SavedLensesRead {
  lenses: LensBlend[];
  trouble: SavedLensesTrouble | null;
}

export const STRESS_LIST_CAUSES = ["damaged", "newer", "unwritable", "no_folder"] as const;

export type StressListCause = (typeof STRESS_LIST_CAUSES)[number];

export interface StressListTrouble {
  cause: StressListCause;
  why: string;
  file: string;
  inFinder: string | null;
}

const isStressListCause = (cause: unknown): cause is StressListCause => STRESS_LIST_CAUSES.some((known) => known === cause);

export const isStressListTrouble = (error: unknown): error is StressListTrouble =>
  typeof error === "object" && error !== null && "cause" in error && isStressListCause(error.cause) && "why" in error && "file" in error && "inFinder" in error;

export interface ExamplesPicked {
  pick: number;
  names: string[];
}

export interface ToneAccepted {
  tempoBpm: number | null;
  key: { root: PitchClass; scale: "major" | "minor" } | null;
  lensChanged: boolean;
  lens: ProjectLens;
  examples: ToneExample[];
  swing: ToneSwing | null;
}

export interface ScaleInfo {
  id: ScaleId;
  name: string;
}

export interface ProjectSettings {
  timeSignature: TimeSignature | LeftAsItIs;
  lengthBars: number | LeftAsItIs;
  cycleStartBar: number | LeftAsItIs;
  cycleEndBar: number | LeftAsItIs;
  cycleStartBeat: number | LeftAsItIs;
  cycleEndBeat: number | LeftAsItIs;
  cycleOn: boolean | LeftAsItIs;
  tempoBpm: number | LeftAsItIs;
  key: KeyChoice | LeftAsItIs;
  clearKey: boolean;
  masterVolume: number | LeftAsItIs;
}

export type LiveSetting =
  | { type: "tempo"; bpm: number }
  | { type: "masterVolume"; percent: number }
  | { type: "trackPan"; trackId: TrackId; pan: number }
  | { type: "send"; of: EffectStrip; busId: BusId; amount: number }
  | { type: "busPan"; busId: BusId; pan: number }
  | { type: "soundSettings"; trackId: TrackId; settings: SoundSettings | null };

export type TrackChange =
  | { type: "add"; name: string | null; sound: Sound }
  | { type: "duplicate"; track: string; name: string | null }
  | { type: "rename"; track: string; name: string }
  | { type: "delete"; track: string }
  | { type: "move"; track: string; place: number }
  | { type: "setSound"; track: string; sound: Sound }
  | { type: "setGlide"; track: string; ms: number }
  | { type: "setPan"; track: string; pan: number }
  | { type: "setCurve"; track: string; setting: CurveSetting; to: string; place: number; points: PointAsked[] }
  | { type: "changePoint"; track: string; setting: CurveSetting; to: string; place: number; points: PointAsked[] }
  | { type: "setPlugin"; track: string; plugin: string }
  | { type: "clearPlugin"; track: string }
  | { type: "addEffect"; track: string; plugin: string }
  | { type: "removeEffect"; track: string; place: number }
  | { type: "moveEffect"; track: string; place: number; to: string }
  | { type: "switchEffect"; track: string; place: number; on: boolean }
  | { type: "setSoundSettings"; track: string; settings: string }
  | { type: "setPluginControls"; track: string; place: number; controls: string }
  | { type: "addBus"; name: string | null }
  | { type: "renameBus"; bus: string; name: string }
  | { type: "deleteBus"; bus: string }
  | { type: "route"; track: string; to: string }
  | { type: "setSend"; track: string; to: string; amount: number }
  | { type: "removeSend"; track: string; to: string };

export const CURVE_SETTINGS = ["volume", "pan", "master_volume", "send", "control"] as const;

export type CurveSetting = (typeof CURVE_SETTINGS)[number];

export interface PointAsked {
  at: string;
  value: number | string;
  bend: number;
}

export type ClipChange =
  | { type: "split"; track: string; bar: number }
  | { type: "rename"; track: string; bar: number; name: string }
  | { type: "delete"; track: string; bar: number }
  | { type: "move"; track: string; bar: number; toBar: number; toTrack: string | null }
  | { type: "duplicate"; track: string; bar: number; toBar: number | null; toTrack: string | null }
  | { type: "resize"; track: string; bar: number; startBar: number | null; endBar: number | null }
  | { type: "loop"; track: string; bar: number; endBar: number }
  | { type: "unloop"; track: string; bar: number }
  | { type: "create"; track: string; startBar: number; endBar: number; name: string }
  | { type: "fade"; track: string; bar: number; end: FadeEnd; seconds: number }
  | { type: "crossfade"; track: string; bar: number; seconds: number }
  | { type: "import"; track: string | null; bar: number; pick?: AudioPick };

export type FadeEnd = "in" | "out";

export interface SettingsResult {
  summary: string;
  changes: string[];
  step: StepId;
  project: ProjectView;
}

export interface MixResult {
  summary: string;
  changes: string[];
  step: StepId | null;
  project: ProjectView;
}

export interface StepUndoResult extends EditResult {
  undone: boolean;
}

export interface NamedProject {
  project: ProjectView;
  name: string;
}

export interface OpenedProject {
  project: ProjectView;
  name: string | null;
  notice: string | null;
}

export type KeptVersionState = "named" | "damaged" | "newer";

export interface KeptVersion {
  readonly id: string;
  readonly name: string | null;
  readonly kept: string;
  readonly state: KeptVersionState;
}

export interface AskFirst {
  askFirst: ProjectView;
}

export const asksFirst = (answer: object): answer is AskFirst => "askFirst" in answer;

export interface ProjectOpening {
  name: string;
  started: number;
  of: number;
}

export type AudioPick = number;

export interface AudioPicked {
  pick: AudioPick;
  name: string;
}

export type ChatSaved = "written" | "waitingForFirstSave" | "waitingForMusicSave";

export interface ChatSummary {
  text: string;
  covers: number;
}

export interface SavedChatEntry {
  from: "user" | "claude" | "notice";
  text: string;
  proposal?: PastProposal;
  settings?: PastSettingsChange[];
  steps?: string[];
  app?: string;
  lyrics?: number[];
  pictures?: Picture[];
  checklist?: Checklist;
}

export interface LyricsSection {
  name: string;
  lines: string[];
}

export interface Lyrics {
  title: string;
  sections: LyricsSection[];
}

export interface LyricsVersion {
  saved: number;
  lyrics: Lyrics;
}

export interface LyricsCard {
  id: number;
  made: number;
  claudes?: Lyrics;
  yours: Lyrics;
  versions: LyricsVersion[];
}

export type PastProposal =
  | { outcome: "accepted"; variation: string | null; added: number; undone: boolean; tracks?: TrackRow[]; leftOut?: string[]; id?: ProposalId }
  | { outcome: "setaside"; id: ProposalId }
  | { outcome: "discarded" };

export interface TrackRow {
  name: string;
  notes: number;
  kinds: KindCount[];
  summary?: string;
}

export interface KindCount {
  kind: string;
  notes: number;
}

export interface PastSettingsChange {
  changes: string[];
  undone: boolean;
}

export interface SteppedChangeView {
  step: StepId;
  changes: string[];
}

export interface OutsideWork {
  app: string;
  proposal: ProposalId | null;
  broughtBackFrom: ProposalId | null;
  settings: SteppedChangeView[];
  mixed: string[];
  project: ProjectView;
}

export interface BarsAndBeats {
  startBar: number;
  startBeat: number | null;
  endBar: number;
  endBeat: number | null;
}

export interface TimeSignature {
  numerator: number;
  denominator: number;
}

export interface ProposedNote {
  pitch: Pitch;
  startTick: Tick;
  durationTicks: Tick;
  velocity: Velocity;
  lyric: string;
}

export interface VariationView {
  label: string;
}

export interface PickRow extends TrackRow {
  trackId: TrackId;
  picked: number;
  leftOut: boolean;
  keptOut?: boolean;
  summary: string;
}

export interface ProposalPart {
  trackId: TrackId;
  range: { startTick: Tick; endTick: Tick };
  removed: NoteRef[];
  added: ProposedNote[];
  clips: { startTick: Tick; endTick: Tick }[];
}

export interface ProposalView {
  id: ProposalId;
  variations: VariationView[];
  pickedForAll: number | null;
  tracks: PickRow[];
  parts: ProposalPart[];
  hearing: Hearing;
  notApplied: string | null;
  onlyBars?: { startTick: Tick; endTick: Tick } | null;
  barsAccepted?: { startTick: Tick; endTick: Tick }[];
}

export type Hearing = "original" | "proposal";

export type WhySetAside = "rejected" | "handEdit" | "undo" | "redo" | "replaced" | "trackChange" | "clipChange" | "cutOff" | "saved" | "leftOut";

export interface BringBackRefused {
  said: string;
  shown: string;
}

export const isBringBackRefused = (error: unknown): error is BringBackRefused =>
  typeof error === "object" && error !== null && "said" in error && "shown" in error;

export interface SetAsideView {
  id: ProposalId;
  why: WhySetAside;
  pickedForAll: number | null;
  variations: VariationView[];
  tracks: PickRow[];
  cantBringBack: string | null;
}

export interface AcceptResult extends EditResult {
  accepted: boolean;
  variation: string | null;
  tracks: PickRow[];
}

export interface NotesWrite {
  track: string;
  startBar: number;
  endBar: number;
  notes: string;
  variation?: string | null;
  into?: ProposalId | null;
  summary: string;
}

export interface BarsCopy {
  track: string | null;
  toTrack: string | null;
  fromStartBar: number;
  fromEndBar: number;
  toStartBar: number;
  times: number;
  variation: string | null;
  into: ProposalId | null;
  summary: string;
  onTop: boolean;
  toBeat: number;
}

export interface NotesCopy {
  notes: NoteRef[];
  gridTicks: Tick;
  track: string | null;
  toTrack: string | null;
  toStartBar: number;
  toBeat: number;
  times: number;
  variation: string | null;
  into: ProposalId | null;
  summary: string;
}

export interface MixChange {
  track: string;
  muted: boolean | LeftAsItIs;
  soloed: boolean | LeftAsItIs;
  volumePercent: number | LeftAsItIs;
}

export type NoteTransform =
  | { type: "transpose"; semitones: number }
  | { type: "quantise"; stepTicks: Tick }
  | { type: "swing"; stepTicks: Tick; percent: number }
  | { type: "snapEnds"; stepTicks: Tick }
  | { type: "setVelocity"; velocity: Velocity }
  | { type: "scaleVelocity"; percent: number }
  | { type: "changeVelocity"; amount: number }
  | { type: "move"; ticks: Tick }
  | { type: "setLength"; ticks: Tick }
  | { type: "scaleLength"; percent: number }
  | { type: "changeLength"; ticks: Tick }
  | { type: "shiftPad"; pads: number };

interface SelectedNotes {
  notes: NoteRef[];
  track: null;
  startBar: null;
  endBar: null;
  pitches: null;
}

interface NotesInBarsOfATrack {
  notes: null;
  track: string;
  startBar: number;
  endBar: number;
  pitches: string;
}

export type NotesTransform = (SelectedNotes | NotesInBarsOfATrack) & { transforms: NoteTransform[]; into: number | null; summary: string };

export type NotesForWords = Omit<SelectedNotes, "pitches"> | Omit<NotesInBarsOfATrack, "pitches">;

export type WordsPut = NotesForWords & { words: string; summary: string };

export interface WriteResult {
  summary: string;
  project: ProjectView;
}

export interface NoteRef {
  clipId: number;
  noteId: number;
}

export type VelocityNote = NoteRef & { velocity: Velocity };

export const sameNote = (a: NoteRef, b: NoteRef) => a.clipId === b.clipId && a.noteId === b.noteId;

export const noteKey = (r: NoteRef) => `${r.clipId}:${r.noteId}`;

export const noteKeys = (refs: readonly NoteRef[]) => new Set(refs.map(noteKey));

export type Selected = { notes: NoteRef[] } | { clip: ClipId };

export const NOTHING_SELECTED: Selected = { notes: [] };

export interface TicksInView {
  startTick: Tick;
  endTick: Tick;
}

export type EditorAsk = { type: "seen" } | { type: "show"; change: Readonly<Record<string, unknown>> };

export interface EditorAsked {
  id: number;
  ask: EditorAsk;
}

export type EditorAnswer =
  | { type: "seen"; selected: Selected; showing: TrackId | null; inView: TicksInView | null }
  | { type: "shown"; done: string[] }
  | { type: "refused"; words: string };

export interface NoteView extends NoteRef {
  trackId: TrackId;
  pitch: Pitch;
  startTick: Tick;
  durationTicks: Tick;
  velocity: Velocity;
  lyric: string;
}

export interface RepeatView {
  clipId: ClipId;
  trackId: TrackId;
  pitch: Pitch;
  startTick: Tick;
  durationTicks: Tick;
  velocity: Velocity;
}

export type FileMenuItem = "new" | "open" | "save" | "saveAs" | "keepVersion" | "keptVersions" | "exportToLogic" | "exportSongWav" | "importAudio" | "setTheTone";

export interface PluginKey {
  key: string;
  code: string;
  metaKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
  ctrlKey: boolean;
  repeat: boolean;
  typing: boolean;
}

export type EditCommand =
  | { type: "addNote"; trackId: TrackId; pitch: Pitch; startTick: Tick; durationTicks: Tick; velocity: Velocity; lyric?: string }
  | { type: "moveNotes"; notes: NoteRef[]; deltaTicks: Tick; deltaPitch: number }
  | { type: "resizeNotes"; notes: NoteRef[]; deltaTicks: Tick }
  | { type: "deleteNotes"; notes: NoteRef[] }
  | { type: "quantiseNotes"; notes: NoteRef[]; stepTicks: Tick }
  | { type: "snapNoteEnds"; notes: NoteRef[]; stepTicks: Tick }
  | { type: "swingNotes"; notes: NoteRef[]; stepTicks: Tick; percent: number }
  | { type: "setVelocities"; notes: VelocityNote[] }
  | { type: "setLyrics"; notes: (NoteRef & { lyric: string })[] }
  | { type: "setLength"; bars: number }
  | { type: "setCycle"; startTick: Tick; endTick: Tick }
  | { type: "setCycling"; on: boolean }
  | { type: "setKey"; key: KeyChoice | null }
  | { type: "renameTrack"; trackId: TrackId; name: string }
  | { type: "setTrackColour"; trackId: TrackId; colour: TrackColour }
  | { type: "setTrackLocked"; trackId: TrackId; locked: boolean }
  | { type: "addSection"; name: string; startTick: Tick; endTick: Tick }
  | { type: "renameSection"; sectionId: number; name: string }
  | { type: "setSectionRange"; sectionId: number; startTick: Tick; endTick: Tick }
  | { type: "removeSection"; sectionId: number }
  | { type: "setTrackSound"; trackId: TrackId; sound: Sound }
  | { type: "setTrackPlugin"; trackId: TrackId; pluginId: string | null }
  | { type: "addEffect"; of: EffectStrip; pluginId: string }
  | { type: "removeEffect"; of: EffectStrip; place: number }
  | { type: "moveEffect"; of: EffectStrip; place: number; onto: EffectStrip; toPlace: number }
  | { type: "switchEffect"; of: EffectStrip; place: number; on: boolean }
  | { type: "setGlideTime"; trackId: TrackId; ms: number }
  | { type: "setTrackPan"; trackId: TrackId; pan: number }
  | { type: "setSoundSettings"; trackId: TrackId; settings: SoundSettings | null }
  | { type: "removeTrack"; trackId: TrackId }
  | { type: "moveTrack"; trackId: TrackId; place: number }
  | { type: "setTempo"; bpm: number }
  | { type: "setTimeSignature"; timeSignature: TimeSignature }
  | { type: "setMasterVolume"; percent: number }
  | { type: "splitClip"; clipId: ClipId; bar: number }
  | { type: "renameClip"; clipId: ClipId; name: string }
  | { type: "deleteClip"; clipId: ClipId }
  | { type: "moveClip"; clipId: ClipId; startTick: Tick; toTrackId?: TrackId }
  | { type: "duplicateClip"; clipId: ClipId; startTick: Tick; toTrackId?: TrackId }
  | { type: "resizeClip"; clipId: ClipId; startTick: Tick; endTick: Tick }
  | { type: "loopClip"; clipId: ClipId; endTick: Tick }
  | { type: "fadeClip"; clipId: ClipId; inFrames: number; outFrames: number }
  | { type: "crossfadeClips"; clipId: ClipId; frames: number }
  | { type: "createClip"; trackId: TrackId; startTick: Tick; endTick: Tick; name: string }
  | { type: "fillGaps"; trackId: TrackId; startTick: Tick; endTick: Tick }
  | { type: "editCurve"; of: Automated; edit: CurveEdit }
  | { type: "addSend"; of: EffectStrip; place: number; busId: BusId }
  | { type: "removeSend"; of: EffectStrip; busId: BusId }
  | { type: "setSend"; of: EffectStrip; busId: BusId; amount: number }
  | { type: "renameBus"; busId: BusId; name: string }
  | { type: "removeBus"; busId: BusId }
  | { type: "routeTrack"; trackId: TrackId; busId: BusId | null }
  | { type: "setBusPan"; busId: BusId; pan: number };

export type TrackSettingAutomated = "volume" | "pan";

export type Automated = { setting: TrackSettingAutomated; trackId: TrackId } | { setting: "send"; trackId: TrackId; busId: BusId } | { setting: "masterVolume" }
  | { setting: "control"; of: EffectStrip; slot: number; control: number };

export type Which = "first" | "second";

export type CurveEdit =
  | { type: "add"; tick: Tick; value: number }
  | { type: "move"; fromTick: Tick; fromWhich: Which; tick: Tick; value: number }
  | { type: "moveOnto"; fromTick: Tick; fromWhich: Which; ontoTick: Tick; ontoWhich: Which; value: number }
  | { type: "delete"; tick: Tick; which: Which }
  | { type: "moveSeveral"; points: NamedPoint[]; byTicks: number; byValue: number }
  | { type: "deleteSeveral"; points: NamedPoint[] }
  | { type: "bend"; tick: Tick; which: Which; bend: number }
  | { type: "write"; points: CurvePoint[] }
  | { type: "clear" };

export interface NamedPoint {
  tick: Tick;
  which: Which;
}

export type AddNote = Extract<EditCommand, { type: "addNote" }>;

export type MoveClip = Extract<EditCommand, { type: "moveClip" }>;

export type DuplicateClip = Extract<EditCommand, { type: "duplicateClip" }>;

export type ResizeClip = Extract<EditCommand, { type: "resizeClip" }>;
export type LoopClip = Extract<EditCommand, { type: "loopClip" }>;
export type FadeClip = Extract<EditCommand, { type: "fadeClip" }>;
export type CrossfadeClips = Extract<EditCommand, { type: "crossfadeClips" }>;
export type FadesEdit = FadeClip | CrossfadeClips;

export type CreateClip = Extract<EditCommand, { type: "createClip" }>;

export interface EditResult {
  project: ProjectView;
  notes: NoteRef[];
}

export interface AiAppView {
  name: string;
  connected: boolean;
}

export interface AiAppsView {
  on: boolean;
  notice: string | null;
  apps: AiAppView[];
  helper: { path: string } | { missing: string };
}

export interface Bridge {
  toggle(): Promise<void>;
  record(trackId: TrackId, countIn: boolean): Promise<RecordAnswer>;
  setRecordInput(input: RecordInput): Promise<ProjectView>;
  setKeySnap(on: boolean): Promise<ProjectView>;
  setMetronome(on: boolean): Promise<ProjectView>;
  setCountIn(on: boolean): Promise<ProjectView>;
  setRecordSnap(on: boolean): Promise<ProjectView>;
  setLens(lens: ProjectLens): Promise<ProjectView>;
  wordStressesKept(language: string): Promise<Record<string, string>>;
  keepWordStresses(language: string, stresses: Record<string, string>): Promise<void>;
  startNewWordStressList(): Promise<string | null>;
  changeWordStresses(language: string, change: WordStressChange): Promise<Record<string, string>>;
  savedLenses(): Promise<SavedLensesRead>;
  keepSavedLenses(lenses: LensBlend[]): Promise<void>;
  startNewSavedLenses(): Promise<void>;
  setStressOverride(language: string, word: string, stresses: string): Promise<ProjectView>;
  setSyllableSplit(language: string, word: string, syllables: string): Promise<ProjectView>;
  setWordWay(language: string, word: string, sounds: string): Promise<ProjectView>;
  setPlaceStress(place: PlaceRef, language: string, word: string, stresses: string): Promise<ProjectView>;
  setClipsShown(shown: boolean): Promise<ProjectView>;
  setSoundMenus(shown: boolean): Promise<ProjectView>;
  setGrid(ticks: Tick): Promise<ProjectView>;
  setToolbarHidden(hidden: ToolbarHidden): Promise<ProjectView>;
  setTrackHeads(heads: TrackHeads): Promise<ProjectView>;
  setPaneWidths(widths: PaneWidths): Promise<ProjectView>;
  setSongMapHeight(height: number): Promise<ProjectView>;
  tickTrackHeads(heads: TrackHeads): Promise<void>;
  onTrackHeadChosen(callback: (part: TrackHeadPart) => void): Unsubscribe;
  showTrackMenu(look: TrackMenuLook): Promise<void>;
  onTrackMenuChosen(callback: (choice: TrackMenuChoice) => void): Unsubscribe;
  applyLayout(name: string): Promise<ProjectView>;
  saveLayoutAs(name: string): Promise<void>;
  updateLayout(name: string): Promise<void>;
  deleteLayout(name: string): Promise<void>;
  onLayoutChosen(callback: (chosen: LayoutChosen) => void): Unsubscribe;
  setArrangement(arrangement: Arrangement): Promise<ProjectView>;
  onArrangementChosen(callback: (arrangement: Arrangement) => void): Unsubscribe;
  setGridStep(step: number): Promise<void>;
  micName(): Promise<string | null>;
  startDictation(): Promise<DictationAnswer>;
  stopDictation(): Promise<void>;
  seek(tick: Tick): Promise<void>;
  auditionPad(pitch: Pitch): Promise<void>;
  trackShowing(trackId: TrackId | null): Promise<void>;
  keyboards(): Promise<KeyboardName[]>;
  getProject(): Promise<ProjectView>;
  leavingForNew(unsavedLetGo: boolean): Promise<void>;
  newProject(meter: TimeSignature): Promise<OpenedProject | AskFirst>;
  newFromDemo(): Promise<OpenedProject | AskFirst>;
  projectName(): Promise<string | null>;
  saveProject(saveAs: boolean): Promise<NamedProject | null>;
  openProject(unsavedLetGo: boolean): Promise<OpenedProject | AskFirst | null>;
  openChosenProject(unsavedLetGo: boolean): Promise<OpenedProject | AskFirst | null>;
  revertToBackup(backup: string): Promise<OpenedProject | null>;
  onRevertTo(callback: (backup: string) => void): Unsubscribe;
  keptVersions(): Promise<KeptVersion[]>;
  keepVersion(name: string): Promise<KeptVersion[]>;
  renameKeptVersion(id: string, name: string): Promise<KeptVersion[]>;
  deleteKeptVersion(id: string): Promise<KeptVersion[]>;
  openKeptVersion(id: string): Promise<OpenedProject | null>;
  onProjectOpening(callback: (opening: ProjectOpening) => void): Unsubscribe;
  exportToLogic(includeSilent: boolean): Promise<string | null>;
  exportSongWav(): Promise<string | null>;
  onExportProgress(callback: (progress: ExportProgress) => void): Unsubscribe;
  onExportFinished(callback: (finished: ExportFinished) => void): Unsubscribe;
  exportTrack(trackId: TrackId): Promise<TrackExported | null>;
  bounceTrack(trackId: TrackId): Promise<string>;
  onBounceFinished(callback: (finished: BounceFinished) => void): Unsubscribe;
  exportTrackNamed(name: string): Promise<TrackExported | null>;
  showInFinder(path: string): Promise<void>;
  onPluginStopped(callback: (stopped: PluginStopped) => void): Unsubscribe;
  restartPlugin(of: EffectStrip): Promise<void>;
  restartPluginNamed(track: string): Promise<string>;
  checkMix(asked: MixCheckAsked): Promise<string>;
  openPluginWindow(trackId: TrackId): Promise<void>;
  openEffectWindow(of: EffectStrip, place: number): Promise<void>;
  effectControls(of: EffectStrip, place: number): Promise<EffectControl[]>;
  dragEffectControl(of: EffectStrip, place: number, control: number, value: number): Promise<ProjectView>;
  settleBeforeLeaving(): Promise<ProjectView>;
  onPluginEdited(callback: (project: ProjectView) => void): Unsubscribe;
  onPluginKnobFollows(callback: (note: string) => void): Unsubscribe;
  onPluginKey(callback: (key: PluginKey) => void): Unsubscribe;
  plugins(): Promise<PluginsTold>;
  rescanPlugins(): Promise<PluginsTold>;
  onPluginsChanged(callback: (plugins: PluginsTold) => void): Unsubscribe;
  pickAudio(): Promise<AudioPicked | null>;
  pickExamples(): Promise<ExamplesPicked | null>;
  measureToneExample(pick: number, index: number): Promise<ToneExample>;
  toneReading(examples: ToneExample[]): Promise<ToneReading>;
  forgetToneExamples(): Promise<void>;
  acceptTone(accepted: ToneAccepted): Promise<SettingsResult>;
  setToneSwingOn(on: boolean): Promise<SettingsResult>;
  importAudio(pick: AudioPick, trackId: TrackId | null, bar: number): Promise<EditResult>;
  audioPeaks(fileKey: AudioFileKey): Promise<PeaksView | null>;
  loadChat(): Promise<SavedChatEntry[]>;
  loadLyrics(): Promise<LyricsCard[]>;
  loadChatSummary(): Promise<ChatSummary | null>;
  saveChat(entries: SavedChatEntry[], lyrics: LyricsCard[], summary: ChatSummary | null): Promise<ChatSaved>;
  copyText(text: string): Promise<void>;
  reopenLastProject(): Promise<OpenedProject | null>;
  settingsSetAsideNotice(): Promise<string | null>;
  setWindowTitle(title: string): Promise<void>;
  quit(): Promise<void>;
  quitIfSaved(): Promise<boolean>;
  musicUnsavedNow(): Promise<boolean>;
  callOffQuit(): Promise<void>;
  quitPromptShown(): Promise<void>;
  onQuitRequested(callback: () => void): Unsubscribe;
  onFileMenu(callback: (item: FileMenuItem) => void): Unsubscribe;
  askingBeforeDiscarding(): Promise<boolean>;
  setAskingBeforeDiscarding(asking: boolean): Promise<void>;
  onAskingBeforeDiscarding(callback: (asking: boolean) => void): Unsubscribe;
  velocityAsYouDrag(): Promise<boolean>;
  setVelocityAsYouDrag(on: boolean): Promise<void>;
  onVelocityAsYouDrag(callback: (on: boolean) => void): Unsubscribe;
  undoingClaudesMixChanges(): Promise<boolean>;
  setUndoingClaudesMixChanges(undoable: boolean): Promise<void>;
  rememberingPreferences(): Promise<boolean>;
  setRememberingPreferences(on: boolean): Promise<void>;
  preferences(): Promise<Preference[]>;
  changePreferences(change: PreferenceChange): Promise<Preference[]>;
  clickSound(): Promise<ClickSound>;
  setClickSound(sound: ClickSound): Promise<void>;
  tryTheClick(): Promise<void>;
  onClickSound(callback: (sound: ClickSound) => void): Unsubscribe;
  taughtSounds(): Promise<TaughtView>;
  startTeaching(onPad: string | null): Promise<TeachingAnswer>;
  stopTeaching(): Promise<Taught>;
  cancelTeaching(): Promise<void>;
  moveTaughtSound(id: number, pad: string): Promise<TaughtView>;
  renameTaughtSound(id: number, name: string): Promise<TaughtView>;
  deleteTaughtSound(id: number): Promise<TaughtView>;
  removeTaughtRecording(recording: number | null): Promise<TaughtView>;
  splitTaughtHit(id: number, hit: number): Promise<TaughtView>;
  playTaughtSound(id: number): Promise<void>;
  playTaughtHit(id: number, hit: number): Promise<void>;
  playTaughtPad(pad: string): Promise<void>;
  takeToFix(): Promise<TakeView | null>;
  teachTakeHit(hit: number, pad: string): Promise<TakeView | null>;
  playTakeHit(hit: number): Promise<void>;
  takeFixed(): Promise<ProjectView | null>;
  theme(): Promise<Theme>;
  setTheme(theme: Theme): Promise<void>;
  onTheme(callback: (theme: Theme) => void): Unsubscribe;
  colourTheme(): Promise<string>;
  setColourTheme(name: string): Promise<void>;
  onColourTheme(callback: (name: string) => void): Unsubscribe;
  yourColourThemes(): Promise<YourColourTheme[]>;
  keepYourColourThemes(kept: KeptColourThemes): Promise<void>;
  onYourColourThemes(callback: (themes: YourColourTheme[]) => void): Unsubscribe;
  strip(): Promise<StripKept>;
  setStrip(strip: StripKept): Promise<void>;
  onStrip(callback: (strip: StripKept) => void): Unsubscribe;
  brain(): Promise<Brain>;
  setBrain(brain: Brain): Promise<void>;
  smallJobsCheaper(): Promise<boolean>;
  setSmallJobsCheaper(on: boolean): Promise<void>;
  chatOnReopen(): Promise<ChatOnReopen>;
  setChatOnReopen(choice: ChatOnReopen): Promise<void>;
  onOpenSettings(callback: () => void): Unsubscribe;
  onOpenCustomizeToolbar(callback: () => void): Unsubscribe;
  onOpenCustomizeStrip(callback: () => void): Unsubscribe;
  onOpenTeachSounds(callback: () => void): Unsubscribe;
  onOpenAbout(callback: () => void): Unsubscribe;
  scales(): Promise<ScaleInfo[]>;
  setTrackSetting(trackId: TrackId, setting: TrackSetting): Promise<ProjectView>;
  setBusSetting(busId: BusId, setting: BusSetting): Promise<ProjectView>;
  dragSetting(setting: LiveSetting): Promise<ProjectView>;
  endDrag(): Promise<ProjectView>;
  setOthersShown(shown: boolean): Promise<ProjectView>;
  addTrack(sound: Sound): Promise<EditResult>;
  duplicateTrack(trackId: TrackId): Promise<EditResult>;
  newBus(trackIds: TrackId[]): Promise<EditResult>;
  applyCommand(command: EditCommand): Promise<EditResult>;
  applyCommands(commands: EditCommand[]): Promise<EditResult>;
  undo(): Promise<EditResult>;
  redo(): Promise<EditResult>;
  undoStep(step: StepId): Promise<StepUndoResult>;
  wouldSetAside(step: HandStep): Promise<boolean>;
  setProject(settings: ProjectSettings): Promise<SettingsResult>;
  changeTrack(change: TrackChange): Promise<SettingsResult>;
  changeClip(change: ClipChange): Promise<SettingsResult>;
  readRegion(startBar: number, endBar: number): Promise<string>;
  pluginControls(track: string, place: number, words: string): Promise<string>;
  lookAtWindow(): Promise<Blob>;
  toolRequest(tool: string, fields: Readonly<Record<string, unknown>>, said: string): Promise<unknown>;
  chatContext(selected: Selected, showing: TrackId | null): Promise<string>;
  clipAt(trackId: TrackId, tick: Tick): Promise<ClipId>;
  notesStartingIn(trackId: TrackId, span: BarsAndBeats, pitches: string): Promise<NoteRef[]>;
  notesNamed(trackId: TrackId, lines: string): Promise<NoteRef[]>;
  selectionInWords(notes: NoteRef[]): Promise<string>;
  writeNotes(write: NotesWrite): Promise<WriteResult>;
  mixTrack(change: MixChange): Promise<MixResult>;
  copyBars(copy: BarsCopy): Promise<WriteResult>;
  copyNotes(copy: NotesCopy): Promise<WriteResult>;
  transformNotes(request: NotesTransform): Promise<WriteResult>;
  putWordsOnNotes(request: WordsPut): Promise<WriteResult>;
  acceptProposal(id: ProposalId): Promise<AcceptResult>;
  rejectProposal(): Promise<ProjectView>;
  bringBack(id: ProposalId): Promise<WriteResult>;
  claudeBringsBack(id: ProposalId): Promise<WriteResult>;
  claudeMayImport(track: string | null, bar: number): Promise<void>;
  listSetAside(): Promise<string>;
  pickVariation(id: ProposalId, track: TrackId | null, index: number): Promise<ProjectView>;
  leaveOut(id: ProposalId, track: TrackId, leftOut: boolean): Promise<ProjectView>;
  takeOnlyBars(id: ProposalId, bars: readonly [number, number] | null): Promise<ProjectView>;
  pickVariationNamed(track: string, variation: string): Promise<WriteResult>;
  hear(side: Hearing): Promise<ProjectView>;
  getApiKey(): Promise<string | null>;
  setApiKey(key: string): Promise<void>;
  onPlayhead(callback: (tick: Tick) => void): Unsubscribe;
  onTransport(callback: (transport: TransportView) => void): Unsubscribe;
  onLevels(callback: (levels: readonly LevelView[]) => void): Unsubscribe;
  onBusLevels(callback: (levels: readonly BusLevelView[]) => void): Unsubscribe;
  onMasterLevel(callback: (sides: readonly MasterSideView[]) => void): Unsubscribe;
  onSoundStopped(callback: (stopped: boolean) => void): Unsubscribe;
  onRecorded(callback: (recorded: RecordedView) => void): Unsubscribe;
  onLiveNotes(callback: (live: LiveNotesView) => void): Unsubscribe;
  onMicRefused(callback: () => void): Unsubscribe;
  onMicHeard(callback: (heard: MicHeardView) => void): Unsubscribe;
  onDictationHeard(callback: (words: string) => void): Unsubscribe;
  onDictationEnded(callback: (why: DictationEnded) => void): Unsubscribe;
  onKeyboards(callback: (opened: KeyboardName[]) => void): Unsubscribe;
  onEditorAsked(callback: (asked: EditorAsked) => void): Unsubscribe;
  answerEditor(id: number, answer: EditorAnswer): Promise<void>;
  onOutsideWork(callback: (work: OutsideWork) => void): Unsubscribe;
  aiApps(): Promise<AiAppsView>;
  setLettingAiAppsConnect(on: boolean): Promise<AiAppsView>;
  takeBackAiApp(name: string): Promise<AiAppsView>;
  installInClaudeDesktop(): Promise<void>;
  onAiAppsChanged(callback: (apps: AiAppsView) => void): Unsubscribe;
}

export interface TaughtHitView {
  phrase: number | null;
  seconds: number | null;
}

export interface TaughtSoundView {
  id: number;
  pad: string;
  colour: number;
  name: string | null;
  hits: TaughtHitView[];
}

export interface TaughtView {
  sounds: TaughtSoundView[];
  pads: string[];
  refused: string | null;
}

export interface TakeHitView {
  seconds: number;
  pad: string;
  sound: number | null;
  colour: number | null;
  unclear: boolean;
}

export interface TakeView {
  track: string;
  hits: TakeHitView[];
  taught: TaughtView;
}

export type TeachingAnswer = "listening" | "noMicrophone" | "recording";

export type PhraseEnded = "taught" | "noHits" | "micRefused" | "notListening";

export interface Taught {
  ended: PhraseEnded;
  taught: TaughtView;
}

export interface HitsCounted {
  hits: number;
  unclear: number;
}

export interface RecordedView {
  project: ProjectView;
  leftOut: string;
  beatbox: HitsCounted | null;
}

export interface LiveNoteView {
  pitch: Pitch;
  startTick: Tick;
  durationTicks: Tick;
  velocity: Velocity;
}

export interface LiveNotesView {
  trackId: TrackId | null;
  notes: LiveNoteView[];
}

export const NO_LIVE_NOTES: LiveNotesView = { trackId: null, notes: [] };

export interface TransportView {
  playing: boolean;
  recording: boolean;
  countInBeat: number | null;
}

export interface LevelView {
  track: TrackId;
  level: number;
  clipped: boolean;
}

export const NO_LEVELS: readonly LevelView[] = [];

export const STOPPED: TransportView = { playing: false, recording: false, countInBeat: null };

export interface BusLevelView {
  bus: BusId;
  level: number;
  clipped: boolean;
}

export const NO_BUS_LEVELS: readonly BusLevelView[] = [];

export type MeterHeard = Pick<LevelView, "level" | "clipped">;

export type MasterSide = "left" | "right";

export interface MasterSideView extends MeterHeard {
  side: MasterSide;
}

export const NO_MASTER_SIDES: readonly MasterSideView[] = [];

export type HandStep =
  | { type: "command"; command: EditCommand }
  | { type: "commands"; commands: EditCommand[] }
  | { type: "undo" }
  | { type: "redo" }
  | { type: "undoStep"; step: StepId }
  | { type: "addTrack"; sound: Sound }
  | { type: "duplicateTrack"; trackId: TrackId }
  | { type: "newBus"; trackIds: TrackId[] }
  | { type: "importAudio"; pick: AudioPick; trackId: TrackId | null; bar: number };

function subscribe<Payload>(event: string, onPayload: (payload: Payload) => void): Unsubscribe {
  const unlisten = listen<Payload>(event, (heard) => onPayload(heard.payload));
  return () => {
    void unlisten.then((stop) => stop());
  };
}

export const tauriBridge: Bridge = {
  toggle: () => invoke<void>("toggle_playback"),
  record: (trackId, countIn) => invoke<RecordAnswer>("record", { trackId, countIn }),
  setRecordInput: (input) => invoke<ProjectView>("set_record_input", { input }),
  setKeySnap: (on) => invoke<ProjectView>("set_key_snap", { on }),
  setMetronome: (on) => invoke<ProjectView>("set_metronome", { on }),
  setCountIn: (on) => invoke<ProjectView>("set_count_in", { on }),
  setRecordSnap: (on) => invoke<ProjectView>("set_record_snap", { on }),
  setLens: (lens) => invoke<ProjectView>("set_lens", { lens }),
  wordStressesKept: (language) => invoke<Record<string, string>>("word_stresses", { language }),
  keepWordStresses: (language, stresses) => invoke<void>("keep_word_stresses", { language, stresses }),
  startNewWordStressList: () => invoke<string | null>("start_new_word_stress_list"),
  changeWordStresses: (language, change) => invoke<Record<string, string>>("change_word_stresses", { language, change }),
  savedLenses: () => invoke<SavedLensesRead>("saved_lenses"),
  keepSavedLenses: (lenses) => invoke<void>("keep_saved_lenses", { lenses }),
  startNewSavedLenses: () => invoke<void>("start_new_saved_lenses"),
  setStressOverride: (language, word, stresses) => invoke<ProjectView>("set_stress_override", { language, word, stresses }),
  setSyllableSplit: (language, word, syllables) => invoke<ProjectView>("set_syllable_split", { language, word, syllables }),
  setWordWay: (language, word, sounds) => invoke<ProjectView>("set_word_way", { language, word, sounds }),
  setPlaceStress: ({ trackId, clipId, noteId }, language, word, stresses) => invoke<ProjectView>("set_place_stress", { trackId, clipId, noteId, language, word, stresses }),
  setClipsShown: (shown) => invoke<ProjectView>("set_clips_shown", { shown }),
  setSoundMenus: (shown) => invoke<ProjectView>("set_sound_menus", { shown }),
  setGrid: (ticks) => invoke<ProjectView>("set_grid", { ticks }),
  setToolbarHidden: (hidden) => invoke<ProjectView>("set_toolbar_hidden", { hidden }),
  setGridStep: (step) => invoke<void>("set_grid_step", { step }),
  micName: () => invoke<string | null>("mic_name"),
  startDictation: () => invoke<DictationAnswer>("start_dictation"),
  stopDictation: () => invoke<void>("stop_dictation"),
  seek: (tick) => invoke<void>("seek", { tick }),
  auditionPad: (pitch) => invoke<void>("audition_pad", { pitch }),
  trackShowing: (trackId) => invoke<void>("track_showing", { trackId }),
  keyboards: () => invoke<KeyboardName[]>("keyboards"),
  getProject: () => invoke<ProjectView>("get_project"),
  leavingForNew: (unsavedLetGo) => invoke<void>("leaving_for_new", { unsavedLetGo }),
  newProject: (meter) => invoke<OpenedProject | AskFirst>("new_project", { timeSignature: meter }),
  newFromDemo: () => invoke<OpenedProject | AskFirst>("new_from_demo"),
  projectName: () => invoke<string | null>("project_name"),
  saveProject: (saveAs) => invoke<NamedProject | null>("save_project", { saveAs }),
  openProject: (unsavedLetGo) => invoke<OpenedProject | AskFirst | null>("open_saved_project", { unsavedLetGo }),
  openChosenProject: (unsavedLetGo) => invoke<OpenedProject | AskFirst | null>("open_chosen_project", { unsavedLetGo }),
  revertToBackup: (backup) => invoke<OpenedProject | null>("revert_to_backup", { backup }),
  onRevertTo: (callback) => subscribe<string>("revert-to", callback),
  keptVersions: () => invoke<KeptVersion[]>("kept_versions"),
  keepVersion: (name) => invoke<KeptVersion[]>("keep_version", { name }),
  renameKeptVersion: (id, name) => invoke<KeptVersion[]>("rename_kept_version", { id, name }),
  deleteKeptVersion: (id) => invoke<KeptVersion[]>("delete_kept_version", { id }),
  openKeptVersion: (id) => invoke<OpenedProject | null>("open_kept_version", { id }),
  onProjectOpening: (callback) => subscribe<ProjectOpening>("project-opening", callback),
  exportToLogic: (includeSilent) => invoke<string | null>("export_to_logic", { includeSilent }),
  exportSongWav: () => invoke<string | null>("export_song_wav"),
  onExportProgress: (callback) => subscribe<ExportProgress>("export-progress", callback),
  onExportFinished: (callback) => subscribe<ExportFinished>("export-finished", callback),
  exportTrack: (trackId) => invoke<TrackExported | null>("export_track", { trackId }),
  bounceTrack: (trackId) => invoke<string>("bounce_track", { trackId }),
  onBounceFinished: (callback) => subscribe<BounceFinished>("bounce-finished", callback),
  exportTrackNamed: (name) => invoke<TrackExported | null>("export_track_named", { name }),
  showInFinder: (path) => invoke<void>("show_in_finder", { path }),
  onPluginStopped: (callback) => subscribe<PluginStopped>("plugin-stopped", callback),
  restartPlugin: (of) => invoke<void>("restart_plugin", { of }),
  restartPluginNamed: (track) => invoke<string>("restart_plugin_named", { track }),
  checkMix: ({ startBar, endBar, target }) => invoke<string>("check_mix", { startBar, endBar, target }),
  openPluginWindow: (trackId) => invoke<void>("open_plugin_window", { track: trackId }),
  openEffectWindow: (of, place) => invoke<void>("open_effect_window", { of, place }),
  effectControls: (of, place) => invoke<EffectControl[]>("effect_controls", { of, place }),
  dragEffectControl: (of, place, control, value) => invoke<ProjectView>("drag_effect_control", { of, place, control, value }),
  settleBeforeLeaving: () => invoke<ProjectView>("settle_before_leaving"),
  onPluginEdited: (callback) => subscribe<ProjectView>("plugin-edited", callback),
  onPluginKnobFollows: (callback) => subscribe<string>("plugin-knob-follows", callback),
  onPluginKey: (callback) => subscribe<PluginKey>("plugin-key", callback),
  plugins: () => invoke<PluginsTold>("plugins"),
  rescanPlugins: () => invoke<PluginsTold>("rescan_plugins"),
  onPluginsChanged: (callback) => subscribe<PluginsTold>("plugins-changed", callback),
  pickAudio: () => invoke<AudioPicked | null>("pick_audio"),
  pickExamples: () => invoke<ExamplesPicked | null>("pick_examples"),
  measureToneExample: (pick, index) => invoke<ToneExample>("measure_tone_example", { pick, index }),
  toneReading: (examples) => invoke<ToneReading>("tone_reading", { examples }),
  forgetToneExamples: () => invoke<void>("forget_tone_examples"),
  acceptTone: (accepted) => invoke<SettingsResult>("accept_tone", { accepted }),
  setToneSwingOn: (on) => invoke<SettingsResult>("set_tone_swing_on", { on }),
  importAudio: (pick, trackId, bar) => invoke<EditResult>("import_audio", { pick, trackId, bar }),
  audioPeaks: (fileKey) => invoke<PeaksView | null>("audio_peaks", { fileKey }),
  loadChat: () => invoke<SavedChatEntry[]>("load_chat"),
  loadLyrics: () => invoke<LyricsCard[]>("load_lyrics"),
  loadChatSummary: () => invoke<ChatSummary | null>("load_chat_summary"),
  saveChat: (entries, lyrics, summary) => invoke<ChatSaved>("save_chat", { entries, lyrics, summary }),
  copyText: (text) => navigator.clipboard.writeText(text),
  reopenLastProject: () => invoke<OpenedProject | null>("reopen_last_project"),
  settingsSetAsideNotice: () => invoke<string | null>("settings_set_aside_notice"),
  setWindowTitle: (title) => invoke<void>("set_window_title", { title }),
  quit: () => invoke<void>("quit"),
  quitIfSaved: () => invoke<boolean>("quit_if_saved"),
  musicUnsavedNow: () => invoke<boolean>("music_unsaved_now"),
  callOffQuit: () => invoke<void>("call_off_quit"),
  quitPromptShown: () => invoke<void>("quit_prompt_shown"),
  onQuitRequested: (callback) => subscribe("quit-requested", () => callback()),
  onFileMenu: (callback) => subscribe<FileMenuItem>("file-menu", callback),
  askingBeforeDiscarding: () => invoke<boolean>("asking_before_discarding"),
  setAskingBeforeDiscarding: (asking) => invoke<void>("set_asking_before_discarding", { asking }),
  onAskingBeforeDiscarding: (callback) => subscribe<boolean>("asking-before-discarding", callback),
  velocityAsYouDrag: () => invoke<boolean>("velocity_as_you_drag"),
  setVelocityAsYouDrag: (on) => invoke<void>("set_velocity_as_you_drag", { on }),
  onVelocityAsYouDrag: (callback) => subscribe<boolean>("velocity-as-you-drag", callback),
  undoingClaudesMixChanges: () => invoke<boolean>("undoing_claudes_mix_changes"),
  setUndoingClaudesMixChanges: (undoable) => invoke<void>("set_undoing_claudes_mix_changes", { undoable }),
  rememberingPreferences: () => invoke<boolean>("remembering_preferences"),
  setRememberingPreferences: (on) => invoke<void>("set_remembering_preferences", { on }),
  preferences: () => invoke<Preference[]>("preferences"),
  changePreferences: (change) => invoke<Preference[]>("change_preferences", { change }),
  clickSound: () => invoke<ClickSound>("click_sound"),
  setClickSound: (sound) => invoke<void>("set_click_sound", { sound }),
  tryTheClick: () => invoke<void>("try_the_click"),
  onClickSound: (callback) => subscribe<ClickSound>("click-sound", callback),
  taughtSounds: () => invoke<TaughtView>("taught_sounds"),
  startTeaching: (onPad) => invoke<TeachingAnswer>("start_teaching", { onPad }),
  stopTeaching: () => invoke<Taught>("stop_teaching"),
  cancelTeaching: () => invoke<void>("cancel_teaching"),
  moveTaughtSound: (id, pad) => invoke<TaughtView>("move_taught_sound", { id, pad }),
  renameTaughtSound: (id, name) => invoke<TaughtView>("rename_taught_sound", { id, name }),
  deleteTaughtSound: (id) => invoke<TaughtView>("delete_taught_sound", { id }),
  removeTaughtRecording: (recording) => invoke<TaughtView>("remove_taught_recording", { recording }),
  splitTaughtHit: (id, hit) => invoke<TaughtView>("split_taught_hit", { id, hit }),
  playTaughtSound: (id) => invoke<void>("play_taught_sound", { id }),
  playTaughtHit: (id, hit) => invoke<void>("play_taught_hit", { id, hit }),
  playTaughtPad: (pad) => invoke<void>("play_taught_pad", { pad }),
  takeToFix: () => invoke<TakeView | null>("take_to_fix"),
  teachTakeHit: (hit, pad) => invoke<TakeView | null>("teach_take_hit", { hit, pad }),
  playTakeHit: (hit) => invoke<void>("play_take_hit", { hit }),
  takeFixed: () => invoke<ProjectView | null>("take_fixed"),
  setTrackHeads: (heads) => invoke<ProjectView>("set_track_heads", { heads }),
  setPaneWidths: (widths) => invoke<ProjectView>("set_pane_widths", { widths }),
  setSongMapHeight: (height) => invoke<ProjectView>("set_song_map_height", { height }),
  tickTrackHeads: (heads) => invoke<void>("tick_track_heads", { heads }),
  onTrackHeadChosen: (callback) => subscribe<TrackHeadPart>("track-head-chosen", callback),
  showTrackMenu: (look) => invoke<void>("show_track_menu", { look }),
  onTrackMenuChosen: (callback) => subscribe<TrackMenuChoice>("track-menu-chosen", callback),
  applyLayout: (name) => invoke<ProjectView>("apply_layout", { name }),
  saveLayoutAs: (name) => invoke<void>("save_layout_as", { name }),
  updateLayout: (name) => invoke<void>("update_layout", { name }),
  deleteLayout: (name) => invoke<void>("delete_layout", { name }),
  onLayoutChosen: (callback) => subscribe<LayoutChosen>("layout-chosen", callback),
  setArrangement: (arrangement) => invoke<ProjectView>("set_arrangement", { arrangement }),
  onArrangementChosen: (callback) => subscribe<Arrangement>("arrangement-chosen", callback),
  theme: () => invoke<Theme>("theme"),
  setTheme: (theme) => invoke<void>("set_theme", { theme }),
  onTheme: (callback) => subscribe<Theme>("theme", callback),
  colourTheme: () => invoke<string>("colour_theme"),
  setColourTheme: (name) => invoke<void>("set_colour_theme", { colourTheme: name }),
  onColourTheme: (callback) => subscribe<string>("colour-theme", callback),
  yourColourThemes: () => invoke<YourColourTheme[]>("your_colour_themes"),
  keepYourColourThemes: ({ themes, colourTheme }) => invoke<void>("keep_your_colour_themes", { themes, colourTheme }),
  onYourColourThemes: (callback) => subscribe<YourColourTheme[]>("your-colour-themes", callback),
  strip: () => invoke<StripKept>("strip"),
  setStrip: (strip) => invoke<void>("set_strip", { strip }),
  onStrip: (callback) => subscribe<StripKept>("strip", callback),
  brain: () => invoke<Brain>("brain"),
  setBrain: (brain) => invoke<void>("set_brain", { brain }),
  smallJobsCheaper: () => invoke<boolean>("small_jobs_cheaper"),
  setSmallJobsCheaper: (on) => invoke<void>("set_small_jobs_cheaper", { on }),
  chatOnReopen: () => invoke<ChatOnReopen>("chat_on_reopen"),
  setChatOnReopen: (choice) => invoke<void>("set_chat_on_reopen", { choice }),
  onOpenSettings: (callback) => subscribe("open-settings", () => callback()),
  onOpenCustomizeToolbar: (callback) => subscribe("open-customize-toolbar", () => callback()),
  onOpenCustomizeStrip: (callback) => subscribe("open-customize-strip", () => callback()),
  onOpenTeachSounds: (callback) => subscribe("open-teach-sounds", () => callback()),
  onOpenAbout: (callback) => subscribe("open-about", () => callback()),
  scales: () => invoke<ScaleInfo[]>("scales"),
  setTrackSetting: (trackId, setting) => invoke<ProjectView>("set_track_setting", { trackId, setting }),
  setBusSetting: (busId, setting) => invoke<ProjectView>("set_bus_setting", { busId, setting }),
  dragSetting: (setting) => invoke<ProjectView>("drag_setting", { setting }),
  endDrag: () => invoke<ProjectView>("end_drag"),
  setOthersShown: (shown) => invoke<ProjectView>("set_others_shown", { shown }),
  addTrack: (sound) => invoke<EditResult>("add_track", { sound }),
  duplicateTrack: (trackId) => invoke<EditResult>("duplicate_track", { trackId }),
  newBus: (trackIds) => invoke<EditResult>("new_bus", { trackIds }),
  applyCommand: (command) => invoke<EditResult>("apply_command", { command }),
  applyCommands: (commands) => invoke<EditResult>("apply_commands", { commands }),
  undo: () => invoke<EditResult>("undo"),
  redo: () => invoke<EditResult>("redo"),
  undoStep: (step) => invoke<StepUndoResult>("undo_step", { step }),
  wouldSetAside: (step) => invoke<boolean>("would_set_aside", { step }),
  setProject: (settings) => invoke<SettingsResult>("set_project", { settings }),
  changeTrack: (change) => invoke<SettingsResult>("change_track", { change }),
  changeClip: (change) => invoke<SettingsResult>("change_clip", { change }),
  readRegion: (startBar, endBar) => invoke<string>("read_region", { startBar, endBar }),
  pluginControls: (track, place, words) => invoke<string>("plugin_controls", { track, place, words }),
  lookAtWindow: async () => new Blob([await invoke<ArrayBuffer>("look_at_window")], { type: "image/png" }),
  toolRequest: (tool, fields, said) => invoke<unknown>("tool_request", { tool, fields, said }),
  chatContext: (selected, showing) => invoke<string>("chat_context", { selected, showing }),
  clipAt: (trackId, tick) => invoke<ClipId>("clip_at", { trackId, tick }),
  notesStartingIn: (trackId, span, pitches) => invoke<NoteRef[]>("notes_starting_in", { trackId, span, pitches }),
  notesNamed: (trackId, lines) => invoke<NoteRef[]>("notes_named", { trackId, lines }),
  selectionInWords: (notes) => invoke<string>("selection_in_words", { notes }),
  writeNotes: (write) => invoke<WriteResult>("write_notes", { write }),
  transformNotes: (request) => invoke<WriteResult>("transform_notes", { request }),
  putWordsOnNotes: (request) => invoke<WriteResult>("put_words_on_notes", { request }),
  copyBars: (copy) => invoke<WriteResult>("copy_bars", { copy }),
  copyNotes: (copy) => invoke<WriteResult>("copy_notes", { copy }),
  mixTrack: (change) => invoke<MixResult>("mix_track", { change }),
  acceptProposal: (id) => invoke<AcceptResult>("accept_proposal", { id }),
  rejectProposal: () => invoke<ProjectView>("reject_proposal"),
  bringBack: (id) => invoke<WriteResult>("bring_back", { id }),
  claudeBringsBack: (id) => invoke<WriteResult>("claude_brings_back", { id }),
  claudeMayImport: (track, bar) => invoke<void>("claude_may_import", { track, bar }),
  listSetAside: () => invoke<string>("list_set_aside"),
  pickVariation: (id, track, index) => invoke<ProjectView>("pick_variation", { id, track, index }),
  leaveOut: (id, track, leftOut) => invoke<ProjectView>("leave_out", { id, track, leftOut }),
  takeOnlyBars: (id, bars) => invoke<ProjectView>("take_only_bars", { id, bars }),
  pickVariationNamed: (track, variation) => invoke<WriteResult>("pick_variation_named", { track, variation }),
  hear: (side) => invoke<ProjectView>("set_hearing", { hearing: side }),
  getApiKey: () => invoke<string | null>("get_api_key"),
  setApiKey: (key) => invoke<void>("set_api_key", { key }),
  onPlayhead: (callback) => subscribe<Tick>("playhead", callback),
  onTransport: (callback) => subscribe<TransportView>("transport", callback),
  onLevels: (callback) => subscribe<readonly LevelView[]>("levels", callback),
  onBusLevels: (callback) => subscribe<readonly BusLevelView[]>("bus-levels", callback),
  onMasterLevel: (callback) => subscribe<readonly MasterSideView[]>("master-level", callback),
  onSoundStopped: (callback) => subscribe<boolean>("sound-stopped", callback),
  onRecorded: (callback) => subscribe<RecordedView>("recorded", callback),
  onLiveNotes: (callback) => subscribe<LiveNotesView>("live-notes", callback),
  onMicRefused: (callback) => subscribe("mic-refused", () => callback()),
  onMicHeard: (callback) => subscribe<MicHeardView>("mic-heard", callback),
  onDictationHeard: (callback) => subscribe<string>("dictation-heard", callback),
  onDictationEnded: (callback) => subscribe<DictationEnded>("dictation-ended", callback),
  onKeyboards: (callback) => subscribe<KeyboardName[]>("keyboards", callback),
  onEditorAsked: (callback) => subscribe<EditorAsked>("editor-asked", callback),
  answerEditor: (id, answer) => invoke<void>("answer_editor", { id, answer }),
  onOutsideWork: (callback) => subscribe<OutsideWork>("outside-work", callback),
  aiApps: () => invoke<AiAppsView>("ai_apps"),
  setLettingAiAppsConnect: (on) => invoke<AiAppsView>("set_letting_ai_apps_connect", { on }),
  takeBackAiApp: (name) => invoke<AiAppsView>("take_back_ai_app", { name }),
  installInClaudeDesktop: () => invoke<void>("install_in_claude_desktop"),
  onAiAppsChanged: (callback) => subscribe<AiAppsView>("ai-apps-changed", callback),
};
