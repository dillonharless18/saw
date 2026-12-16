import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { keyOutcome, runKeyAction, TOOLBAR_KEYS, withKey, type KeyHandlers, type KeyPress } from "./appKeys";
import { clipOnTrack, clipsOf, emptyClipOver, noteStep, oneEditOfNotes, splitAtThePlayhead } from "./clipCommands";
import {
  anyStartsFrom,
  barsInViewText,
  clearedIf,
  clearedIfStartsWith,
  hasUnsavedWork,
  latestStepOf,
  onScreenOf,
  proposedTracksOf,
  soundsOf,
  kindsOf,
  mixOf,
  undoHistoryOf,
  GRID_OPTIONS,
  gridLabel,
  newProjectBlockedBecause,
  noteRefsOf,
  notesSelectedWord,
  onlyNotesThere,
  playsAPlugin,
  readoutText,
  selectionKey,
  sharedVelocity,
  shiftedLater,
  tookBackStep,
  trackNameOf,
  UNTITLED,
  whereDraggedTo,
  windowTitle,
} from "./appView";
import { BarsField } from "./BarsField";
import { keepDroppedFilesFromOpening } from "./chat/fileDrops";
import { BROWSER_DRAWING, readPicture, type PictureDrawing } from "./chat/readPicture";
import { messageOf, withFailureWords } from "./errors";
import { NewProjectDialog } from "./NewProjectDialog";
import { KeyPicker } from "./KeyPicker";
import { KeyboardStatus } from "./KeyboardStatus";
import { textIsSelectedOnPage } from "./keyPress";
import { useKeysOnWhatIsShown } from "./useKeysOnWhatIsShown";
import { TempoField } from "./TempoField";
import { MixView } from "./MixView";
import { TrackList } from "./TrackList";
import { pluginPicked, soundPicked, type SoundChoice } from "./soundMenu";
import { effectAdded, effectMoved, effectRemoved, effectSwitched, masterChainOf, masterEffectAdded, masterEffectMovedLast, masterEffectRemoved, masterEffectSwitched } from "./effectsMenu";
import type { EffectActions, MasterEffects } from "./TrackEffects";
import { masterSlider } from "./masterSlider";
import { followed } from "./automation";
import { reverbSliders } from "./reverbSliders";
import { useLiveSlider } from "./useLiveSlider";
import { PaneDivider } from "./PaneDivider";
import { usePaneSizes } from "./usePaneSizes";
import { FIRST_PANE, TEACHING_PANE, type SettingsPane } from "./settings/settingsPanes";
import { SettingsWindow } from "./settings/SettingsWindow";
import { SoundSettingsWindow } from "./SoundSettingsWindow";
import { trackSliders } from "./trackSliders";
import { firstNotShowing, neighbourAfter, showTrack, trackOf, trackToShowAfter, type TrackToShow } from "./tracks";
import { useLiveNotesOn } from "./useLiveNotes";
import { useSoundWindow } from "./useSoundWindow";
import { askingFirst, commandStep, inTurn, keptTheProposal } from "./handStep";
import { clipCopied, EMPTY_CLIPBOARD, forAnotherProject, notesCopied, notesOn, type Clipboard } from "./clipboard";
import { planView, type ViewChange, type ViewChanged, type ViewPlan } from "./viewChange";
import { viewToPlan } from "./viewLookup";
import { answerTo, NOTHING_ON_SCREEN } from "./editorAsked";
import { VelocityField } from "./VelocityField";
import { UnsavedChangesDialog } from "./UnsavedChangesDialog";
import { leavingStep, NOT_LEAVING, tellsTheShellWhenShown, type Asking, type Leaving, type LeavingEvent, type LeavingFor, type LeavingTheProjectFor } from "./leaving";
import { onceDrawn } from "./onceDrawn";
import { appSettingsCallsFor, settingsCallsFor } from "./settingsCalls";
import { useTheme } from "./useTheme";
import { DiscardProposalDialog } from "./DiscardProposalDialog";
import { useAskingSwitch } from "./useAskingSwitch";
import { useDiscardQuestion } from "./useDiscardQuestion";
import { useQuestion } from "./useQuestion";
import { SaveFirstDialog } from "./SaveFirstDialog";
import { ExportSilentDialog } from "./ExportSilentDialog";
import { silentTrackCount } from "./silentTracks";
import { importPlace } from "./audioImport";
import { useOpenedKeyboards } from "./useOpenedKeyboards";
import { RECORDING_REFUSALS, recordingAsked, whyRecordingIsRefused } from "./recordRefusal";
import { MicReadout } from "./MicReadout";
import { CustomizeToolbar } from "./toolbar/CustomizeToolbar";
import { SaveLayoutSheet } from "./layouts/SaveLayoutSheet";
import { flippedPart, TRACK_HEADS_ALL_SHOWN, type TrackHeads } from "./trackHeads";
import { colourOfTheShownTrack, type TrackColour } from "./trackColours";
import { trackMenuAction, trackMenuLook, type TrackMenuAction, type TrackMenuLook } from "./trackMenuBar";
import { ToolbarMenu } from "./toolbar/ToolbarMenu";
import { NONE_HIDDEN, shows, zoneShown, type ToolbarHidden, type ToolbarItem } from "./toolbar/toolbarItems";
import type { MenuAt } from "./useKeptOnScreen";
import { KeySnapSwitch } from "./KeySnapSwitch";
import { RecordInputSwitch } from "./RecordInputSwitch";
import { afterTheTake } from "./beatboxNotices";
import { aTakeIsUnderway, PlayControls } from "./PlayControls";
import { ToolbarKey } from "./ToolbarKey";
import { ToolbarSlot, ToolbarZone } from "./ToolbarZone";
import { ToolbarSwitch, type SwitchWords } from "./ToolbarSwitch";
import { noticeShown } from "./soundStopped";
import { MIC_REFUSED, NO_MICROPHONE, USE_HEADPHONES, VOICE_NOTICES, forgetHeadphonesTold, headphonesTold, rememberHeadphonesTold } from "./voiceNotices";
import { afterChange, clipIn, notesIn, selectedOnScreen } from "./selection";
import { firstInTime, lyricChange, neighbourNote } from "./pianoRoll/lyricEditing";
import type { LyricThen } from "./pianoRoll/LyricBox";
import { ChatPanel, type AcceptedProposal, type ChatHandle } from "./chat/ChatPanel";
import { acceptedStep, changedRows, isPickedAlready } from "./chat/entries";
import { createClaudeProvider } from "./model/claudeProvider";
import type { ModelProvider } from "./model/provider";
import {
  copyOf,
  duplicateShift,
  pasteAt,
  refOf,
  type PlacedNote,
} from "./pianoRoll/editing";
import { edgeCrossed, edgeCrossedWords, HELD_AT_AN_EDGE, heldAtEdgeWords, PAST_THE_PROJECT_END, type Span } from "./pianoRoll/clipRoom";
import { copyMade, duplicateAfter, pasteOf } from "./pianoRoll/clipDuplicate";
import { repeatsUnderAStart, repeatWords } from "./pianoRoll/clipLoop";
import { clipNudge, type NudgeWay } from "./pianoRoll/clipMove";
import { tracksToSendTo } from "./pianoRoll/clipToTrack";
import type { LaneSetting } from "./automationLane";
import { ProposalBar } from "./pianoRoll/ProposalBar";
import { NO_VIEW_REQUEST, PianoRoll, type DragEffect, type ViewRequest } from "./pianoRoll/PianoRoll";
import { SongMap } from "./SongMap";
import { notesForWords as notesForWordsOf } from "./model/toolRequests";
import { START_TICK, viewBringing, viewFromBarLineBefore, type View } from "./pianoRoll/view";
import type { Shown } from "./pianoRoll/frameState";
import { isOlderThanShown, newerProjectOf } from "./newerProject";
import {
  type AddNote,
  type AudioPicked,
  type EditCommand,
  type FileMenuItem,
  type ScaleInfo,
  type Sound,
  type TrackSetting,
  type EditResult,
  type HandStep,
  type Hearing,
  type DuplicateClip,
  type MoveClip,
  type LoopClip,
  type ResizeClip,
  type NamedProject,
  type NoteRef,
  sameNote,
  type NoteView,
  type PadView,
  type PluginStopped,
  type PluginsView,
  type Arrangement,
  type LayoutChosen,
  type ProjectView,
  type Tick,
  type RecordInput,
  type TransportView,
  type LevelView,
  NO_LEVELS,
  type MasterSideView,
  NO_MASTER_SIDES,
  type Bridge,
  type ClipId,
  isAudioTrack,
  isBringBackRefused,
  NOTHING_SELECTED,
  type Selected,
  type SetAsideView,
  type TrackId,
  type TrackView,
} from "./bridge";

const DEFAULT_GRID = 240;

const NOT_DUPLICATED = "Could not duplicate";
const NOT_PASTED = "Could not paste";
const CLIP_NOT_SPLIT = "Could not split the clip";
const CLIP_NOT_RENAMED = "Could not rename the clip";
const CLIP_NOT_DELETED = "Could not delete the clip";
const CLIP_NOT_MOVED = "Could not move the clip";
const CLIP_NOT_COPIED = "Could not copy the clip";
const CLIP_NOT_DUPLICATED = "Could not duplicate the clip";
const CLIP_NOT_PASTED = "Could not paste the clip";
const CLIP_NOT_RESIZED = "Could not resize the clip";
const CLIP_NOT_MADE = "Could not make the clip";
const CLIP_NOT_LOOPED = "Could not loop the clip";
const NOTE_NOT_ADDED = "Could not add the note";
const NOTES_NOT_MOVED = "Could not move the notes";
const CANT_BRING_BACK = "Can't bring back";
const NONE_SET_ASIDE: SetAsideView[] = [];
const TRACK_NOT_ADDED = "Could not add a track";
const AUDIO_NOT_IMPORTED = "Could not import the audio";
const TRACK_NOT_RENAMED = "Could not rename the track";
const TRACK_NOT_COLOURED = "Could not change the track's colour";
const TRACK_NOT_DELETED = "Could not delete the track";
const TRACK_NOT_DUPLICATED = "Could not duplicate the track";
const TRACK_NOT_MOVED = "Could not move the track";
const SOUND_NOT_CHANGED = "Could not change the sound";
const EFFECTS_NOT_CHANGED = "Could not change the effects";
const NO_PLUGINS_YET: PluginsView = { scanning: true, found: [], effects: [], missing: [], missingEffects: [], missingMasterEffects: [], slowToStart: [], starting: [] };
const GLIDE_NOT_CHANGED = "Could not change the glide time";
const TRACK_NOT_CHANGED = "Could not change the track";
const GRID_NOT_CHANGED = "Could not change the Grid";
const TOOLBAR_NOT_CHANGED = "Could not change the toolbar";
const TRACK_HEADS_NOT_CHANGED = "Could not change the track heads";
const LAYOUT_NOT_APPLIED = "Could not apply the layout";
const ARRANGEMENT_NOT_SHOWN = "Could not switch between Write and Mix";
const METRONOME_NOT_SWITCHED = "Could not switch the metronome";
const COUNT_IN_NOT_SWITCHED = "Could not switch the count-in";
const SNAP_NOT_SWITCHED = "Could not switch Snap";
const SNAP_STEP_NOT_SENT = "Could not tell Snap the new Grid step: a recording may snap to the step before it, or keep its timing if none was sent";
const TRACK_DELETED = "Deleted ";
const CLAUDE_IS_ANSWERING =
  "Claude is answering. Stop it (⌘.) or wait for it to finish before starting or opening a project.";
