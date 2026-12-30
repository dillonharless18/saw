import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { keyOutcome, runKeyAction, type KeyHandlers, type KeyPress } from "./appKeys";
import { barsInViewText, hasUnsavedWork, redidAStepKeepingTheSelection, kindsOf, latestStepOf, noteRefsOf, onlyNotesThere, onScreenOf, proposedTracksOf, soundsOf, undoHistoryOf, whereDraggedTo } from "./appView";
import { AppDialogs } from "./app/AppDialogs";
import { AppNotice } from "./app/AppNotice";
import type { Latest } from "./app/latest";
import { aQuestionIsAsked, aSheetIsUp } from "./app/appWindows";
import { useAppWindows } from "./app/useAppWindows";
import { useArrangementMenus } from "./app/useArrangementMenus";
import { useClipActions } from "./app/useClipActions";
import { useEditorAnswers } from "./app/useEditorAnswers";
import { useEditResults } from "./app/useEditResults";
import { useEngineFeeds } from "./app/useEngineFeeds";
import { useBounces } from "./app/useBounces";
import { useExports } from "./app/useExports";
import { useChecks } from "./app/useChecks";
import { NO_WORD_MARKS } from "./model/wordStress/wordsMarked";
import { useFileMenu } from "./app/useFileMenu";
import { KeptVersionsDialogs, useKeptVersions } from "./versions/VersionsDialogs";
import { useFileWork } from "./app/useFileWork";
import { useLyricEditing } from "./app/useLyricEditing";
import { useMixWiring } from "./app/useMixWiring";
import { useNoteActions } from "./app/useNoteActions";
import { usePlaying } from "./app/usePlaying";
import { usePlugins } from "./app/usePlugins";
import { useProjectFiles } from "./app/useProjectFiles";
import { useProposalActions } from "./app/useProposalActions";
import { useSettingActions } from "./app/useSettingActions";
import { useStressList } from "./app/useStressList";
import { useTrackActions } from "./app/useTrackActions";
import { useTrackMenus } from "./app/useTrackMenus";
import { useTrackSelection } from "./app/useTrackSelection";
import { useTone } from "./app/useTone";
import { ToneCardView } from "./ToneCardView";
import { NOTHING_SELECTED, STOPPED, type Bridge, type ClipId, type NoteRef, type ProjectView, type Selected, type SetAsideView, type TrackId } from "./bridge";
import { keepDroppedFilesFromOpening } from "./chat/fileDrops";
import { ChatPanel, type AcceptedProposal, type ChatHandle } from "./chat/ChatPanel";
import { barsChoiceOf } from "./chat/someBars";
import { BROWSER_DRAWING, readPicture, type PictureDrawing } from "./chat/readPicture";
import { clipOnTrack } from "./clipCommands";
import { EMPTY_CLIPBOARD, forAnotherProject, type Clipboard } from "./clipboard";
import { NOTHING_ON_SCREEN } from "./editorAsked";
import { aMenuIsOpenOnPage, textIsSelectedOnPage } from "./keyPress";
import { claudeAskingAsKept, type CreateProvider } from "./model/askingAsKept";
import { notesForWords as notesForWordsOf } from "./model/toolRequests";
import { NOTHING_SPENT, spentAfter, type CallUsage, type Spent } from "./model/usage";
import { MixView } from "./MixView";
import { projectToShow } from "./newerProject";
import { OpeningScreen } from "./OpeningScreen";
import { coversTheProject, leavePromptNames } from "./openingState";
import { useFocusKeptUnder } from "./useFocusKeptUnder";
import { PaneDivider } from "./PaneDivider";
import type { LaneSetting } from "./automationLane";
import type { Shown } from "./pianoRoll/frameState";
import { NO_VIEW_REQUEST, PianoRoll, type DragEffect, type ViewRequest } from "./pianoRoll/PianoRoll";
import { ProposalBar } from "./pianoRoll/ProposalBar";
import { usePattern } from "./app/usePattern";
import { useSwing } from "./app/useSwing";
import { PatternBox } from "./pianoRoll/PatternBox";
import { SwingBox } from "./pianoRoll/SwingBox";
import { viewFromBarLineBefore, type View } from "./pianoRoll/view";
import { aTakeIsUnderway } from "./PlayControls";
import { selectedOnScreen, clipIn, notesIn } from "./selection";
import { noticeAfterTheTake } from "./beatboxNotices";
import { SongMap } from "./SongMap";
import { useSections } from "./app/useSections";
import { SectionLane } from "./sections/SectionLane";
import { wholeSongInPercent } from "./pianoRoll/clipBlocks";
import type { TimeAxis } from "./pianoRoll/geometry";
import { noticeShown } from "./soundStopped";
import { emptied, noticeAfter, said, type Notice, type NoticeEvent } from "./notice";
import { SoundSettingsWindow } from "./SoundSettingsWindow";
import { DrawnEffectWindow } from "./DrawnEffectWindow";
import { DialogsOverTheWindow, useDeepDialogCount } from "./drawnOverTheWindow";
import { useDrawnEffectWindow } from "./useDrawnEffectWindow";
import { AppToolbar, type ToolbarActions } from "./toolbar/AppToolbar";
import { TeachSoundsWindow } from "./teachSounds/TeachSoundsWindow";
import { takeToShow } from "./teachSounds/teachSoundsState";
import { useTeachSoundsWindow } from "./teachSounds/useTeachSoundsWindow";
import { colourOfTheShownTrack } from "./trackColours";
import { TrackList } from "./TrackList";
import { UnsavedChangesDialog } from "./UnsavedChangesDialog";
import { firstNotShowing, showTrack } from "./tracks";
import { useEffectActions } from "./useEffectActions";
import { useKeysOnWhatIsShown } from "./useKeysOnWhatIsShown";
import { useLiveNotesOn } from "./useLiveNotes";
import { useOpenedKeyboards } from "./useOpenedKeyboards";
import { usePaneSizes } from "./usePaneSizes";
import { useColourTheme } from "./useColourTheme";
import { useTheme } from "./useTheme";
import { useVelocityAsYouDrag } from "./velocityAsYouDrag";
import { SideStrip } from "./strip/SideStrip";
import { isPane, lensEntryName, type StripEntryId } from "./strip/stripEntries";
import { useRightPane } from "./strip/useRightPane";
import { useStrip } from "./strip/useStrip";
import { onStrip, stripInContext } from "./strip/stripChoice";