const ADD_REFUSALS = [NOT_DUPLICATED, NOT_PASTED];

export interface AppProps {
  bridge: Bridge;
  createProvider?: (apiKey: string) => ModelProvider;
  pictureDrawing?: PictureDrawing;
}

const claudeProvider = (apiKey: string) => createClaudeProvider({ apiKey });

const STOPPED: TransportView = { playing: false, recording: false, countInBeat: null };

const takesARecordInput = (whole: ProjectView, shownTrack: TrackId | null) => {
  const showing = trackOf(whole, shownTrack);
  return showing !== undefined && !isAudioTrack(showing);
};

const recordsVoice = (whole: ProjectView, shownTrack: TrackId | null) => whole.recordInput === "voice" && takesARecordInput(whole, shownTrack);

const snapsAHumToTheKey = (whole: ProjectView, onDrumTrack: boolean) => whole.recordInput === "voice" && !onDrumTrack;

function RecordInputControls({
  bridge,
  whole,
  shownTrack,
  onDrumTrack,
  onPickInput,
  onSetKeySnap,
  shown,
}: {
  bridge: Bridge;
  whole: ProjectView;
  shownTrack: TrackId | null;
  onDrumTrack: boolean;
  onPickInput: (input: RecordInput) => void;
  onSetKeySnap: (on: boolean) => void;
  shown: (item: ToolbarItem) => boolean;
}) {
  if (!takesARecordInput(whole, shownTrack)) return null;
  return (
    <>
      {shown("record_input") && <RecordInputSwitch bridge={bridge} input={whole.recordInput} onDrumTrack={onDrumTrack} onPick={onPickInput} />}
      {shown("key_snap") && snapsAHumToTheKey(whole, onDrumTrack) && <KeySnapSwitch on={whole.keySnap} hasKey={whole.key !== null} onSet={onSetKeySnap} />}
    </>
  );
}

const inputZoneHasControls = (whole: ProjectView, shownTrack: TrackId | null, onDrumTrack: boolean, onToolbar: (item: ToolbarItem) => boolean) =>
  onToolbar("record_snap") ||
  (takesARecordInput(whole, shownTrack) && (onToolbar("record_input") || (onToolbar("key_snap") && snapsAHumToTheKey(whole, onDrumTrack))));

const isTextEntry = (target: EventTarget) => target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement;

const countsIn = (whole: ProjectView | null) => whole?.countInOn ?? true;

const clipNamed = (whole: ProjectView | null, trackId: TrackId, clipId: ClipId) =>
  whole?.tracks.find((track) => track.id === trackId)?.clips.find((clip) => clip.id === clipId);

const CYCLE_WORDS: SwitchWords = {
  label: "Cycle",
  whenOn: "Cycle on: play goes round the cycle's bars",
  whenOff: "Cycle off: play runs from the playhead to the end of the project",
  command: "toggleCycle",
};

const METRONOME_WORDS: SwitchWords = {
  label: "Metronome",
  whenOn: "Metronome on: it clicks while playing or recording",
  whenOff: "Metronome off: no click while playing or recording",
  command: "toggleMetronome",
};

const PENCIL_WORDS: SwitchWords = {
  label: "Pencil",
  whenOn: "Pencil: a click on empty grid draws a note, a drag draws a longer one",
  whenOff: "Pencil: a click on empty grid draws a note, a drag draws a longer one",
  command: "togglePencil",
};

const COUNT_IN_WORDS: SwitchWords = {
  label: "Count-in",
  whenOn: `Count-in on: ${TOOLBAR_KEYS.record} from stopped clicks one bar before recording`,
  whenOff: `Count-in off: ${TOOLBAR_KEYS.record} from stopped records at once`,
};

const SNAP_WORDS: SwitchWords = {
  label: "Snap",
  whenOn: "Snap on: each pass recorded lands its notes' starts on the Grid step",
  whenOff: "Snap off: a recording keeps its timing as played",
};

function SelectedCount({ count }: { count: number }) {
  if (count === 0) return null;
  return (
    <p className="muted" style={{ margin: 0 }}>
      {count} {notesSelectedWord(count)} selected
    </p>
  );
}

function SelectionReadout({ notes, meter, pads }: { notes: NoteView[]; meter: ProjectView; pads: PadView[] | null }) {
  if (notes.length === 0) return null;
  return (
    <p role="status" aria-label="Selected notes" className="readout">
      {readoutText(notes, meter, pads)}
    </p>
  );
}

function SelectionVelocity({
  notes,
  revision,
  onChange,
}: {
  notes: NoteView[];
  revision: number;
  onChange: (notes: NoteView[]) => void;
}) {
  if (notes.length === 0) return null;
  return (
    <VelocityField
      key={selectionKey(notes)}
      velocity={sharedVelocity(notes)}
      revision={revision}
      onChange={(velocity) => onChange(notes.map((note) => ({ ...note, velocity })))}
    />
  );
}

function HearingStatus({ hearing, playing }: { hearing: Hearing; playing: boolean }) {
  return (
    <p role="status" aria-label="Now hearing" className={`hearing is-${hearing}`}>
      {playing ? "Hearing" : "Stopped on"} the <strong>{hearing}</strong>
      <span className="muted"> · A switches{playing ? "" : ` · ${TOOLBAR_KEYS.togglePlayback} plays`}</span>
    </p>
  );
}

function GridPicker({ grid, onPick }: { grid: Tick; onPick: (ticks: Tick) => void }) {
  return (
    <label className="muted">
      Grid{" "}
      <select aria-label="Grid" value={grid} onChange={(e) => onPick(Number(e.target.value))}>
        {GRID_OPTIONS.map((o) => (
          <option key={o.ticks} value={o.ticks}>
            {o.label}
          </option>
        ))}
      </select>
    </label>
  );
}

function ProjectFields({
  project,
  scales,
  revision,
  onEdit,
  shown,
}: {
  project: ProjectView;
  scales: ScaleInfo[];
  revision: number;
  onEdit: (command: EditCommand) => void;
  shown: (item: ToolbarItem) => boolean;
}) {
  return (
    <>
      {shown("key") && <KeyPicker projectKey={project.key} scales={scales} onChange={(key) => onEdit({ type: "setKey", key })} />}
      {shown("meter") && (
        <p className="muted" style={{ margin: 0 }} aria-label="Time signature" title="The meter is fixed for the project">
          {project.timeSignature.numerator}/{project.timeSignature.denominator}
        </p>
      )}
      {shown("bars") && <BarsField bars={project.lengthBars} revision={revision} onChange={(bars) => onEdit({ type: "setLength", bars })} />}
      {shown("tempo") && <TempoField bpm={project.tempoBpm} revision={revision} onChange={(bpm) => onEdit({ type: "setTempo", bpm })} />}
    </>
  );
}