const DEFAULT_GRID = 240;
const CHECKS_REFUSED = "checks refused";
const REPEATS_PRESSED = "repeats pressed";
const NONE_SET_ASIDE: SetAsideView[] = [];

export interface AppProps {
  bridge: Bridge;
  createProvider?: CreateProvider;
  pictureDrawing?: PictureDrawing;
}

export default function App({ bridge, createProvider: givenProvider, pictureDrawing = BROWSER_DRAWING }: AppProps) {
  const createProvider = useMemo(() => givenProvider ?? claudeAskingAsKept(bridge), [givenProvider, bridge]);
  const readPictureHere = useCallback((file: File) => readPicture(file, pictureDrawing), [pictureDrawing]);
  useEffect(() => keepDroppedFilesFromOpening(window), []);
  const chatInput = useRef<HTMLTextAreaElement | HTMLInputElement>(null);
  const chat = useRef<ChatHandle>(null);
  const [notice, setNotice] = useState<Notice | null>(null);
  const tell = useCallback((event: NoticeEvent) => setNotice((now) => noticeAfter(now, event)), []);
  const { transport, setTransport, levels, busLevels, masterLevel, playheadTick, setPlayheadTick, scales, soundStopped } = useEngineFeeds(bridge, tell);
  const { playing } = transport;
  const takeUnderway = aTakeIsUnderway(transport);
  const [whole, setWholeShown] = useState<ProjectView | null>(null);
  const setWhole = useCallback((sent: ProjectView) => setWholeShown((shown) => projectToShow(shown, sent)), []);
  const [wantedTrack, setWantedTrack] = useState<number | null>(null);
  const shown = useMemo(() => (whole ? showTrack(whole, wantedTrack) : null), [whole, wantedTrack]);
  const { project, trackId: shownTrack, pads, onDrumTrack, proposal } = onScreenOf(shown);
  const proposalInRoll = Boolean(shown && proposal);
  const keyboards = useOpenedKeyboards(bridge);
  const liveNotes = useLiveNotesOn(bridge, shownTrack);
  const latest = useRef<Latest>({ whole, shownTrack, selectedTracks: [], onDrumTrack, keyboards, onScreen: NOTHING_ON_SCREEN });
  latest.current = { ...latest.current, whole, shownTrack, onDrumTrack, keyboards };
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
  const [velocityShown, setVelocityShown] = useState(false);
  const flipVelocityShown = useCallback(() => setVelocityShown((on) => !on), []);
  const velocityAsYouDrag = useVelocityAsYouDrag(bridge);
  const togglePencil = useCallback(() => setPencil((on) => !on), []);
  const [onlySoundsInUse, setOnlySoundsInUse] = useState(false);
  const toggleSoundsInUse = useCallback(() => setOnlySoundsInUse((on) => !on), []);
  const [coreAnswers, setCoreAnswers] = useState(0);
  const [viewRequest, setViewRequest] = useState<ViewRequest>(NO_VIEW_REQUEST);
  const [inView, setInView] = useState<View | null>(null);
  const requestView = useCallback((show: Shown) => setViewRequest((last) => ({ serial: last.serial + 1, show })), []);
  const fit = useCallback(() => requestView("all"), [requestView]);
  const [dragEffect, setDragEffect] = useState<DragEffect | null>(null);
  const [acceptedProposals, setAcceptedProposals] = useState<AcceptedProposal[]>([]);
  const [projectsOpened, setProjectsOpened] = useState(0);
  const [claudeBusy, setClaudeBusy] = useState(false);
  const { deepDialogUp, count: countDeepDialog } = useDeepDialogCount();
  const [sessionSpent, setSessionSpent] = useState<Spent>(NOTHING_SPENT);
  const addSessionSpent = useCallback((calls: readonly CallUsage[]) => setSessionSpent((now) => spentAfter(now, calls)), []);
  const [conversationWaitingForFirstSave, setConversationWaitingForFirstSave] = useState(false);

  const selectionBeforeStep = useRef(new Map<number, NoteRef[]>());
  const stepsKeepingTheSelection = useRef(new Set<number>());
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
    stepsKeepingTheSelection.current.clear();
    clipboard.current = forAnotherProject(clipboard.current);
  }, []);

  const unsaved = hasUnsavedWork(project, conversationWaitingForFirstSave);
  const { takeAskedFor, seek, goToStart, toggle, record } = usePlaying({ bridge, chat, latest, takeUnderway, setPlayheadTick, requestView, tell });
  const fileWork = useFileWork(tell);
  const files = useProjectFiles({ bridge, chat, fileWork, startOn, setWhole, tell, whole, unsaved, conversationWaitingForFirstSave, claudeBusy, takeUnderway, takeAskedFor });
  const { creating, opening, leaving: leavingNow, openingScreen } = files;
  const covered = coversTheProject(openingScreen);
  useFocusKeptUnder(covered);
  const { leaving, cancelLeaving } = leavingNow;
  const exports = useExports({ bridge, latest, fileWork, tell });
  const wholeNow = useCallback(() => latest.current.whole, []);
  const { plugins, pluginStopped, rescanPlugins, openPlugin, restartTrackPlugin, restartPlugin } = usePlugins({ bridge, setWhole, tell, projectsOpened });
  const shownNotice = noticeShown(notice?.words ?? null, soundStopped);

  useEffect(() => {
    bridge.trackShowing(shownTrack).catch((error) => console.error("could not tell the keyboard which track shows:", error));
  }, [bridge, shownTrack]);

  const edits = useEditResults({ bridge, latest, stepAnUndoWouldUndo, selectionBeforeStep, setWhole, setWantedTrack, setPicked, setCoreAnswers, tell });
  const { show, showOrSay, showChangeMadeElsewhere, handStep, edit, undoStep, stepOrSay, editOrSay, discardAnswer } = edits;
  const letGoOfNotesAndClips = useCallback(() => setPicked(NOTHING_SELECTED), []);
  const sectionWork = useSections({ whole, somethingElsePicked: selection.length > 0 || selectedClip !== null, letGoOfTheRest: letGoOfNotesAndClips, editOrSay, requestView });
  const sectionLane = (axis: TimeAxis | null, gutter: number, onTheMap = false) =>
    whole && (
      <SectionLane
        sections={whole.sections}
        axis={axis}
        gutter={gutter}
        meter={whole}
        cycle={whole}
        selected={sectionWork.selected}
        actions={sectionWork.actions}
        showsOnClick={onTheMap}
        addLabel={onTheMap ? "Sections" : undefined}
      />
    );
  const askerAside = useCallback(() => chat.current?.askerAside() ?? null, []);
  const tone = useTone({ bridge, fileWork, wholeNow, showChangeMadeElsewhere, tell, projectsOpened, askerAside });
  const sayChecksRefused = useCallback((why: string) => tell(said(CHECKS_REFUSED, why)), [tell]);
  const checks = useChecks({ shown: project, whole, projectsOpened, bridge, onProject: showChangeMadeElsewhere, onRefused: sayChecksRefused });
  const stressList = useStressList({ bridge, tell });


  const chooseTrack = useCallback((trackId: number) => {
    if (trackId === latest.current.shownTrack) return;
    setWantedTrack(trackId);
    setPicked(NOTHING_SELECTED);
  }, []);

  const { selected: selectedTracks, names: selectedTrackNames, pick: pickTrack } = useTrackSelection({ whole, shownTrack, projectsOpened, show: chooseTrack });
  latest.current.selectedTracks = selectedTracks;

  const showClip = useCallback(
    (trackId: TrackId, clipId: ClipId) => {
      chooseTrack(trackId);
      selectClip(clipId);
      const clip = clipOnTrack(whole, trackId, clipId);
      const atItsBar = clip && whole && viewFromBarLineBefore(clip.startTick, inView, whole.ticksPerBar);
      if (atItsBar) requestView(atItsBar);
    },
    [chooseTrack, selectClip, inView, whole, requestView],
  );

  const tracks = useTrackActions({ latest, playheadNow, handStep, showOrSay, stepOrSay, editOrSay, chooseTrack, rescanPlugins, withFile: fileWork.withFile, pickAudio: files.pickAudio, tell });
  const { addTrack, setTrackColour, renameTrack, moveTrack, setTrackSound, setGlideTime, duplicateTrack, deleteTrack } = tracks;
  const settings = useSettingActions({ bridge, whole, grid, edit, setWhole, tell });
  const { showSetting, toggleCycle, toggleMetronome, setOthersShown, setClipsShown, setSoundMenus, toolbarHidden } = settings;
  const paneSizes = usePaneSizes(whole, bridge, showSetting);
  const { soundWindow, master, sliders, sends, buses, setTrackSetting, tempo } = useMixWiring({ bridge, whole, playheadTick, showSetting, stepOrSay, editOrSay });
  const drawnWindow = useDrawnEffectWindow({ bridge, whole, effects: plugins.effects, showSetting });
  const { effectActions, masterEffects, moveEffect } = useEffectActions({ bridge, whole, plugins, stepOrSay, rescanPlugins, tell, openDrawn: drawnWindow.open });

  const proposedTracks = proposedTracksOf(whole);
  const proposalId = whole?.proposal?.id;
  useEffect(() => {
    const bringIntoView = firstNotShowing(proposedTracks, latest.current.shownTrack);
    if (bringIntoView !== null) setWantedTrack(bringIntoView);
  }, [proposalId]);

  useTheme(bridge);
  const tryColoursOn = useColourTheme(bridge);

  const changeView = useEditorAnswers({ bridge, latest, chooseTrack, requestView, setPicked, setWhole });

  const notesForWords = useMemo(
    () => notesForWordsOf(onScreenSelection, project?.tracks.find((track) => track.id === shownTrack), project?.lengthBars ?? 0),
    [onScreenSelection, project, shownTrack],
  );
  const barsInView = useMemo(() => barsInViewText(inView, whole?.ticksPerBar ?? null), [inView, whole]);

  latest.current.onScreen = { selected: onScreenSelection, showing: shownTrack, inView };

  const sayRepeatsPressed = useCallback((words: string) => tell(said(REPEATS_PRESSED, words)), [tell]);
  const notes = useNoteActions({ bridge, project, chosenNotes, selection, picked, setPicked, grid, latest, playheadNow, clipboard, selectionBeforeStep, stepsKeepingTheSelection, handStep, showOrSay, stepOrSay, edit, setDragEffect, tell });
  const { copy, editOnRoll, showDragEffect, auditionPad, setVelocities, setVelocitiesKeepingSelection } = notes;
  const swing = useSwing({ selection, grid, tone: whole?.tone ?? null, edit });
  const drumPattern = usePattern({ latest, shownTrack, onDrumTrack, playheadNow, stepOrSay, tell });
  const { lyricOf, openLyric, lyricDone, editLyric } = useLyricEditing({ project, chosenNotes, inView, latest, selectNotes, requestView, edit });
  const clips = useClipActions({ whole, shownTrack, selectedClip, latest, playheadNow, clipboard, handStep, showOrSay, editOrSay, selectClip, tell });
  const { renameClip, dropClip, copyClipToTrack, clipSendTargets, resizeClip, loopClip, fadeClip, crossfadeClip, setClipFades, drawClip } = clips;
  const { acceptProposal, rejectProposal, bringBack, hear, pickVariation, leaveOut, onlyBars } = useProposalActions({
    bridge,
    proposal,
    claudeBusy,
    stepAnUndoWouldUndo,
    show,
    setAcceptedProposals,
    setWhole,
    tell,
  });

  const bounces = useBounces({ bridge, savedFirst: files.savedFirst, withFile: fileWork.withFile, showChangeMadeElsewhere, tell });

  const teachSounds = useTeachSoundsWindow({ bridge, projectsOpened, showChangeMadeElsewhere, tell });
  const { takeRecorded } = teachSounds;

  useEffect(
    () =>
      bridge.onRecorded(({ project, leftOut, beatbox }) => {
        showChangeMadeElsewhere(project);
        tell(noticeAfterTheTake(leftOut, beatbox));
        takeRecorded(Boolean(beatbox));
      }),
    [bridge, showChangeMadeElsewhere, takeRecorded, tell],
  );
  const windows = useAppWindows({
    bridge,
    whole,
    othersUp: {
      creating,
      askingToLeave: leaving.asking !== null,
      askingToDiscard: discardAnswer !== null,
      askingToSaveFirst: files.saveFirstAnswer !== null,
      askingToIncludeSilent: exports.includeSilentAnswer !== null,
      deepDialogUp,
    },
    covered,
    teachSounds,
  });
  const { dialogIsUp } = windows;
  const trackHeads = useTrackMenus({
    bridge,
    whole,
    shownTrack,
    selectedTracks,
    latest,
    answers: windows.menusAnswer,
    actions: { addTrack, newBus: (trackIds) => buses.onNew([...trackIds]), duplicateTrack, deleteTrack, setTrackSetting },
    setWhole,
    tell,
  });
  const [pane, showPane] = useRightPane(projectsOpened);
  const strip = useStrip(bridge);
  const chooseStripEntry = (id: StripEntryId) => {
    if (dialogIsUp) return;
    if (isPane(id)) showPane(id);
    else if (id === "teachSounds") windows.openTeachSounds();
    else windows.openSettings();
  };
  const writeWith = useArrangementMenus({ bridge, whole, answers: windows.menusAnswer, chooseTrack, showSetting, saveLayoutAs: () => windows.setSavingLayout(true) });
  const versions = useKeptVersions({ savedFirst: files.savedFirst, openVersion: files.openVersion, claudeBusy, tell });
  useFileMenu(bridge, windows.menusAnswer, {
    new: files.openNewDialog,
    open: files.open,
    save: () => files.save(false),
    saveAs: () => files.save(true),
    keepVersion: versions.keepThisVersion,
    keptVersions: versions.showKeptVersions,
    exportToLogic: exports.exportToLogic,
    exportSongWav: exports.exportSongWav,
    importAudio: tracks.importAudio,
    setTheTone: tone.startByHand,
  }, files.revertTo);

  const mixing = whole?.arrangement === "mix";
  useEffect(() => {
    if (mixing) setPicked((current) => ("notes" in current ? NOTHING_SELECTED : current));
  }, [mixing]);

  const keyHandlers: KeyHandlers = {
    stopClaude: () => chat.current?.stop(),
    keepProposal: () => discardAnswer?.(false),
    cancelLeaving,
    closeNewDialog: () => files.setCreating(false),
    closeSettings: windows.closeSheets,
    cancelQuestion: () => {
      files.saveFirstAnswer?.(false);
      exports.includeSilentAnswer?.(false);
    },
    newProject: () => files.openNewDialog(),
    save: ({ saveAs }) => files.save(saveAs),
    open: () => files.open(),
    focusChat: () => chatInput.current?.focus(),
    dictate: () => {
      if (!chatInput.current) return;
      chatInput.current.focus();
      chat.current?.toggleDictation();
    },
    duplicate: () => notes.duplicate(),
    selectAll: () => {
      window.getSelection()?.removeAllRanges();
      selectNotes(noteRefsOf(project?.notes ?? []));
    },
    copy: () => void copy(),
    cut: () => {
      if (copy()) edit({ type: "deleteNotes", notes: selection });
    },
    paste: () => notes.paste(),
    copyClip: () => clips.copyClip(),
    pasteClip: () => clips.pasteClip(),
    acceptProposal: () => acceptProposal(),
    rejectProposal: () => rejectProposal(),
    moveNotes: ({ deltaTicks, deltaPitch }) => notes.moveSelection(deltaTicks, deltaPitch),
    setVelocities: ({ notes }) => setVelocities(notes),
    selectVariation: ({ index }) => pickVariation(null, index),
    quantise: ({ stepTicks }) => notes.editSelectionOrTrack((chosen) => ({ type: "quantiseNotes", notes: chosen, stepTicks })),
    snapEnds: ({ stepTicks }) => notes.editSelectionOrTrack((chosen) => ({ type: "snapNoteEnds", notes: chosen, stepTicks })),
    swing: () => swing.openSwing(),
    drumPattern: () => drumPattern.openPattern(),
    toggleSoundsInUse,
    editLyric: () => editLyric(),
    fit: () => fit(),
    hear: ({ side }) => hear(side),
    deleteNotes: () => edit({ type: "deleteNotes", notes: selection }),
    splitClip: () => clips.splitClip(),
    deleteClip: () => clips.deleteClip(),
    nudgeClip: ({ way }) => clips.nudgeClip(way),
    duplicateClip: () => clips.duplicateClip(),
    undo: () => show(handStep({ type: "undo" })),
    redo: () => {
      const kept = picked;
      const step = latest.current.whole?.redoStep ?? null;
      show(handStep({ type: "redo" }), (made) => {
        if (redidAStepKeepingTheSelection(step, made.project.doneSteps, stepsKeepingTheSelection.current)) setPicked(kept);
      });
    },
    clearSelection: () => {
      setPicked(NOTHING_SELECTED);
      sectionWork.letGo();
    },
    togglePencil,
    pencilOff: () => setPencil(false),
    togglePlayback: () => toggle(),
    goToStart,
    toggleCycle,
    loopSection: sectionWork.loopSelected,
    toggleMetronome,
    record: () => record(),
    stripEntry: ({ id }) => chooseStripEntry(id),
  };
  function keyTakenOnScreenNow(press: KeyPress, inThisWindow: boolean) {
    const { preventDefault, action } = keyOutcome(press, {
      askingToDiscard: discardAnswer !== null,
      leaving: leaving.asking !== null,
      savingToLeave: leaving.saving,
      creating,
      inASheet: aSheetIsUp(windows.up),
      dialogUp: dialogIsUp,
      menuOpen: inThisWindow && aMenuIsOpenOnPage(),
      opening,
      covered,
      selected: mixing ? 0 : selection.length,
      notesShown: mixing ? 0 : (project?.notes.length ?? 0),
      chosenNotes: mixing ? [] : chosenNotes,
      clipboard: mixing && clipboard.current.holds === "notes" ? "nothing" : clipboard.current.holds,
      proposal: proposal && { hearing: proposal.hearing, variations: proposal.variations.length, stillWriting: claudeBusy },
      onDrumTrack,
      grid,
      textSelectedOnPage: textIsSelectedOnPage(),
      pencil,
      clipSelected: selectedClip !== null,
      sectionSelected: sectionWork.selected !== null,
      recording: takeUnderway,
    });
    if (action) runKeyAction(keyHandlers, action);
    return preventDefault;
  }
  useKeysOnWhatIsShown(keyTakenOnScreenNow, bridge);

  const selectedNotes = whereDraggedTo(chosenNotes, dragEffect?.landedNotes);

  const toolbarActions: ToolbarActions = {
    toggle,
    record,
    toggleCycle,
    toggleMetronome,
    toggleCountIn: settings.toggleCountIn,
    pickRecordInput: settings.pickRecordInput,
    setKeySnap: settings.setKeySnap,
    toggleRecordSnap: settings.toggleRecordSnap,
    togglePencil,
    fit,
    setGrid: settings.setGrid,
    edit,
    setVelocities,
    setToolbarMenuAt: windows.setToolbarMenuAt,
    tempo,
    askWhy: (bars) => chat.current?.askWhy(bars),
    claudeAnswering: claudeBusy,
  };

  const swingBox = swing.shown && <SwingBox grid={grid} percent={swing.percent} tone={whole?.tone ?? null} onSwing={swing.swing} onToneSwing={tone.switchSwing} onClose={swing.closeSwing} />;
  const patternBox = drumPattern.shown && <PatternBox {...drumPattern.shown} onWrite={drumPattern.write} onClose={drumPattern.closePattern} />;
  const barsChoice = barsChoiceOf(whole);
  const proposalBar = proposalInRoll && proposal && (
    <ProposalBar open={proposal} stillWriting={claudeBusy} onAccept={acceptProposal} onReject={rejectProposal} onHear={hear} onPick={pickVariation} onOnlyBars={onlyBars} barsChoice={barsChoice} />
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
        sectionLane={sectionLane(wholeSongInPercent(whole.lengthTicks), 0, true)}
      />
      <PaneDivider {...paneSizes.divider("songMap")} />
    </>
  );
  return (
    <DialogsOverTheWindow count={countDeepDialog} questionAsked={aQuestionIsAsked(windows.up)}>
      <main inert={covered} style={{ display: "flex", flexDirection: "column", height: "100%" }}>
        <AppToolbar
          bridge={bridge}
          whole={whole}
          project={project}
          shownTrack={shownTrack}
          onDrumTrack={onDrumTrack}
          transport={transport}
          proposal={proposal}
          toolbarHidden={toolbarHidden}
          pencil={pencil}
          grid={grid}
          scales={scales}
          coreAnswers={coreAnswers}
          selection={selection}
          selectedNotes={selectedNotes}
          chosenNotes={chosenNotes}
          pads={pads}
          keyboards={keyboards}
          dialogIsUp={dialogIsUp}
          actions={toolbarActions}
        />
        <AppNotice
          shownNotice={shownNotice}
          notice={notice}
          pluginStopped={pluginStopped}
          dialogIsUp={dialogIsUp}
          onTeach={windows.teachOnTheTake}
          onShowInFinder={exports.showExportInFinder}
          onRestart={restartPlugin}
          onStressListAction={stressList.act}
          onDismiss={() => tell(emptied)}
        />
        {tone.card && (
          <div inert={dialogIsUp}>
            <ToneCardView key={tone.serial} card={tone.card} lens={tone.lens} saved={tone.saved} projectLens={whole?.lens ?? null} accepting={tone.accepting} onAccept={tone.accept} onDismiss={tone.dismiss} />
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
                buses={whole.buses}
                busLevels={busLevels}
                busActions={buses}
                sendActions={sends}
                master={master}
                masterEffects={masterEffects}
                onMoveEffect={moveEffect}
                onTrackSetting={setTrackSetting}
                onColour={setTrackColour}
                onWrite={writeWith}
                selected={selectedTracks}
                onPick={pickTrack}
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
              selected={selectedTracks}
              othersShown={whole.othersShown}
              clipsShown={whole.clipsShown}
              soundMenus={whole.soundMenus}
              trackHeads={trackHeads}
              restVolume={whole.restVolume}
              sounds={whole.sounds}
              plugins={plugins}
              proposed={proposedTracks}
              onPick={pickTrack}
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
              onExport={exports.exportTrack}
              onBounce={bounces.bounceTrack}
              onTrackSetting={setTrackSetting}
              onOthersShown={setOthersShown}
              onClipsShown={setClipsShown}
              onSoundMenus={setSoundMenus}
              master={master}
              masterEffects={masterEffects}
              sliders={sliders}
            />
          )}
          {!mixing && shown && whole && <PaneDivider {...paneSizes.divider("trackList")} />}
          {teachSounds.now && (
            <TeachSoundsWindow
              bridge={bridge}
              raised={teachSounds.now.raised}
              take={takeToShow(teachSounds.now, { recording: takeUnderway })}
              onTaught={teachSounds.taught}
              onNoTake={teachSounds.noTakeToShow}
              onClose={teachSounds.close}
            />
          )}
          {drawnWindow.shown && <DrawnEffectWindow {...drawnWindow.shown} playheadTick={playheadTick} sends={drawnWindow.sends} onClose={drawnWindow.close} />}
          {soundWindow.shown && <SoundSettingsWindow key={soundWindow.shown.track.id} {...soundWindow.shown} sends={soundWindow.sends} onGlide={setGlideTime} onClose={soundWindow.close} />}
          {!mixing && (
            <div className="roll-column" style={colourOfTheShownTrack(whole?.tracks, shown?.trackId)}>
              {proposalBar}
              {swingBox}
              {patternBox}
              {shown && whole?.clipsShown && songMap}
              {shown && (
                <PianoRoll
                  key={projectsOpened}
                  project={shown.onRoll}
                  behind={shown.behind}
                  marked={checks.marked}
                  stressMarks={checks.stressMarks}
                  onStressMark={checks.onStressMark}
                  live={liveNotes}
                  clips={shown.clips}
                  pads={shown.pads}
                  onlySoundsInUse={onlySoundsInUse}
                  onOnlySoundsInUse={toggleSoundsInUse}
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
                  clipGestures={{
                    onSelectClip: selectClip,
                    onRenameClip: renameClip,
                    onDropClip: dropClip,
                    tracksToSendTo: clipSendTargets,
                    onMoveClipToTrack: dropClip,
                    onCopyClipToTrack: copyClipToTrack,
                    onResizeClip: resizeClip,
                    onLoopClip: loopClip,
                    onFadeClip: fadeClip,
                    onCrossfadeClip: crossfadeClip,
                    onSetClipFades: setClipFades,
                    onRepeatsPressed: sayRepeatsPressed,
                    onDrawClip: drawClip,
                  }}
                  onSeek={seek}
                  playing={playing}
                  viewRequest={viewRequest}
                  onViewChange={setInView}
                  onPreview={showDragEffect}
                  lanesShown={lanesShown}
                  onLanesShown={setLanesShown}
                  velocityShown={velocityShown}
                  velocityAsYouDrag={velocityAsYouDrag}
                  onVelocityShown={flipVelocityShown}
                  onSetVelocities={setVelocitiesKeepingSelection}
                  lyricOf={lyricOf}
                  onOpenLyric={openLyric}
                  onLyricDone={lyricDone}
                  sectionLane={sectionLane}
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
            onSpent={addSessionSpent}
            musicUnsaved={project?.unsaved ?? false}
            onWaitingForFirstSave={setConversationWaitingForFirstSave}
            bridge={bridge}
            selected={onScreenSelection}
            showing={shownTrack}
            tracksSelected={selectedTrackNames}
            stripSaid={stripInContext(strip.arranged)}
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
            onLeaveOut={leaveOut}
            onOnlyBars={onlyBars}
            barsChoice={barsChoice}
            fromTheApp={{ pickAudio: files.pickAudioForClaude, exportTrack: exports.exportTrackForClaude, onFindings: checks.onFindings, stressSource: checks.stressSource, onStressChecked: checks.onStressChecked, projectNow: wholeNow, setTheTone: tone.forClaude }}
            onStressListChecked={stressList.checked}
            proposalInRoll={proposalInRoll}
            notesForWords={notesForWords}
            lens={whole?.lens ?? null}
            pane={pane}
            onPane={showPane}
            marks={{
              wordMarks: whole ?? NO_WORD_MARKS,
              onClear: checks.onClearMark,
              places: checks.placesShown,
              onClearPlace: checks.onClearPlace,
              onSplit: checks.onSplit,
              offered: checks.wordsToChoose,
              onWay: checks.onWay,
            }}
          />
          <SideStrip
            shown={onStrip(strip.arranged)}
            onCustomizeMenu={windows.setStripMenuAt}
            now={{ pane, teachSoundsOpen: teachSounds.now !== null, settingsOpen: windows.settingsRaised !== null }}
            spoken={{ lens: lensEntryName(whole?.lens ?? null) }}
            onEntry={chooseStripEntry}
          />
        </div>
        <KeptVersionsDialogs bridge={bridge} versions={versions} saved={files.saved} />
        <AppDialogs
          bridge={bridge}
          files={files}
          exports={exports}
          windows={windows}
          teachSounds={teachSounds}
          edits={edits}
          sessionSpent={sessionSpent}
          toolbarHidden={toolbarHidden}
          setToolbarHidden={settings.setToolbarHidden}
          onTryColoursOn={tryColoursOn}
          strip={strip}
        />
      </main>
      <OpeningScreen screen={openingScreen} />
      {leaving.asking && (
        <UnsavedChangesDialog
          name={leavePromptNames(openingScreen, files.projectName)}
          error={leaving.error}
          saving={leaving.saving}
          onSave={leavingNow.saveThenLeave}
          onDiscard={leavingNow.leaveWithoutSaving}
          onCancel={cancelLeaving}
        />
      )}
    </DialogsOverTheWindow>
  );
}