export default function App({ bridge, createProvider = claudeProvider, pictureDrawing = BROWSER_DRAWING }: AppProps) {
  const readPictureHere = useCallback((file: File) => readPicture(file, pictureDrawing), [pictureDrawing]);
  useEffect(() => keepDroppedFilesFromOpening(window), []);
  const chatInput = useRef<HTMLTextAreaElement | HTMLInputElement>(null);
  const chat = useRef<ChatHandle>(null);
  const [transport, setTransport] = useState<TransportView>(STOPPED);
  const [levels, setLevels] = useState<readonly LevelView[]>(NO_LEVELS);
  const [masterLevel, setMasterLevel] = useState<readonly MasterSideView[]>(NO_MASTER_SIDES);
  const { playing } = transport;
  const takeUnderway = aTakeIsUnderway(transport);
  const takeAskedFor = useRef(false);
  useEffect(() => {
    if (takeUnderway) takeAskedFor.current = false;
  }, [takeUnderway]);
  const [whole, setWholeShown] = useState<ProjectView | null>(null);
  const setWhole = useCallback((sent: ProjectView) => setWholeShown((shown) => newerProjectOf(shown, sent)), []);
  const [wantedTrack, setWantedTrack] = useState<number | null>(null);
  const shown = useMemo(() => (whole ? showTrack(whole, wantedTrack) : null), [whole, wantedTrack]);
  const { project, trackId: shownTrack, pads, onDrumTrack, proposal } = onScreenOf(shown);
  const proposalInRoll = Boolean(shown && proposal);
  const keyboards = useOpenedKeyboards(bridge);
  const liveNotes = useLiveNotesOn(bridge, shownTrack);
  const latest = useRef({ whole, shownTrack, onDrumTrack, keyboards, onScreen: NOTHING_ON_SCREEN });
  latest.current = { ...latest.current, whole, shownTrack, onDrumTrack, keyboards };
  const [playheadTick, setPlayheadTick] = useState(0);
  const playheadNow = useRef(playheadTick);
  playheadNow.current = playheadTick;
  const [picked, setPicked] = useState<Selected>(NOTHING_SELECTED);
  const selectNotes = useCallback((notes: NoteRef[]) => setPicked({ notes }), []);
  const selectClip = useCallback((clip: ClipId) => setPicked({ clip }), []);
  const onScreenSelection = useMemo(
    () => selectedOnScreen(picked, project?.notes ?? null, shown?.clips ?? []),
    [picked, project, shown],
  );
  const selection = notesIn(onScreenSelection);
  const selectedClip = clipIn(onScreenSelection);
  const chosenNotes = useMemo(() => onlyNotesThere(project?.notes ?? [], selection), [project, selection]);
  const grid = whole?.gridTicks ?? DEFAULT_GRID;
  const [pencil, setPencil] = useState(false);
  const [lanesShown, setLanesShown] = useState<readonly LaneSetting[]>([]);
  const togglePencil = useCallback(() => setPencil((on) => !on), []);
  const [scales, setScales] = useState<ScaleInfo[]>([]);
  const [coreAnswers, setCoreAnswers] = useState(0);
  const [viewRequest, setViewRequest] = useState<ViewRequest>(NO_VIEW_REQUEST);
  const [inView, setInView] = useState<View | null>(null);
  const requestView = useCallback((show: Shown) => setViewRequest((last) => ({ serial: last.serial + 1, show })), []);
  const fit = useCallback(() => requestView("all"), [requestView]);
  const [dragEffect, setDragEffect] = useState<DragEffect | null>(null);
  const [acceptedProposals, setAcceptedProposals] = useState<AcceptedProposal[]>([]);
  const [creating, setCreating] = useState(false);
  const [settingsRaised, setSettingsRaised] = useState<number | null>(null);
  const [settingsStartOn, setSettingsStartOn] = useState<SettingsPane>(FIRST_PANE);
  const [settingsOnTake, setSettingsOnTake] = useState(false);
  const inSettings = settingsRaised !== null;
  const [customizing, setCustomizing] = useState(false);
  const [savingLayout, setSavingLayout] = useState(false);
  const [toolbarMenuAt, setToolbarMenuAt] = useState<MenuAt | null>(null);
  const [createError, setCreateError] = useState<string | null>(null);
  const [projectsOpened, setProjectsOpened] = useState(0);
  const [claudeBusy, setClaudeBusy] = useState(false);
  const [opening, setOpening] = useState(false);
  const [conversationWaitingForFirstSave, setConversationWaitingForFirstSave] = useState(false);
  const blocked = newProjectBlockedBecause(opening, claudeBusy);

  const selectionBeforeStep = useRef(new Map<number, NoteRef[]>());
  const stepAnUndoWouldUndo = useRef<number | undefined>(undefined);
  stepAnUndoWouldUndo.current = latestStepOf(project);

  const clipboard = useRef<Clipboard>(EMPTY_CLIPBOARD);
  const startOn = useCallback((opened: ProjectView) => {
    setWhole(opened);
    setWantedTrack(null);
    setPicked(NOTHING_SELECTED);
    setPlayheadTick(0);
    setTransport(STOPPED);
    setAcceptedProposals([]);
    setDragEffect(null);
    setConversationWaitingForFirstSave(false);
    setCoreAnswers((count) => count + 1);
    setProjectsOpened((count) => count + 1);
    setViewRequest(NO_VIEW_REQUEST);
    setInView(null);
    selectionBeforeStep.current.clear();
    clipboard.current = forAnotherProject(clipboard.current);
  }, []);

  const [savedAs, setSavedAs] = useState<string | null>(null);
  const savedAsNow = useRef(savedAs);
  savedAsNow.current = savedAs;
  const projectName = savedAs ?? UNTITLED;
  const [notice, setNotice] = useState<string | null>(null);
  const [teachingNudge, setTeachingNudge] = useState<string | null>(null);
  const [pluginStopped, setPluginStopped] = useState<PluginStopped | null>(null);
  const [plugins, setPlugins] = useState<PluginsView>(NO_PLUGINS_YET);
  const unsaved = hasUnsavedWork(project, conversationWaitingForFirstSave);
  useEffect(() => {
    const title = windowTitle(projectName, unsaved);
    document.title = title;
    bridge.setWindowTitle(title).catch(() => {});
  }, [bridge, projectName, unsaved]);

  const projectWorkUnderWay = useRef(false);
  const replaceProject = useCallback((open: () => Promise<ProjectView>) => {
    if (projectWorkUnderWay.current) return;
    projectWorkUnderWay.current = true;
    setCreateError(null);
    setOpening(true);
    open()
      .then((opened) => {
        startOn(opened);
        setSavedAs(null);
        setNotice(null);
        setCreating(false);
      })
      .catch((error) => setCreateError(messageOf(error)))
      .finally(() => {
        projectWorkUnderWay.current = false;
        setOpening(false);
      });
  }, [startOn]);

  const withFile = useCallback((work: () => Promise<void>) => {
    if (projectWorkUnderWay.current) return;
    projectWorkUnderWay.current = true;
    work()
      .catch((error) => setNotice(messageOf(error)))
      .finally(() => {
        projectWorkUnderWay.current = false;
      });
  }, []);

  const sayClaudeIsAnswering = useCallback(() => setNotice((now) => now ?? CLAUDE_IS_ANSWERING), []);

  const showSaved = useCallback(async (saved: NamedProject) => {
    setSavedAs(saved.name);
    setWhole(saved.project);
    setNotice(null);
    return (await chat.current?.save()) ?? "notNow";
  }, []);

  const save = useCallback(
    (saveAs: boolean) =>
      withFile(async () => {
        const saved = await bridge.saveProject(saveAs);
        if (saved === null) return;
        await showSaved(saved);
      }),
    [bridge, showSaved, withFile],
  );

  const exportsFinished = useRef(0);
  const { answer: includeSilentAnswer, ask: askToIncludeSilent } = useQuestion();
  const [silentCount, setSilentCount] = useState(0);
  const exportToLogic = useCallback(
    () =>
      withFile(async () => {
        const silent = silentTrackCount(latest.current.whole?.tracks ?? []);
        setSilentCount(silent);
        const includeSilent = silent > 0 && (await askToIncludeSilent());
        const finishedBefore = exportsFinished.current;
        const exporting = await bridge.exportToLogic(includeSilent);
        if (exporting !== null && exportsFinished.current === finishedBefore) setNotice(exporting);
      }),
    [askToIncludeSilent, bridge, withFile],
  );

  const openAnother = useCallback(
    () =>
      withFile(async () => {
        const opened = await bridge.openProject();
        if (opened === null) return;
        startOn(opened.project);
        setSavedAs(opened.name);
        setNotice(opened.notice);
      }),
    [bridge, startOn, withFile],
  );

  const { answer: saveFirstAnswer, ask: askToSaveFirst } = useQuestion();
  const pickAudio = useCallback(async (): Promise<AudioPicked | null> => {
    if (savedAsNow.current === null) {
      if (!(await askToSaveFirst())) return null;
      const saved = await bridge.saveProject(false);
      if (saved === null) return null;
      await showSaved(saved);
    }
    return bridge.pickAudio();
  }, [askToSaveFirst, bridge, showSaved]);
  const pickAudioForClaude = useCallback(async (): Promise<AudioPicked | null> => {
    if (projectWorkUnderWay.current) return null;
    projectWorkUnderWay.current = true;
    try {
      return await pickAudio();
    } finally {
      projectWorkUnderWay.current = false;
    }
  }, [pickAudio]);

  const showNewDialog = useCallback(() => {
    setCreateError(null);
    setCreating(true);
  }, []);

  const [leaving, setLeaving] = useState<Leaving>(NOT_LEAVING);
  const leavingNow = useRef(leaving);
  const askingToLeave = leaving.asking;
  const stepLeaving = useCallback(
    function step(event: LeavingEvent) {
      const { next, action } = leavingStep(leavingNow.current, event);
      leavingNow.current = next;
      setLeaving(next);
      const goAheadWith: Record<LeavingFor, () => void> = {
        new: showNewDialog,
        open: openAnother,
        quit: () => void bridge.quit(),
      };
      const saveToLeave = async (startedFor: Asking | null) => {
        projectWorkUnderWay.current = true;
        let saved: NamedProject | null;
        try {
          saved = await bridge.saveProject(false);
        } catch (error) {
          projectWorkUnderWay.current = false;
          return step({ kind: "musicSaveEnded", outcome: { failed: messageOf(error) } });
        }
        projectWorkUnderWay.current = false;
        step({ kind: "musicSaveEnded", outcome: { saved: saved !== null } });
        if (saved === null) return;
        const conversation = await showSaved(saved);
        step({ kind: "conversationSaved", startedFor, musicStillUnsaved: saved.project.unsaved, conversation });
      };
      switch (action.kind) {
        case "goAhead":
          return goAheadWith[action.for]();
        case "callOffQuit":
          return void bridge.callOffQuit();
        case "saveMusic":
          return void saveToLeave(next.asking);
        case "reloadProject":
          return void bridge.getProject().then(setWhole);
      }
    },
    [bridge, openAnother, setWhole, showNewDialog, showSaved],
  );
  const leave = useCallback(
    (leavingFor: LeavingTheProjectFor) => {
      const ask = (unsaved: boolean) => stepLeaving({ kind: "asked", for: leavingFor, unsaved });
      if (!playsAPlugin(whole) && !takeUnderway && !takeAskedFor.current) return ask(unsaved);
      takeAskedFor.current = false;
      bridge
        .settleBeforeLeaving()
        .then((settled) => {
          setWhole(settled);
          ask(hasUnsavedWork(settled, conversationWaitingForFirstSave));
        })
        .catch(() => ask(unsaved));
    },
    [bridge, stepLeaving, whole, takeUnderway, unsaved, conversationWaitingForFirstSave, setWhole],
  );

  const open = useCallback(() => {
    if (claudeBusy) return sayClaudeIsAnswering();
    leave("open");
  }, [claudeBusy, leave]);

  const openNewDialog = useCallback(() => {
    if (projectWorkUnderWay.current) return;
    if (claudeBusy) return sayClaudeIsAnswering();
    leave("new");
  }, [claudeBusy, leave]);

  useEffect(() => {
    if (!claudeBusy) setNotice(clearedIf(CLAUDE_IS_ANSWERING));
  }, [claudeBusy]);

  const chooseFromFileMenu = useRef((_item: FileMenuItem) => {});
  chooseFromFileMenu.current = (item) => {
    if (askingToLeave || creating || inSettings || customizing || savingLayout) return;
    const choices: Record<FileMenuItem, () => void> = {
      new: openNewDialog,
      open,
      save: () => save(false),
      saveAs: () => save(true),
      exportToLogic,
      importAudio: () => importAudio.current(),
    };
    choices[item]?.();
  };
  useEffect(() => bridge.onFileMenu((item) => chooseFromFileMenu.current(item)), [bridge]);
  const openSettings = useRef(() => {});
  useEffect(() => bridge.onOpenSettings(() => openSettings.current()), [bridge]);
  const openCustomizeToolbar = useRef(() => {});
  useEffect(() => bridge.onOpenCustomizeToolbar(() => openCustomizeToolbar.current()), [bridge]);
  const chooseLayout = useRef((_chosen: LayoutChosen) => {});
  useEffect(() => bridge.onLayoutChosen((chosen) => chooseLayout.current(chosen)), [bridge]);
  const chooseArrangement = useRef((_arrangement: Arrangement) => {});
  useEffect(() => bridge.onArrangementChosen((arrangement) => chooseArrangement.current(arrangement)), [bridge]);
  useEffect(
    () =>
      bridge.onExportFinished((finished) => {
        exportsFinished.current += 1;
        setNotice(finished);
      }),
    [bridge],
  );

  useEffect(
    () =>
      bridge.onPluginStopped((stopped) => {
        setPluginStopped(stopped);
        setNotice(stopped.notice);
      }),
    [bridge],
  );
  useEffect(() => bridge.onPluginEdited(setWhole), [bridge]);
  useEffect(() => {
    let changedSince = false;
    const unsubscribe = bridge.onPluginsChanged((changed) => {
      changedSince = true;
      setPlugins(changed);
    });
    bridge
      .plugins()
      .then((asked) => changedSince || setPlugins(asked))
      .catch((error) => setNotice(messageOf(error)));
    return unsubscribe;
  }, [bridge]);
  const rescanPlugins = useCallback(() => {
    bridge
      .rescanPlugins()
      .then(setPlugins)
      .catch((error) => setNotice(messageOf(error)));
  }, [bridge]);
  const openPlugin = useCallback(
    (trackId: number) => {
      bridge.openPluginWindow(trackId).catch((error) => setNotice(messageOf(error)));
    },
    [bridge],
  );
  const restartTrackPlugin = useCallback(
    (trackId: TrackId) => {
      bridge.restartPlugin(trackId).catch((error) => setNotice(messageOf(error)));
    },
    [bridge],
  );
  const restartPlugin = useCallback(
    (stopped: PluginStopped) => {
      setPluginStopped(null);
      setNotice(null);
      const restarting = stopped.strip === "master" ? bridge.restartMasterEffects() : bridge.restartPlugin(stopped.track);
      restarting.catch((error) => setNotice(messageOf(error)));
    },
    [bridge],
  );

  useEffect(() => bridge.onQuitRequested(() => stepLeaving({ kind: "quitRequested" })), [bridge, stepLeaving]);

  useEffect(() => {
    if (!askingToLeave || !tellsTheShellWhenShown(askingToLeave.for)) return;
    return onceDrawn(() => void bridge.quitPromptShown());
  }, [bridge, askingToLeave]);

  const cancelLeaving = useCallback(() => stepLeaving({ kind: "cancelled" }), [stepLeaving]);
  const saveThenLeave = useCallback(
    () => stepLeaving({ kind: "saveAsked", anotherUnderWay: projectWorkUnderWay.current }),
    [stepLeaving],
  );
  const leaveWithoutSaving = useCallback(() => stepLeaving({ kind: "dontSave" }), [stepLeaving]);

  const seek = useCallback(
    (tick: number) => {
      setPlayheadTick(tick);
      bridge.seek(tick).catch((error) => console.error("could not move the playhead:", error));
    },
    [bridge],
  );

  const goToStart = useCallback(() => {
    seek(START_TICK);
    requestView("start");
  }, [seek, requestView]);

  useEffect(() => {
    bridge.getProject().then(setWhole);
    bridge.projectName().then(setSavedAs);
    bridge.launchNotice().then((notice) => notice && setNotice(notice));
    bridge
      .scales()
      .then(setScales)
      .catch((error) => setNotice(`Could not list the scales, so the key cannot be changed: ${messageOf(error)}`));
    return bridge.onPlayhead(setPlayheadTick);
  }, [bridge]);

  useEffect(() => bridge.onTransport(setTransport), [bridge]);

  useEffect(() => bridge.onLevels(setLevels), [bridge]);
  useEffect(() => bridge.onMasterLevel(setMasterLevel), [bridge]);

  const [soundStopped, setSoundStopped] = useState(false);
  useEffect(() => bridge.onSoundStopped(setSoundStopped), [bridge]);
  const shownNotice = noticeShown(notice, soundStopped);

  useEffect(() => {
    bridge.trackShowing(shownTrack).catch((error) => console.error("could not tell the keyboard which track shows:", error));
  }, [bridge, shownTrack]);

  const toggle = useCallback(() => {
    chat.current?.stopDictation();
    bridge.toggle().catch((error) => console.error("could not start or stop playback:", error));
  }, [bridge]);

  const record = useCallback(() => {
    chat.current?.stopDictation();
    const { whole, shownTrack, onDrumTrack, keyboards } = latest.current;
    if (shownTrack === null) return;
    const refusal = whyRecordingIsRefused(recordingAsked(whole, shownTrack, onDrumTrack, keyboards));
    if (refusal) return setNotice(refusal);
    setNotice(clearedIfStartsWith(...RECORDING_REFUSALS, ...VOICE_NOTICES));
    const hums = whole !== null && recordsVoice(whole, shownTrack);
    takeAskedFor.current = true;
    bridge
      .record(shownTrack, countsIn(whole))
      .then((answer) => {
        if (answer === "noMicrophone") {
          takeAskedFor.current = false;
          return setNotice(NO_MICROPHONE);
        }
        if (!hums || headphonesTold()) return;
        rememberHeadphonesTold();
        setNotice(USE_HEADPHONES);
      })
      .catch((error) => {
        takeAskedFor.current = false;
        console.error("could not start recording:", error);
      });
  }, [bridge]);

  useEffect(
    () =>
      bridge.onMicRefused(() => {
        forgetHeadphonesTold();
        setNotice(MIC_REFUSED);
      }),
    [bridge],
  );

  const isStale = useCallback((project: ProjectView) => isOlderThanShown(latest.current.whole, project), []);

  const followChange = useCallback((project: ProjectView, pickTrack: TrackToShow) => {
    const { whole: was, shownTrack } = latest.current;
    if (isOlderThanShown(was, project)) return;
    setWhole(project);
    const next = was ? pickTrack(was, project, shownTrack) : null;
    if (next !== null) setWantedTrack(next);
  }, []);

  const show = useCallback(<Made extends EditResult>(result: Promise<Made>, after?: (made: Made) => void) => {
    result
      .finally(() => setCoreAnswers((count) => count + 1))
      .then((made) => {
        const { project, notes } = made;
        const step = stepAnUndoWouldUndo.current;
        const undone = tookBackStep(step, project.doneSteps);
        followChange(project, (was, now, shownTrack) => trackToShowAfter(was, now, shownTrack, undone));
        setNotice(clearedIfStartsWith(TRACK_DELETED));
        const selectedBeforeUndone = undone ? selectionBeforeStep.current.get(step) : undefined;
        if (!isStale(project)) setPicked((current) => afterChange(current, { made: notes, selectedBeforeUndone, notesNow: project.notes }));
        after?.(made);
      })
      .catch((error) => {
        if (keptTheProposal(error)) return;
        console.error("edit rejected:", error);
        bridge.getProject().then(setWhole);
      });
  }, [bridge, followChange, isStale]);

  const showChangeMadeElsewhere = useCallback(
    (project: ProjectView) => {
      if (isStale(project)) return;
      followChange(project, neighbourAfter);
      setPicked((current) => afterChange(current, { made: [], selectedBeforeUndone: undefined, notesNow: project.notes }));
    },
    [followChange, isStale],
  );

  useEffect(
    () =>
      bridge.onRecorded(({ project, leftOut, beatbox }) => {
        showChangeMadeElsewhere(project);
        const told = afterTheTake(leftOut, beatbox);
        if (told) setNotice(told);
        setTeachingNudge(beatbox && beatbox.unclear > 0 ? told : null);
      }),
    [bridge, showChangeMadeElsewhere],
  );

  const chooseTrack = useCallback((trackId: number) => {
    if (trackId === latest.current.shownTrack) return;
    setWantedTrack(trackId);
    setPicked(NOTHING_SELECTED);
  }, []);

  const showClip = useCallback(
    (trackId: TrackId, clipId: ClipId) => {
      chooseTrack(trackId);
      selectClip(clipId);
      const clip = clipNamed(whole, trackId, clipId);
      const atItsBar = clip && whole && viewFromBarLineBefore(clip.startTick, inView, whole.ticksPerBar);
      if (atItsBar) requestView(atItsBar);
    },
    [chooseTrack, selectClip, inView, whole, requestView],
  );

  const showOrSay = useCallback(
    <Made extends EditResult>(result: Promise<Made>, refused: string, then: (made: Made) => void, settles: string[] = [refused]) => {
      show(result, (made) => {
        setNotice(clearedIfStartsWith(...settles));
        then(made);
      });
      return result.then(
        () => true,
        (error) => {
          if (!keptTheProposal(error)) setNotice(`${refused}: ${messageOf(error)}`);
          return false;
        },
      );
    },
    [show],
  );

  const { discardAnswer, askToDiscard } = useDiscardQuestion();
  const { askingIsOn, stopAsking } = useAskingSwitch(bridge);
  const handStep = useMemo(
    () =>
      inTurn(
        askingFirst(bridge, {
          askingIsOn,
          proposalOpen: () => Boolean(latest.current.whole?.proposal),
          toDiscard: askToDiscard,
        }),
      ),
    [bridge, askToDiscard, askingIsOn],
  );
  const edit = useCallback((command: EditCommand) => show(handStep(commandStep(command))), [handStep, show]);
  const toggleCycle = useCallback(() => {
    if (whole) edit({ type: "setCycling", on: !whole.cycleOn });
  }, [whole, edit]);
  const undoStep = useCallback((step: number) => show(handStep({ type: "undoStep", step })), [handStep, show]);

  const addTrack = useCallback(
    (sound: Sound) => {
      showOrSay(handStep({ type: "addTrack", sound }), TRACK_NOT_ADDED, (added) => {
        const track = added.project.tracks.at(-1);
        if (track) chooseTrack(track.id);
      });
    },
    [handStep, showOrSay, chooseTrack],
  );

  const importAudio = useRef(() => {});
  importAudio.current = () =>
    withFile(async () => {
      const picked = await pickAudio();
      const { whole, shownTrack } = latest.current;
      if (picked === null || whole === null) return;
      const { trackId, bar } = importPlace(whole, shownTrack, playheadNow.current);
      await showOrSay(handStep({ type: "importAudio", pick: picked.pick, trackId, bar }), AUDIO_NOT_IMPORTED, (made) => {
        const added = made.project.tracks.at(-1);
        if (trackId === null && added) chooseTrack(added.id);
      });
    });

  const stepOrSay = useCallback(
    (step: HandStep, refused: string) => showOrSay(handStep(step), refused, () => {}),
    [handStep, showOrSay],
  );
  const editOrSay = useCallback(
    (command: EditCommand, refused: string) => stepOrSay(commandStep(command), refused),
    [stepOrSay],
  );

  const setTrackColour = useCallback(
    (trackId: number, colour: TrackColour) => editOrSay({ type: "setTrackColour", trackId, colour }, TRACK_NOT_COLOURED),
    [editOrSay],
  );

  const renameTrack = useCallback(
    (trackId: number, name: string) => editOrSay({ type: "renameTrack", trackId, name }, TRACK_NOT_RENAMED),
    [editOrSay],
  );

  const moveTrack = useCallback(
    (trackId: number, place: number) => editOrSay({ type: "moveTrack", trackId, place }, TRACK_NOT_MOVED),
    [editOrSay],
  );

  const renameClip = useCallback(
    (clipId: number, name: string) => editOrSay({ type: "renameClip", clipId, name }, CLIP_NOT_RENAMED),
    [editOrSay],
  );

  const setTrackSound = useCallback(
    (track: TrackView, choice: SoundChoice) => {
      if (choice.kind === "rescan") return rescanPlugins();
      const step = choice.kind === "sound" ? soundPicked(track, choice.sound) : pluginPicked(track, choice.id);
      stepOrSay(step, SOUND_NOT_CHANGED);
    },
    [stepOrSay, rescanPlugins],
  );

  const effectActions = useMemo<EffectActions>(
    () => ({
      onEffect: (track, choice) => {
        if (choice.kind === "rescan") return rescanPlugins();
        if (choice.kind === "effect") stepOrSay(effectAdded(track, choice.id), EFFECTS_NOT_CHANGED);
      },
      onOpenEffect: (trackId, place) => {
        bridge.openEffectWindow(trackId, place).catch((error) => setNotice(messageOf(error)));
      },
      onRemoveEffect: (track, place) => stepOrSay(effectRemoved(track, place), EFFECTS_NOT_CHANGED),
      onMoveEffect: (from, place, onto) => stepOrSay(effectMoved(from, place, onto), EFFECTS_NOT_CHANGED),
      onSwitchEffect: (track, place, on) => stepOrSay(effectSwitched(track, place, on), EFFECTS_NOT_CHANGED),
    }),
    [bridge, stepOrSay, rescanPlugins],
  );

  const masterEffectsShown = whole?.masterEffects;
  const masterEffectsOn = whole?.masterEffectsOn;
  const masterEffects = useMemo<MasterEffects>(() => {
    const chain = masterChainOf({ masterEffects: masterEffectsShown ?? [], masterEffectsOn: masterEffectsOn ?? [] }, plugins);
    return {
      chain,
      actions: {
        onEffect: (choice) => {
          if (choice.kind === "rescan") return rescanPlugins();
          if (choice.kind === "effect") stepOrSay(masterEffectAdded(choice.id), EFFECTS_NOT_CHANGED);
        },
        onOpen: (place) => {
          bridge.openMasterEffectWindow(place).catch((error) => setNotice(messageOf(error)));
        },
        onRemove: (place) => stepOrSay(masterEffectRemoved(place), EFFECTS_NOT_CHANGED),
        onSwitch: (place, on) => stepOrSay(masterEffectSwitched(place, on), EFFECTS_NOT_CHANGED),
      },
      onMoveLast: (place) => stepOrSay(masterEffectMovedLast(place, chain), EFFECTS_NOT_CHANGED),
    };
  }, [masterEffectsShown, masterEffectsOn, plugins, bridge, stepOrSay, rescanPlugins]);

  const setGlideTime = useCallback(
    (trackId: number, ms: number) => {
      editOrSay({ type: "setGlideTime", trackId, ms }, GLIDE_NOT_CHANGED);
    },
    [editOrSay],
  );

  const duplicateTrack = useCallback(
    (trackId: number) => {
      stepOrSay({ type: "duplicateTrack", trackId }, TRACK_NOT_DUPLICATED);
    },
    [stepOrSay],
  );

  const deleteTrack = useCallback(
    (trackId: number) => {
      const name = trackNameOf(latest.current.whole, trackId);
      showOrSay(handStep(commandStep({ type: "removeTrack", trackId })), TRACK_NOT_DELETED, () =>
        setNotice(`${TRACK_DELETED}\u201c${name}\u201d. \u2318Z brings it back.`),
      );
    },
    [handStep, showOrSay],
  );

  const showSetting = useCallback((result: Promise<ProjectView>, refused: string = TRACK_NOT_CHANGED): Promise<void> => {
    return result
      .then((project) => {
        setWhole(project);
        setNotice(clearedIfStartsWith(refused));
      })
      .catch((error) => setNotice(`${refused}: ${messageOf(error)}`));
  }, []);

  const slider = useLiveSlider({ bridge, showSetting, editOrSay });
  const paneSizes = usePaneSizes(whole, bridge, showSetting);
  const soundWindow = useSoundWindow(whole, slider, editOrSay);
  const { masterVolume, reverbSize, reverbMix } = mixOf(whole);
  const masterNow = followed(masterVolume, whole?.masterVolumeCurve ?? [], playheadTick);
  const master = useMemo(() => masterSlider(masterNow.value, masterNow.byCurve, slider), [masterNow.value, masterNow.byCurve, slider]);
  const reverb = useMemo(() => reverbSliders(reverbSize, reverbMix, slider), [reverbSize, reverbMix, slider]);
  const sliders = useMemo(() => trackSliders(slider), [slider]);

  const pickRecordInput = useCallback((input: RecordInput) => showSetting(bridge.setRecordInput(input)), [bridge, showSetting]);

  const setKeySnap = useCallback((on: boolean) => showSetting(bridge.setKeySnap(on)), [bridge, showSetting]);

  const toggleMetronome = useCallback(() => {
    if (whole) void showSetting(bridge.setMetronome(!whole.metronomeOn), METRONOME_NOT_SWITCHED);
  }, [whole, bridge, showSetting]);

  const toggleCountIn = useCallback(() => {
    if (whole) void showSetting(bridge.setCountIn(!whole.countInOn), COUNT_IN_NOT_SWITCHED);
  }, [whole, bridge, showSetting]);

  const toggleRecordSnap = useCallback(() => {
    if (whole) void showSetting(bridge.setRecordSnap(!whole.recordSnap), SNAP_NOT_SWITCHED);
  }, [whole, bridge, showSetting]);

  const recordSnapOn = whole?.recordSnap ?? false;
  useEffect(() => {
    if (recordSnapOn) bridge.setGridStep(grid).catch(() => setNotice(SNAP_STEP_NOT_SENT));
  }, [bridge, recordSnapOn, grid]);

  const volumesOnTheirWay = useRef(new Map<number, { latest: number; caughtUp: Promise<void> }>());

  const setTrackVolume = useCallback(
    (trackId: number, volume: number): Promise<void> => {
      const onItsWay = volumesOnTheirWay.current.get(trackId);
      if (onItsWay) {
        onItsWay.latest = volume;
        return onItsWay.caughtUp;
      }
      const sending = { latest: volume, caughtUp: Promise.resolve() };
      volumesOnTheirWay.current.set(trackId, sending);
      sending.caughtUp = (async () => {
        let sent: number;
        do {
          sent = sending.latest;
          await showSetting(bridge.setTrackSetting(trackId, { type: "volume", volume: sent }));
        } while (sending.latest !== sent);
        volumesOnTheirWay.current.delete(trackId);
      })();
      return sending.caughtUp;
    },
    [bridge, showSetting],
  );

  const setTrackSetting = useCallback(
    (trackId: number, setting: TrackSetting): Promise<void> =>
      setting.type === "volume"
        ? setTrackVolume(trackId, setting.volume)
        : showSetting(bridge.setTrackSetting(trackId, setting)),
    [bridge, showSetting, setTrackVolume],
  );

  const setOthersShown = useCallback(
    (othersShown: boolean) => showSetting(bridge.setOthersShown(othersShown)),
    [bridge, showSetting],
  );

  const setClipsShown = useCallback(
    (clipsShown: boolean) => showSetting(bridge.setClipsShown(clipsShown)),
    [bridge, showSetting],
  );

  const setSoundMenus = useCallback(
    (soundMenus: boolean) => showSetting(bridge.setSoundMenus(soundMenus)),
    [bridge, showSetting],
  );

  const setGrid = useCallback((ticks: number) => showSetting(bridge.setGrid(ticks), GRID_NOT_CHANGED), [bridge, showSetting]);
  const [toolbarAsked, setToolbarAsked] = useState<{ hidden: ToolbarHidden; asking: number } | null>(null);
  const toolbarAsking = useRef(0);
  const toolbarHidden = toolbarAsked?.hidden ?? whole?.toolbarHidden ?? NONE_HIDDEN;
  const setToolbarHidden = useCallback(
    (hidden: ToolbarHidden) => {
      const asking = ++toolbarAsking.current;
      setToolbarAsked({ hidden, asking });
      return showSetting(bridge.setToolbarHidden(hidden), TOOLBAR_NOT_CHANGED).finally(() =>
        setToolbarAsked((asked) => (asked?.asking === asking ? null : asked)),
      );
    },
    [bridge, showSetting],
  );
  const onToolbar = (item: ToolbarItem) => shows(toolbarHidden, item);

  const proposedTracks = proposedTracksOf(whole);
  const proposalId = whole?.proposal?.id;
  useEffect(() => {
    const bringIntoView = firstNotShowing(proposedTracks, latest.current.shownTrack);
    if (bringIntoView !== null) setWantedTrack(bringIntoView);
  }, [proposalId]);

  const pickAtOnce = useCallback((selected: Selected) => {
    setPicked(selected);
    latest.current.onScreen = { ...latest.current.onScreen, selected };
  }, []);

  const showAtOnce = useCallback(
    (trackId: TrackId) => {
      chooseTrack(trackId);
      latest.current = { ...latest.current, shownTrack: trackId, onScreen: { ...latest.current.onScreen, showing: trackId } };
    },
    [chooseTrack],
  );

  const showPlannedView = useCallback(
    (plan: ViewPlan) => {
      if (plan.showTrack !== null) showAtOnce(plan.showTrack);
      const range = plan.range;
      if (range !== null) requestView(range);
      if (plan.selection !== null) pickAtOnce(plan.selection);
    },
    [showAtOnce, requestView, pickAtOnce],
  );

  const trackMenu = JSON.stringify(trackMenuLook(whole, shownTrack));
  useEffect(() => {
    const look = JSON.parse(trackMenu) as TrackMenuLook;
    bridge.showTrackMenu(look).catch((why: unknown) => console.error(`The Track menu could not be updated: ${messageOf(why)}`));
  }, [bridge, trackMenu]);
  const doTrackMenuAction = useRef(async (_: TrackMenuAction | null) => {});
  doTrackMenuAction.current = async (action) => {
    if (action?.type === "addTrack") addTrack(action.sound);
    if (action?.type === "duplicateTrack") duplicateTrack(action.trackId);
    if (action?.type === "deleteTrack") deleteTrack(action.trackId);
    if (action?.type === "trackSetting") await setTrackSetting(action.trackId, action.setting);
  };
  useEffect(
    () =>
      bridge.onTrackMenuChosen((choice) => {
        const tickedAsTheTrackHasIt = () => bridge.showTrackMenu(trackMenuLook(latest.current.whole, latest.current.shownTrack));
        const done = doTrackMenuAction.current(trackMenuAction(choice, latest.current.whole, latest.current.shownTrack));
        if (choice.type === "shownOnOthers" || choice.type === "showsOthers")
          void done.then(tickedAsTheTrackHasIt).catch((why: unknown) => console.error(`The Track menu could not be ticked: ${messageOf(why)}`));
      }),
    [bridge],
  );

  const trackHeads = whole?.trackHeads ?? TRACK_HEADS_ALL_SHOWN;
  useEffect(() => {
    bridge.tickTrackHeads(trackHeads).catch((why: unknown) => console.error(`View ▸ Track Heads could not be ticked: ${messageOf(why)}`));
  }, [bridge, trackHeads.pan, trackHeads.send, trackHeads.notesBehind]);
  const headsAsked = useRef<TrackHeads | null>(null);
  useEffect(
    () =>
      bridge.onTrackHeadChosen((part) => {
        const now = headsAsked.current ?? latest.current.whole?.trackHeads;
        const tickAsShown = () => bridge.tickTrackHeads(latest.current.whole?.trackHeads ?? TRACK_HEADS_ALL_SHOWN);
        if (!now) return void tickAsShown();
        const asked = flippedPart(now, part);
        headsAsked.current = asked;
        void bridge
          .setTrackHeads(asked)
          .then(setWhole)
          .catch((error: unknown) => {
            setNotice(`${TRACK_HEADS_NOT_CHANGED}: ${messageOf(error)}`);
            return tickAsShown();
          })
          .finally(() => {
            if (headsAsked.current === asked) headsAsked.current = null;
          });
      }),
    [bridge],
  );
  useTheme(bridge);

  const changeView = useCallback(
    async (change: ViewChange): Promise<ViewChanged> => {
      const { whole: now, shownTrack, onScreen } = latest.current;
      if (!now) throw new Error("nothing was changed: no project is open");
      const plan = planView(await viewToPlan(change, now, shownTrack, bridge), now, shownTrack, onScreen.selected, gridLabel);
      const told = plan.selectionToTell === null ? [] : [(await bridge.selectionInWords(plan.selectionToTell)).trim()];
      let shown = now;
      for (const set of settingsCallsFor(plan, bridge)) {
        const before = shown;
        shown = await withFailureWords("nothing more was changed", () => set(before));
        setWhole(shown);
      }
      for (const { notChanged, set } of appSettingsCallsFor(plan, bridge)) await withFailureWords(notChanged, set);
      showPlannedView(plan);
      return { done: [...plan.done, ...told], selection: plan.selection };
    },
    [bridge, showPlannedView],
  );

  const notesForWords = useMemo(
    () => notesForWordsOf(onScreenSelection, project?.tracks.find((track) => track.id === shownTrack), project?.lengthBars ?? 0),
    [onScreenSelection, project, shownTrack],
  );
  const barsInView = useMemo(() => barsInViewText(inView, whole?.ticksPerBar ?? null), [inView, whole]);

  latest.current.onScreen = { selected: onScreenSelection, showing: shownTrack, inView };
  useEffect(
    () =>
      bridge.onEditorAsked(({ id, ask }) => {
        void answerTo(ask, () => latest.current.onScreen, changeView).then((answer) => bridge.answerEditor(id, answer));
      }),
    [bridge, changeView],
  );

  const intoRepeats = useCallback((starts: readonly number[], trackId: TrackId, refused: string) => {
    const { whole } = latest.current;
    const looped = whole ? repeatsUnderAStart(starts, clipsOf(whole, trackId)) : undefined;
    if (!whole || !looped) return false;
    setNotice(`${refused}: ${repeatWords(looped, whole.ticksPerBar)}.`);
    return true;
  }, []);

  const addAsOneEdit = useCallback(
    (notes: PlacedNote[], refused: string) => {
      if (!project || project.trackId === null) return;
      const { trackId, lengthTicks } = project;
      if (anyStartsFrom(notes, lengthTicks)) {
        setNotice(`${refused}: ${PAST_THE_PROJECT_END}`);
        return;
      }
      if (intoRepeats(notes.map((note) => note.startTick), trackId, refused)) return;
      const adds: AddNote[] = notes.map((note) => ({ type: "addNote", trackId, ...note }));
      const result = handStep(oneEditOfNotes(adds, clipsOf(latest.current.whole, trackId), lengthTicks));
      const remember = (made: EditResult) => {
        const step = made.project.doneSteps.at(-1);
        if (step !== undefined) selectionBeforeStep.current.set(step, selection);
      };
      showOrSay(result, refused, remember, ADD_REFUSALS);
    },
    [handStep, intoRepeats, project, selection, showOrSay],
  );

  const duplicate = useCallback(() => {
    const originals = chosenNotes;
    if (originals.length === 0) return;
    const shift = duplicateShift(originals, grid);
    addAsOneEdit(shiftedLater(originals, shift), NOT_DUPLICATED);
  }, [chosenNotes, grid, addAsOneEdit]);

  const latestPlayhead = useRef(playheadTick);
  latestPlayhead.current = playheadTick;

  const copy = useCallback(() => {
    if (chosenNotes.length === 0) return false;
    clipboard.current = notesCopied(copyOf(chosenNotes, grid));
    return true;
  }, [chosenNotes, grid]);

  const paste = useCallback(
    () => addAsOneEdit(pasteAt(notesOn(clipboard.current), latestPlayhead.current, grid), NOT_PASTED),
    [addAsOneEdit, grid],
  );

  const [lyricOf, setLyricOf] = useState<NoteRef | null>(null);
  const lyricNoteThere = lyricOf !== null && (project?.notes ?? []).some((note) => sameNote(note, lyricOf));
  useEffect(() => {
    if (lyricOf !== null && !lyricNoteThere) setLyricOf(null);
  }, [lyricOf, lyricNoteThere]);

  const openLyric = useCallback(
    (note: NoteView) => {
      selectNotes([refOf(note)]);
      setLyricOf(refOf(note));
      const ticksPerBar = latest.current.whole?.ticksPerBar;
      const bringing = ticksPerBar === undefined ? null : viewBringing(note.startTick, inView, ticksPerBar);
      if (bringing) requestView(bringing);
    },
    [selectNotes, inView, requestView],
  );

  const lyricDone = useCallback(
    (note: NoteView, typed: string | null, then: LyricThen) => {
      const change = typed === null ? null : lyricChange(note, typed);
      if (change) edit(change);
      const next = then === "close" ? null : neighbourNote(project?.notes ?? [], note, then);
      if (next) openLyric(next);
      else setLyricOf(null);
    },
    [edit, openLyric, project],
  );

  const editLyric = useCallback(() => {
    const first = firstInTime(chosenNotes);
    if (first) openLyric(first);
  }, [chosenNotes, openLyric]);

  const splitClip = useCallback(() => {
    const ticksPerBar = latest.current.whole?.ticksPerBar;
    if (selectedClip === null || ticksPerBar === undefined) return;
    const split = splitAtThePlayhead(selectedClip, latestPlayhead.current, ticksPerBar);
    editOrSay(split, CLIP_NOT_SPLIT);
  }, [editOrSay, selectedClip]);

  const dropClip = useCallback((move: MoveClip) => editOrSay(move, CLIP_NOT_MOVED), [editOrSay]);

  const copyClipToTrack = useCallback((copy: DuplicateClip) => editOrSay(copy, CLIP_NOT_COPIED), [editOrSay]);

  const clipSendTargets = useMemo(() => tracksToSendTo(whole?.tracks ?? [], shownTrack), [whole, shownTrack]);

  const resizeClip = useCallback((resize: ResizeClip) => editOrSay(resize, CLIP_NOT_RESIZED), [editOrSay]);

  const loopClip = useCallback(
    (loop: LoopClip, stopped: string | null) => {
      void editOrSay(loop, CLIP_NOT_LOOPED).then((done) => {
        if (done && stopped) setNotice(stopped);
      });
    },
    [editOrSay],
  );

  const nudgeClip = useCallback(
    (way: NudgeWay) => {
      const { whole, shownTrack: onTrack } = latest.current;
      const clip = clipOnTrack(whole, onTrack, selectedClip);
      if (!whole || !clip) return;
      const nudge = clipNudge(clip, way, whole);
      if (nudge.type === "held") return setNotice(`${CLIP_NOT_MOVED}: ${nudge.why}`);
      setNotice(clearedIfStartsWith(CLIP_NOT_MOVED));
      editOrSay(nudge, CLIP_NOT_MOVED);
    },
    [editOrSay, selectedClip],
  );

  const copyClip = useCallback(() => {
    if (selectedClip !== null) clipboard.current = clipCopied(selectedClip);
  }, [selectedClip]);

  const pasteClip = useCallback(() => {
    const { whole, shownTrack: onTrack } = latest.current;
    const held = clipboard.current;
    if (!whole || onTrack === null || held.holds !== "clip") return;
    const copy = pasteOf(whole, held.clipId, latestPlayhead.current, onTrack);
    if (copy.type === "refused") return setNotice(`${CLIP_NOT_PASTED}: ${copy.why}`);
    const clipsBefore = clipsOf(whole, onTrack);
    showOrSay(handStep(commandStep(copy)), CLIP_NOT_PASTED, (made) => {
      const pasted = copyMade(clipsBefore, clipsOf(made.project, onTrack), copy.startTick);
      if (pasted) selectClip(pasted.id);
    });
  }, [handStep, selectClip, showOrSay]);

  const duplicateClip = useCallback(() => {
    const { whole, shownTrack: onTrack } = latest.current;
    const clip = clipOnTrack(whole, onTrack, selectedClip);
    if (!clip || onTrack === null) return;
    const copy = duplicateAfter(clip);
    const clipsBefore = clipsOf(whole, onTrack);
    showOrSay(handStep(commandStep(copy)), CLIP_NOT_DUPLICATED, (made) => {
      const copyOnTrack = copyMade(clipsBefore, clipsOf(made.project, onTrack), copy.startTick);
      if (copyOnTrack) selectClip(copyOnTrack.id);
    });
  }, [handStep, selectClip, selectedClip, showOrSay]);

  const drawClip = useCallback(
    (drawn: Span) => {
      if (shownTrack !== null) editOrSay(emptyClipOver(shownTrack, drawn), CLIP_NOT_MADE);
    },
    [editOrSay, shownTrack],
  );

  const deleteClip = useCallback(() => {
    if (selectedClip !== null) editOrSay({ type: "deleteClip", clipId: selectedClip }, CLIP_NOT_DELETED);
  }, [editOrSay, selectedClip]);

  const editOnRoll = useCallback(
    (command: EditCommand) => {
      if (command.type !== "addNote") return edit(command);
      if (intoRepeats([command.startTick], command.trackId, NOTE_NOT_ADDED)) return;
      stepOrSay(noteStep(command, clipsOf(latest.current.whole, command.trackId)), NOTE_NOT_ADDED);
    },
    [edit, intoRepeats, stepOrSay],
  );

  const showDragEffect = useCallback(
    (effect: DragEffect | null) => {
      setDragEffect(effect);
      const edge = effect?.heldAt;
      setNotice(project && edge ? heldAtEdgeWords(edge, project.ticksPerBar) : clearedIfStartsWith(HELD_AT_AN_EDGE));
    },
    [project],
  );

  const moveSelection = useCallback(
    (deltaTicks: number, deltaPitch: number) => {
      const edge = project && edgeCrossed(chosenNotes, deltaTicks, project);
      if (project && edge) return setNotice(`${NOTES_NOT_MOVED}: ${edgeCrossedWords(edge, project.ticksPerBar)}`);
      setNotice(clearedIfStartsWith(NOTES_NOT_MOVED));
      edit({ type: "moveNotes", notes: selection, deltaTicks, deltaPitch });
    },
    [chosenNotes, edit, project, selection],
  );

  const auditionPad = useCallback((pitch: number) => void bridge.auditionPad(pitch).catch(console.error), [bridge]);

  const setVelocities = useCallback(
    (notes: readonly (NoteRef & { velocity: number })[]) =>
      edit({ type: "setVelocities", notes: notes.map(({ clipId, noteId, velocity }) => ({ clipId, noteId, velocity })) }),
    [edit],
  );

  const acceptProposal = useCallback(() => {
    if (!proposal || claudeBusy) return;
    const { id } = proposal;
    const newestStepBefore = stepAnUndoWouldUndo.current;
    show(bridge.acceptProposal(id), ({ accepted, variation, notes, project, tracks }) => {
      if (!accepted) return;
      const step = acceptedStep(newestStepBefore, project.doneSteps);
      setAcceptedProposals((all) => [...all, { id, variation, added: notes.length, step, tracks: changedRows(tracks) }]);
    });
  }, [bridge, claudeBusy, proposal, show]);

  const rejectProposal = useCallback(() => {
    if (!proposal) return;
    bridge
      .rejectProposal()
      .then(setWhole)
      .catch((error) => console.error("reject failed:", error));
  }, [bridge, proposal]);

  const bringBack = useCallback(
    (id: number) =>
      bridge.bringBack(id).then(
        ({ project }) => {
          setWhole(project);
          setNotice(clearedIfStartsWith(CANT_BRING_BACK));
          return project;
        },
        (error) => {
          setNotice(isBringBackRefused(error) ? error.shown : messageOf(error));
          return null;
        },
      ),
    [bridge],
  );

  const hear = useCallback(
    (side: Hearing) => {
      if (!proposal || proposal.hearing === side) return;
      bridge
        .hear(side)
        .then(setWhole)
        .catch((error) => console.error("could not switch what is playing:", error));
    },
    [bridge, proposal],
  );

  const pickVariation = useCallback(
    (trackId: TrackId | null, index: number) => {
      if (!proposal || index >= proposal.variations.length) return;
      if (isPickedAlready(proposal, trackId, index) && proposal.hearing === "proposal") return;
      bridge
        .pickVariation(proposal.id, trackId, index)
        .then(setWhole)
        .catch((error) => console.error("could not switch variation:", error));
    },
    [bridge, proposal],
  );

  const settingsClosed = () => {
    setSettingsRaised(null);
    if (!settingsOnTake) return;
    setSettingsOnTake(false);
    setTeachingNudge(null);
    setNotice((now) => (now === teachingNudge ? null : now));
    bridge.takeFixed().then(
      (project) => {
        if (project !== null) showChangeMadeElsewhere(project);
      },
      (why: unknown) => setNotice(messageOf(why)),
    );
  };

  const keyHandlers: KeyHandlers = {
    stopClaude: () => chat.current?.stop(),
    keepProposal: () => discardAnswer?.(false),
    cancelLeaving,
    closeNewDialog: () => setCreating(false),
    closeSettings: () => {
      if (inSettings) settingsClosed();
      setCustomizing(false);
      setSavingLayout(false);
    },
    newProject: () => openNewDialog(),
    save: ({ saveAs }) => save(saveAs),
    open: () => open(),
    focusChat: () => chatInput.current?.focus(),
    dictate: () => {
      if (!chatInput.current) return;
      chatInput.current.focus();
      chat.current?.toggleDictation();
    },
    duplicate: () => duplicate(),
    selectAll: () => {
      window.getSelection()?.removeAllRanges();
      selectNotes(noteRefsOf(project?.notes ?? []));
    },
    copy: () => void copy(),
    cut: () => {
      if (copy()) edit({ type: "deleteNotes", notes: selection });
    },
    paste: () => paste(),
    copyClip: () => copyClip(),
    pasteClip: () => pasteClip(),
    acceptProposal: () => acceptProposal(),
    rejectProposal: () => rejectProposal(),
    moveNotes: ({ deltaTicks, deltaPitch }) => moveSelection(deltaTicks, deltaPitch),
    setVelocities: ({ notes }) => setVelocities(notes),
    selectVariation: ({ index }) => pickVariation(null, index),
    quantise: ({ stepTicks }) => edit({ type: "quantiseNotes", notes: selection, stepTicks }),
    editLyric: () => editLyric(),
    fit: () => fit(),
    hear: ({ side }) => hear(side),
    deleteNotes: () => edit({ type: "deleteNotes", notes: selection }),
    splitClip: () => splitClip(),
    deleteClip: () => deleteClip(),
    nudgeClip: ({ way }) => nudgeClip(way),
    duplicateClip: () => duplicateClip(),
    undo: () => show(handStep({ type: "undo" })),
    redo: () => show(handStep({ type: "redo" })),
    clearSelection: () => setPicked(NOTHING_SELECTED),
    togglePencil,
    pencilOff: () => setPencil(false),
    togglePlayback: () => toggle(),
    goToStart,
    toggleCycle,
    toggleMetronome,
    record: () => record(),
  };
  function keyTakenOnScreenNow(press: KeyPress) {
    const { preventDefault, action } = keyOutcome(press, {
      askingToDiscard: discardAnswer !== null,
      leaving: askingToLeave !== null,
      savingToLeave: leaving.saving,
      creating,
      inSettings: inSettings || customizing || savingLayout,
      opening,
      selected: mixing ? 0 : selection.length,
      chosenNotes: mixing ? [] : chosenNotes,
      clipboard: mixing && clipboard.current.holds === "notes" ? "nothing" : clipboard.current.holds,
      proposal: proposal && { hearing: proposal.hearing, variations: proposal.variations.length, stillWriting: claudeBusy },
      onDrumTrack,
      grid,
      textSelectedOnPage: textIsSelectedOnPage(),
      pencil,
      clipSelected: selectedClip !== null,
      recording: takeUnderway,
    });
    if (action) runKeyAction(keyHandlers, action);
    return preventDefault;
  }
  useKeysOnWhatIsShown(keyTakenOnScreenNow, bridge);

  const selectedNotes = whereDraggedTo(chosenNotes, dragEffect?.landedNotes);

  const dialogIsUp = creating || inSettings || customizing || savingLayout || askingToLeave !== null || discardAnswer !== null || saveFirstAnswer !== null || includeSilentAnswer !== null;
  const raiseSettings = (startOn: SettingsPane) => {
    if (inSettings || !dialogIsUp) {
      if (!inSettings) setSettingsStartOn(startOn);
      setSettingsRaised((raised) => (raised ?? 0) + 1);
    }
  };
  openSettings.current = () => raiseSettings(FIRST_PANE);
  const teachOnTheTake = () => {
    if (dialogIsUp) return;
    setSettingsOnTake(true);
    raiseSettings(TEACHING_PANE);
  };
  useEffect(() => {
    if (dialogIsUp) setToolbarMenuAt(null);
  }, [dialogIsUp]);
  openCustomizeToolbar.current = () => {
    if (!dialogIsUp && whole) setCustomizing(true);
  };
  chooseArrangement.current = (arrangement) => {
    if (dialogIsUp || !whole) return;
    void showSetting(bridge.setArrangement(arrangement), ARRANGEMENT_NOT_SHOWN);
  };
  const writeWith = (trackId: number) => {
    chooseTrack(trackId);
    void showSetting(bridge.setArrangement("write"), ARRANGEMENT_NOT_SHOWN);
  };
  const mixing = whole?.arrangement === "mix";
  useEffect(() => {
    if (mixing) setPicked((current) => ("notes" in current ? NOTHING_SELECTED : current));
  }, [mixing]);
  chooseLayout.current = (chosen) => {
    if (dialogIsUp || !whole) return;
    if (chosen.type === "saveAs") setSavingLayout(true);
    else void showSetting(bridge.applyLayout(chosen.name), LAYOUT_NOT_APPLIED);
  };

  const proposalBar = proposalInRoll && proposal && (
    <ProposalBar open={proposal} stillWriting={claudeBusy} onAccept={acceptProposal} onReject={rejectProposal} onHear={hear} onPick={pickVariation} />
  );
  const songMap = whole && (
    <>
      <SongMap
        tracks={whole.tracks}
        showing={shown?.trackId ?? null}
        lengthTicks={whole.lengthTicks}
        ticksPerBar={whole.ticksPerBar}
        cycle={whole.cycleRange}
        cycling={whole.cycleOn}
        playheadTick={playheadTick}
        selectedClip={selectedClip}
        onShowClip={showClip}
      />
      <PaneDivider {...paneSizes.divider("songMap")} />
    </>
  );
  return (
    <main style={{ display: "flex", flexDirection: "column", height: "100%" }}>
      <header
        className="toolbar"
        inert={dialogIsUp}
        onContextMenu={(event) => {
          if (!whole || isTextEntry(event.target)) return;
          event.preventDefault();
          setToolbarMenuAt({ x: event.clientX, y: event.clientY });
        }}
      >
        <div className="toolbar-row">
          <ToolbarZone name="Transport">
            <PlayControls transport={transport} countIn={countsIn(whole)} onToggle={toggle} onRecord={record} />
          </ToolbarZone>
          {whole && (
            <>
              {zoneShown(toolbarHidden, "Recording") && (
                <ToolbarZone name="Recording">
                  {onToolbar("cycle") && <ToolbarSwitch words={CYCLE_WORDS} on={whole.cycleOn} onToggle={toggleCycle} />}
                  {onToolbar("metronome") && <ToolbarSwitch words={METRONOME_WORDS} on={whole.metronomeOn} onToggle={toggleMetronome} />}
                  {onToolbar("count_in") && <ToolbarSwitch words={COUNT_IN_WORDS} on={whole.countInOn} onToggle={toggleCountIn} />}
                </ToolbarZone>
              )}
              {inputZoneHasControls(whole, shownTrack, onDrumTrack, onToolbar) && (
                <ToolbarZone name="Input">
                  <RecordInputControls
                    bridge={bridge}
                    whole={whole}
                    shownTrack={shownTrack}
                    onDrumTrack={onDrumTrack}
                    onPickInput={pickRecordInput}
                    onSetKeySnap={setKeySnap}
                    shown={onToolbar}
                  />
                  {onToolbar("record_snap") && <ToolbarSwitch words={SNAP_WORDS} on={whole.recordSnap} onToggle={toggleRecordSnap} />}
                </ToolbarZone>
              )}
            </>
          )}
          <ToolbarSlot name="Status">
            {proposal && <HearingStatus hearing={proposal.hearing} playing={playing} />}
            <MicReadout bridge={bridge} takeUnderway={takeUnderway} />
          </ToolbarSlot>
        </div>
        <div className="toolbar-row">
          {zoneShown(toolbarHidden, "Editing") && (
            <ToolbarZone name="Editing">
              {onToolbar("pencil") && <ToolbarSwitch words={PENCIL_WORDS} on={pencil} onToggle={togglePencil} />}
              {onToolbar("fit") && (
                <button type="button" className="tool" title={withKey("Show the whole project", "fit")} aria-keyshortcuts={TOOLBAR_KEYS.fit} onClick={fit}>
                  Fit
                  <ToolbarKey command="fit" />
                </button>
              )}
              {onToolbar("grid") && <GridPicker grid={grid} onPick={setGrid} />}
            </ToolbarZone>
          )}
          {project && zoneShown(toolbarHidden, "Project") && (
            <ToolbarZone name="Project">
              <ProjectFields project={project} scales={scales} revision={coreAnswers} onEdit={edit} shown={onToolbar} />
            </ToolbarZone>
          )}
          {onToolbar("selection") && (
            <ToolbarSlot name="Selection">
              <SelectedCount count={selection.length} />
              {project && <SelectionReadout notes={selectedNotes} meter={project} pads={pads} />}
              <SelectionVelocity notes={chosenNotes} revision={coreAnswers} onChange={setVelocities} />
            </ToolbarSlot>
          )}
          {keyboards && onToolbar("midi_keyboard") && (
            <ToolbarZone name="MIDI keyboard">
              <KeyboardStatus opened={keyboards} />
            </ToolbarZone>
          )}
        </div>
      </header>
      {shownNotice && (
        <div className="app-notice" inert={dialogIsUp}>
          <p role="alert">{shownNotice}</p>
          {teachingNudge !== null && teachingNudge === notice && (
            <button type="button" onClick={teachOnTheTake}>
              Teach Your Sounds…
            </button>
          )}
          {pluginStopped?.notice === notice && (
            <button type="button" onClick={() => restartPlugin(pluginStopped)}>
              Restart
            </button>
          )}
          {notice && (
            <button type="button" className="quiet" onClick={() => setNotice(null)}>
              Dismiss
            </button>
          )}
        </div>
      )}
      <div inert={dialogIsUp} className="workspace" style={paneSizes.style}>
          {mixing && whole && (
            <div className="mix-column">
              {proposalBar}
              {songMap}
              <MixView
                tracks={whole.tracks}
                levels={levels}
                masterLevel={masterLevel}
                restVolume={whole.restVolume}
                playheadTick={playheadTick}
                plugins={plugins}
                effectActions={effectActions}
                sliders={sliders}
                master={master}
                masterEffects={masterEffects}
                reverb={reverb}
                onTrackSetting={setTrackSetting}
                onColour={setTrackColour}
                onWrite={writeWith}
              />
            </div>
          )}
          {!mixing && shown && whole && (
            <TrackList
              tracks={whole.tracks}
              playheadTick={playheadTick}
              levels={levels}
              masterLevel={masterLevel}
              shown={shown.trackId}
              othersShown={whole.othersShown}
              clipsShown={whole.clipsShown}
              soundMenus={whole.soundMenus}
              trackHeads={trackHeads}
              restVolume={whole.restVolume}
              sounds={whole.sounds}
              plugins={plugins}
              proposed={proposedTracks}
              onShow={chooseTrack}
              onAdd={addTrack}
              onRename={renameTrack}
              onDuplicate={duplicateTrack}
              onColour={setTrackColour}
              onMove={moveTrack}
              onSound={setTrackSound}
              onOpenPlugin={openPlugin}
              onRestartPlugin={restartTrackPlugin}
              onOpenSound={soundWindow.open}
              effectActions={effectActions}
              onDelete={deleteTrack}
              onTrackSetting={setTrackSetting}
              onOthersShown={setOthersShown}
              onClipsShown={setClipsShown}
              onSoundMenus={setSoundMenus}
              master={master}
              masterEffects={masterEffects}
              reverb={reverb}
              sliders={sliders}
            />
          )}
          {!mixing && shown && whole && <PaneDivider {...paneSizes.divider("trackList")} />}
          {soundWindow.shown && <SoundSettingsWindow key={soundWindow.shown.track.id} {...soundWindow.shown} sends={soundWindow.sends} onGlide={setGlideTime} onClose={soundWindow.close} />}
          {!mixing && (
            <div className="roll-column" style={colourOfTheShownTrack(whole?.tracks, shown?.trackId)}>
              {proposalBar}
              {shown && whole?.clipsShown && songMap}
              {shown && (
                <PianoRoll
                  key={projectsOpened}
                  project={shown.onRoll}
                  behind={shown.behind}
                  live={liveNotes}
                  clips={shown.clips}
                  pads={shown.pads}
                  home={shown.home}
                  audio={shown.audio}
                  peaksOf={bridge.audioPeaks}
                  playheadTick={playheadTick}
                  selection={selection}
                  selectedClip={selectedClip}
                  grid={grid}
                  pencil={pencil}
                  onEdit={editOnRoll}
                  onAudition={auditionPad}
                  onSelect={selectNotes}
                  onSelectClip={selectClip}
                  onRenameClip={renameClip}
                  onDropClip={dropClip}
                  tracksToSendTo={clipSendTargets}
                  onMoveClipToTrack={dropClip}
                  onCopyClipToTrack={copyClipToTrack}
                  onResizeClip={resizeClip}
                  onLoopClip={loopClip}
                  onRepeatsPressed={setNotice}
                  onDrawClip={drawClip}
                  onSeek={seek}
                  playing={playing}
                  viewRequest={viewRequest}
                  onViewChange={setInView}
                  onPreview={showDragEffect}
                  lanesShown={lanesShown}
                  onLanesShown={setLanesShown}
                  lyricOf={lyricOf}
                  onOpenLyric={openLyric}
                  onLyricDone={lyricDone}
                />
              )}
            </div>
          )}
        <PaneDivider {...paneSizes.divider("chat")} />
        <ChatPanel
          ref={chat}
          recording={takeUnderway}
          key={projectsOpened}
          onBusy={setClaudeBusy}
          musicUnsaved={project?.unsaved ?? false}
          onWaitingForFirstSave={setConversationWaitingForFirstSave}
          bridge={bridge}
          selected={onScreenSelection}
          showing={shownTrack}
          grid={grid}
          inView={barsInView}
          onView={changeView}
          sounds={soundsOf(whole)}
          kindsOfChange={kindsOf(whole)}
          createProvider={createProvider}
          readPicture={readPictureHere}
          scales={scales}
          inputRef={chatInput}
          proposal={proposal}
          accepted={acceptedProposals}
          setAside={whole?.setAside ?? NONE_SET_ASIDE}
          onBringBack={bringBack}
          {...undoHistoryOf(project)}
          onUndoStep={undoStep}
          onProject={showChangeMadeElsewhere}
          onAccept={acceptProposal}
          onReject={rejectProposal}
          onHear={hear}
          onPickVariation={pickVariation}
          onPickAudio={pickAudioForClaude}
          proposalInRoll={proposalInRoll}
          notesForWords={notesForWords}
        />
      </div>
      {creating && !askingToLeave && (
        <NewProjectDialog
          error={createError}
          blocked={blocked}
          onCreate={(meter) => blocked || replaceProject(() => bridge.newProject(meter))}
          onDemo={() => blocked || replaceProject(() => bridge.newFromDemo())}
          onCancel={() => opening || setCreating(false)}
        />
      )}
      {settingsRaised !== null && !askingToLeave && <SettingsWindow bridge={bridge} raised={settingsRaised} startOn={settingsStartOn} onTake={settingsOnTake} onClose={settingsClosed} />}
      {customizing && !askingToLeave && <CustomizeToolbar hidden={toolbarHidden} onChange={setToolbarHidden} onClose={() => setCustomizing(false)} />}
      {savingLayout && !askingToLeave && <SaveLayoutSheet onSave={(name) => bridge.saveLayoutAs(name)} onClose={() => setSavingLayout(false)} />}
      {toolbarMenuAt && !dialogIsUp && <ToolbarMenu at={toolbarMenuAt} onCustomize={() => openCustomizeToolbar.current()} onClose={() => setToolbarMenuAt(null)} />}
      {saveFirstAnswer && <SaveFirstDialog onSave={() => saveFirstAnswer(true)} onCancel={() => saveFirstAnswer(false)} />}
      {includeSilentAnswer && (
        <ExportSilentDialog count={silentCount} onLeaveOut={() => includeSilentAnswer(false)} onInclude={() => includeSilentAnswer(true)} />
      )}
      {discardAnswer && (
        <DiscardProposalDialog
          onDiscard={(dontAskAgain) => {
            if (dontAskAgain) stopAsking();
            discardAnswer(true);
          }}
          onCancel={() => discardAnswer(false)}
        />
      )}
      {askingToLeave && (
        <UnsavedChangesDialog
          name={projectName}
          error={leaving.error}
          saving={leaving.saving}
          onSave={saveThenLeave}
          onDiscard={leaveWithoutSaving}
          onCancel={cancelLeaving}
        />
      )}
    </main>
  );
}
