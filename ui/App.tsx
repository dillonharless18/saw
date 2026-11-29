import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { BarsField } from "./BarsField";
import { messageOf } from "./errors";
import { NewProjectDialog } from "./NewProjectDialog";
import { KeyPicker } from "./KeyPicker";
import { TempoField } from "./TempoField";
import { TrackList } from "./TrackList";
import { appearedTrack, changedTracks, neighbourOf, showTrack } from "./tracks";
import { planView, type ViewChange, type ViewChanged } from "./viewChange";
import { VelocityField } from "./VelocityField";
import { UnsavedChangesDialog } from "./UnsavedChangesDialog";
import { ChatPanel, type AcceptedProposal, type ChatHandle } from "./chat/ChatPanel";
import { createClaudeProvider } from "./model/claudeProvider";
import type { ModelProvider } from "./model/provider";
import {
  copyOf,
  duplicateShift,
  louder,
  pasteAt,
  VELOCITY_STEP,
  type CopiedNote,
  type PlacedNote,
} from "./pianoRoll/editing";
import { noteText, spanText } from "./pianoRoll/noteText";
import { NO_VIEW_REQUEST, PianoRoll, type DragEffect, type ViewRequest } from "./pianoRoll/PianoRoll";
import type { View } from "./pianoRoll/view";
import {
  noteKey,
  noteKeys,
  type EditCommand,
  type FileMenuItem,
  type ScaleInfo,
  type Sound,
  type SoundView,
  type TrackSetting,
  type EditResult,
  type Hearing,
  type NamedProject,
  type NoteRef,
  type ProjectView,
  type Bridge,
} from "./bridge";

/** Grid steps in ticks (PPQ 960). */
const GRID_OPTIONS = [
  { label: "1/4", ticks: 960 },
  { label: "1/8", ticks: 480 },
  { label: "1/16", ticks: 240 },
  { label: "1/32", ticks: 120 },
];
const DEFAULT_GRID = 240;
/** What a Grid step is called: its entry in the menu, or its ticks for one the menu has not got. */
const gridLabel = (ticks: number) => GRID_OPTIONS.find((option) => option.ticks === ticks)?.label ?? `${ticks} ticks`;

const OCTAVE = 12;
/** How the notice begins when a duplicate, or a paste, could not be made. */
const NOT_DUPLICATED = "Could not duplicate";
const NOT_PASTED = "Could not paste";
/** No notes selected. */
const NO_NOTES: NoteRef[] = [];
/** The tracks an open proposal changes, when none is open. */
const NO_TRACKS: number[] = [];
/** The sounds, before the project has said what they are. */
const NO_SOUNDS: SoundView[] = [];
/** How the notice begins when a track could not be added. */
const TRACK_NOT_ADDED = "Could not add a track";
/** How the notice begins when a track could not be renamed, or deleted. */
const TRACK_NOT_RENAMED = "Could not rename the track";
const TRACK_NOT_DELETED = "Could not delete the track";
const TRACK_NOT_DUPLICATED = "Could not duplicate the track";
/** How the notice begins when a track's sound could not be changed. */
const SOUND_NOT_CHANGED = "Could not change the sound";
/** How the notice begins when a track's mute, solo, volume or one of its switches could not be changed. */
const TRACK_NOT_CHANGED = "Could not change the track";
/** How the notice begins once a track has been deleted. */
const TRACK_DELETED = "Deleted ";
/** Said when New or Open is asked for while Claude is answering: its tool calls would land on the other project. */
const CLAUDE_IS_ANSWERING =
  "Claude is answering. Stop it (⌘.) or wait for it to finish before starting or opening a project.";
const ADD_REFUSALS = [NOT_DUPLICATED, NOT_PASTED];

/** Whether text is selected on the page (part of a chat message, say), which ⌘C should then copy. */
function textIsSelected(): boolean {
  const selected = window.getSelection();
  return selected !== null && !selected.isCollapsed;
}

/**
 * How far an arrow key moves the selected notes: Up and Down a semitone, which on a drum track is the next pad (an
 * octave with Shift), Left and Right one grid step. Null for any other key.
 */
function arrowMove(key: string, shift: boolean, gridTicks: number): { deltaTicks: number; deltaPitch: number } | null {
  const pitchStep = shift ? OCTAVE : 1;
  if (key === "ArrowUp") return { deltaTicks: 0, deltaPitch: pitchStep };
  if (key === "ArrowDown") return { deltaTicks: 0, deltaPitch: -pitchStep };
  // Shift sideways is not a move.
  if (shift) return null;
  if (key === "ArrowRight") return { deltaTicks: gridTicks, deltaPitch: 0 };
  if (key === "ArrowLeft") return { deltaTicks: -gridTicks, deltaPitch: 0 };
  return null;
}

/** Elements where Space must keep its normal typing meaning. */
function isTextEntry(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target.isContentEditable) return true;
  if (target instanceof HTMLTextAreaElement) return true;
  if (target instanceof HTMLInputElement) {
    return !["button", "checkbox", "radio", "range", "submit", "reset"].includes(target.type);
  }
  return false;
}

/** Elements that act on Enter themselves. */
function isControl(target: EventTarget | null): boolean {
  return target instanceof Element && target.closest("button, select, a, input, summary") !== null;
}

export interface AppProps {
  bridge: Bridge;
  /** The model behind the chat panel; Claude unless a test says otherwise. */
  createProvider?: (apiKey: string) => ModelProvider;
}

/** What a project is called until it has been saved. */
const UNTITLED = "Untitled";

/** No steps in effect: before the project has loaded. */
const NO_STEPS: readonly number[] = [];

const claudeProvider = (apiKey: string) => createClaudeProvider({ apiKey });

export default function App({ bridge, createProvider = claudeProvider }: AppProps) {
  const chatInput = useRef<HTMLTextAreaElement | HTMLInputElement>(null);
  const chat = useRef<ChatHandle>(null);
  const [playing, setPlaying] = useState(false);
  // The project as the core holds it: every track.
  const [whole, setWhole] = useState<ProjectView | null>(null);
  // The track the user (or a change that had to be seen) asked to show; the first, until then.
  const [wantedTrack, setWantedTrack] = useState<number | null>(null);
  const shown = useMemo(() => (whole ? showTrack(whole, wantedTrack) : null), [whole, wantedTrack]);
  // Whether the showing track is a drum track: its notes are hits on pads, not pitches.
  const onDrumTrack = shown?.pads != null;
  // The project as everything that edits sees it: the showing track's notes only, so none of it
  // need know there are other tracks.
  const project = shown?.project ?? null;
  // The whole project and the showing track as they stand, for work that finishes later.
  const latest = useRef({ whole, shownTrack: shown?.trackId ?? null });
  latest.current = { whole, shownTrack: shown?.trackId ?? null };
  const [playheadTick, setPlayheadTick] = useState(0);
  // The selected notes. Lives here, not in the piano roll, so other features
  // (chat scoping) can read it.
  // What was picked may have been another track's: only notes of the track showing count as
  // selected, so nothing can be done to notes that are out of sight.
  const [picked, setSelection] = useState<NoteRef[]>([]);
  const selection = useMemo(
    () => {
      if (!project) return NO_NOTES;
      const there = noteKeys(project.notes);
      return picked.filter((s) => there.has(noteKey(s)));
    },
    [picked, project],
  );
  // The selected notes themselves, as the project holds them.
  const chosenNotes = useMemo(
    () => {
      const chosen = noteKeys(selection);
      return (project?.notes ?? []).filter((note) => chosen.has(noteKey(note)));
    },
    [project, selection],
  );
  const [grid, setGrid] = useState(DEFAULT_GRID);
  // The scales a project can be in, from the core, for the Scale menu.
  const [scales, setScales] = useState<ScaleInfo[]>([]);
  // Counts the core's answers to edits, accepted or refused, so fields showing
  // a value the core owns know to show the real one again.
  const [answers, setAnswers] = useState(0);
  // Counts presses of Fit; the piano roll shows the whole project again when it changes.
  const [viewRequest, setViewRequest] = useState<ViewRequest>(NO_VIEW_REQUEST);
  // The bars the roll has in view, as it last said: what Claude is told the user is looking at.
  const [inView, setInView] = useState<View | null>(null);
  const fit = useCallback(() => setViewRequest((last) => ({ serial: last.serial + 1, show: "all" })), []);
  // What a move or resize being dragged would do, so the readout can show it before release.
  const [dragEffect, setDragEffect] = useState<DragEffect | null>(null);
  // The proposals that were accepted, so their chat cards can say so.
  const [acceptedProposals, setAcceptedProposals] = useState<AcceptedProposal[]>([]);
  // Whether the New project dialog is up, and why its last attempt failed.
  const [creating, setCreating] = useState(false);
  const [createError, setCreateError] = useState<string | null>(null);
  // Counts the projects opened. The roll and the chat belong to one project
  // (the view, the conversation, its cards), so they start again with each.
  const [projectNumber, setProjectNumber] = useState(0);
  // New and Open do not happen while Claude is answering: its tool calls would land on the other project.
  const [claudeBusy, setClaudeBusy] = useState(false);
  // Whether the core has been asked for a new project and has not answered yet.
  const [opening, setOpening] = useState(false);
  const [conversationWaitingForFirstSave, setConversationWaitingForFirstSave] = useState(false);
  const blocked = opening
    ? "Opening…"
    : claudeBusy
      ? "Claude is still answering. Wait for it to finish before starting a new project."
      : null;

  // What was selected before each step that added copies, by the step's id, to select again if it is undone.
  const selectedBefore = useRef(new Map<number, NoteRef[]>());
  // The step an undo would undo, as of the project on screen.
  const latestStep = useRef<number | undefined>(undefined);
  latestStep.current = project?.doneSteps.at(-1);

  /** Show `opened` in place of the open project, with nothing carried over from the old one. */
  const startOn = useCallback((opened: ProjectView) => {
    setWhole(opened);
    setWantedTrack(null);
    setSelection([]);
    setPlayheadTick(0);
    setPlaying(false);
    setAcceptedProposals([]);
    setDragEffect(null);
    setConversationWaitingForFirstSave(false);
    setAnswers((count) => count + 1);
    setProjectNumber((count) => count + 1);
    // A stretch that was asked for was of the project before: this one opens showing all of itself.
    setViewRequest(NO_VIEW_REQUEST);
    setInView(null);
    // Its undo steps are numbered afresh.
    selectedBefore.current.clear();
  }, []);

  // The name the project is saved under, or null if it never was.
  const [savedAs, setSavedAs] = useState<string | null>(null);
  const projectName = savedAs ?? UNTITLED;
  // Why the last save or open failed, or why the last project was not reopened; shown under the header.
  const [notice, setNotice] = useState<string | null>(null);
  const unsaved = (project?.unsaved ?? false) || conversationWaitingForFirstSave;
  // The window's title: the project's name, marked the way macOS marks unsaved documents.
  // It is the only place the name and the unsaved state are shown; the page's own title follows it.
  useEffect(() => {
    const title = unsaved ? `${projectName} — Edited` : projectName;
    document.title = title;
    bridge.setWindowTitle(title).catch(() => {});
  }, [bridge, projectName, unsaved]);

  // What was asked for that would leave the open project, while the user is
  // asked about its unsaved changes; and why saving from that prompt failed.
  const [leaving, setLeaving] = useState<{ then: () => void } | null>(null);
  const [leaveError, setLeaveError] = useState<string | null>(null);
  // Whether the prompt's Save is being carried out: until it is, the prompt cannot be answered again.
  const [savingToLeave, setSavingToLeave] = useState(false);
  /** Do `then`, which leaves the open project: at once, or after asking if it has unsaved changes. */
  const leave = useCallback(
    (then: () => void) => {
      if (!unsaved) return then();
      setLeaveError(null);
      // Asked once: a second request while the prompt is up changes nothing.
      setLeaving((already) => already ?? { then });
    },
    [unsaved],
  );

  /** Ask the core, from the New dialog, for a project to put in place of the open one. */
  const projectWorkUnderWay = useRef(false);
  const replaceProject = useCallback((open: () => Promise<ProjectView>) => {
    // Two presses can arrive before the first has shown as "opening".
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

  /**
   * Run a save or an open: one at a time, since each may put up a panel, and
   * any failure is said in the notice line under the header.
   */
  const withFile = useCallback((work: () => Promise<void>) => {
    if (projectWorkUnderWay.current) return;
    projectWorkUnderWay.current = true;
    work()
      .catch((error) => setNotice(messageOf(error)))
      .finally(() => {
        projectWorkUnderWay.current = false;
      });
  }, []);

  /** Say why New or Open did not happen, unless something else is being said: that was there first and matters more. */
  const sayClaudeIsAnswering = useCallback(() => setNotice((now) => now ?? CLAUDE_IS_ANSWERING), []);

  /** The project was saved: show that, and write the conversation where the project went. */
  const showSaved = useCallback(async (saved: NamedProject) => {
    setSavedAs(saved.name);
    setWhole(saved.project);
    setNotice(null);
    return (await chat.current?.save()) ?? null;
  }, []);

  /** Save the project where it lives; the first time, or with `saveAs`, where the user says. */
  const save = useCallback(
    (saveAs: boolean) =>
      withFile(async () => {
        const saved = await bridge.saveProject(saveAs);
        // Null: the user cancelled the panel.
        if (saved === null) return;
        await showSaved(saved);
      }),
    [bridge, showSaved, withFile],
  );

  /** Open a saved project the user picks, in place of the open one. Not while Claude is answering (as New). */
  const open = useCallback(() => {
    if (claudeBusy) return sayClaudeIsAnswering();
    leave(() =>
      withFile(async () => {
        const opened = await bridge.openProject();
        if (opened === null) return;
        startOn(opened.project);
        setSavedAs(opened.name);
        setNotice(null);
      }),
    );
  }, [bridge, claudeBusy, leave, startOn, withFile]);

  /** Put up the New project dialog. Not while Claude is answering: its tool calls would land on the new project. */
  const openNewDialog = useCallback(() => {
    // Not over a save or an open under way: its file panel may still be up.
    if (projectWorkUnderWay.current) return;
    if (claudeBusy) return sayClaudeIsAnswering();
    leave(() => {
      setCreateError(null);
      setCreating(true);
    });
  }, [claudeBusy, leave]);

  // Once Claude has finished, being told to wait for it no longer holds.
  useEffect(() => {
    if (!claudeBusy) setNotice((now) => (now === CLAUDE_IS_ANSWERING ? null : now));
  }, [claudeBusy]);

  // The File menu in the menu bar: each item does what its shortcut does, and
  // like the shortcuts nothing while a dialog has the app.
  const chooseFromFileMenu = useRef((_item: FileMenuItem) => {});
  chooseFromFileMenu.current = (item) => {
    if (leaving || creating) return;
    if (item === "new") openNewDialog();
    else if (item === "open") open();
    else if (item === "save") save(false);
    else if (item === "saveAs") save(true);
  };
  useEffect(() => bridge.onFileMenu((item) => chooseFromFileMenu.current(item)), [bridge]);

  // The app was asked to quit (window closed, Quit chosen) and the core has
  // unsaved changes. Always asked, whatever this side believes: the core
  // knows, and an edit's answer may not have been drawn yet. It takes the
  // place of a prompt already up for something lesser (New, Open).
  useEffect(
    () =>
      bridge.onQuitRequested(() => {
        setLeaveError(null);
        setLeaving({ then: () => void bridge.quit() });
      }),
    [bridge],
  );

  /** The prompt's Save: save, and only if that leaves nothing unsaved, go ahead. */
  const saveThenLeave = useCallback(async () => {
    if (!leaving) return;
    if (projectWorkUnderWay.current) {
      setLeaveError("Another save or open has not finished yet. Try again in a moment.");
      return;
    }
    projectWorkUnderWay.current = true;
    setLeaveError(null);
    setSavingToLeave(true);
    let saved;
    try {
      saved = await bridge.saveProject(false);
    } catch (error) {
      setLeaveError(messageOf(error));
      return;
    } finally {
      projectWorkUnderWay.current = false;
      setSavingToLeave(false);
    }
    // The save panel was cancelled: still here, still asking.
    if (saved === null) return;
    // The conversation is written too before this project is left.
    const whyConversationNotWritten = await showSaved(saved);
    if (whyConversationNotWritten !== null) {
      setLeaveError(whyConversationNotWritten);
      return;
    }
    // Edited while the save was being written: there is something to lose again.
    if (saved.project.unsaved) return;
    setLeaving(null);
    leaving.then();
  }, [bridge, leaving, showSaved]);

  const leaveWithoutSaving = useCallback(() => {
    if (!leaving) return;
    setLeaving(null);
    leaving.then();
  }, [leaving]);

  const proposal = project?.proposal ?? null;

  /** Move the playhead: playback carries on, or will start, from there. */
  const seek = useCallback(
    (tick: number) => {
      // Show it at once; the engine's own reports follow.
      setPlayheadTick(tick);
      bridge.seek(tick).catch((error) => console.error("could not move the playhead:", error));
    },
    [bridge],
  );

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

  useEffect(() => bridge.onTransport((transport) => setPlaying(transport.playing)), [bridge]);

  const toggle = useCallback(() => {
    bridge.toggle().catch((error) => console.error("could not start or stop playback:", error));
  }, [bridge]);

  /**
   * Redraw from the project the core returns after an edit, an undo or a
   * redo. `after` then runs with what came back, if the change worked.
   */
  const show = useCallback((result: Promise<EditResult>, after?: (made: EditResult) => void) => {
    result
      .finally(() => setAnswers((count) => count + 1))
      .then((made) => {
        const { project, notes } = made;
        setWhole(project);
        const there = noteKeys(project.notes);
        const exists = (s: NoteRef) => there.has(noteKey(s));
        // A change that left the showing track's notes alone and touched another's (an undo, most
        // often) is shown, not made out of sight.
        const { whole: was, shownTrack } = latest.current;
        // Whether this change took back the latest step: an undo, by the keyboard or from a card in the chat.
        const undone = latestStep.current !== undefined && !project.doneSteps.includes(latestStep.current);
        if (was) {
          // Among the tracks there are now: one that was deleted has nothing left to show.
          const touched = changedTracks(was, project).filter((id) => project.tracks.some((t) => t.id === id));
          if (touched.length > 0 && (shownTrack === null || !touched.includes(shownTrack))) setWantedTrack(touched[0]);
          // The showing track has gone: the one beside it is shown. The one after it if it was deleted (or
          // its delete redone); the one before it if the step that made it was undone, so that a copy
          // gives way to the track it was copied from, and a new track to the one that was last.
          const beside = neighbourOf(was, project, shownTrack, undone ? "before" : "after");
          if (beside !== null) setWantedTrack(beside);
          // A track that was not there before (a delete undone, an add redone) is shown: it is what changed.
          const appeared = appearedTrack(was, project);
          if (appeared !== null) setWantedTrack(appeared);
        }
        // What was said of a deleted track holds until the next change.
        setNotice((now) => (now?.startsWith(TRACK_DELETED) ? null : now));
        // Copies just undone are gone, so what was selected before they were made is selected again.
        const before = undone ? selectedBefore.current.get(latestStep.current as number) : undefined;
        if (before) setSelection(before.filter(exists));
        // Select what the change created, brought back or changed; otherwise keep whatever survived it.
        else setSelection((current) => (notes.length > 0 ? notes : current.filter(exists)));
        // Last, what the caller does with a change that worked: it has the final say on what shows.
        after?.(made);
      })
      .catch((error) => {
        console.error("edit rejected:", error);
        // A refused edit can still have changed things in the core (it rejects
        // an open proposal first), so look again rather than assume nothing did.
        bridge.getProject().then(setWhole);
      });
  }, [bridge]);

  /** Show this track in the editor. What was selected was the other track's, so it is let go. */
  const chooseTrack = useCallback((trackId: number) => {
    // The track already showing keeps its selection: nothing is being left.
    if (trackId === latest.current.shownTrack) return;
    setWantedTrack(trackId);
    setSelection([]);
  }, []);

  /**
   * Show an edit's result, and say so if the core refused it: the notice
   * then begins with `refused` ("Could not …") and gives the core's reason.
   * Once the edit works, an earlier refusal that began with any of `settles`
   * (just `refused`, unless said otherwise) no longer stands; a notice about
   * anything else does. `then` runs with the result when it worked.
   */
  const showOrSay = useCallback(
    (result: Promise<EditResult>, refused: string, then: (made: EditResult) => void, settles: string[] = [refused]) => {
      show(result, (made) => {
        setNotice((now) => (now && settles.some((refusal) => now.startsWith(refusal)) ? null : now));
        then(made);
      });
      // Whether it worked, for a caller that has something to put right if it did not.
      return result.then(
        () => true,
        (error) => {
          setNotice(`${refused}: ${messageOf(error)}`);
          return false;
        },
      );
    },
    [show],
  );

  /** Add a track, as one undo step, and show it. */
  const addTrack = useCallback(
    (sound: Sound) => {
      showOrSay(bridge.addTrack(sound), TRACK_NOT_ADDED, (added) => {
        const track = added.project.tracks.at(-1);
        if (track) chooseTrack(track.id);
      });
    },
    [bridge, showOrSay, chooseTrack],
  );

  /** Call a track `name`, as one undo step. The core says if it cannot be called that; resolves to whether it could. */
  const renameTrack = useCallback(
    (trackId: number, name: string) =>
      showOrSay(bridge.applyCommand({ type: "renameTrack", trackId, name }), TRACK_NOT_RENAMED, () => {}),
    [bridge, showOrSay],
  );

  /** Play a track's notes with `sound`, as one undo step. The core says if it cannot be changed. */
  const setTrackSound = useCallback(
    (trackId: number, sound: Sound) => {
      showOrSay(bridge.applyCommand({ type: "setTrackSound", trackId, sound }), SOUND_NOT_CHANGED, () => {});
    },
    [bridge, showOrSay],
  );

  /**
   * Copy a track, notes and all, as one undo step. The copy sits straight
   * after it and is the one shown, and undoing shows the original again:
   * both are settled where any track comes or goes (see `show`).
   */
  const duplicateTrack = useCallback(
    (trackId: number) => {
      showOrSay(bridge.duplicateTrack(trackId), TRACK_NOT_DUPLICATED, () => {});
    },
    [bridge, showOrSay],
  );

  /**
   * Take a track away with its notes, as one undo step, and say that it can
   * be brought back: there was no asking first. (Which track shows in its
   * place is settled wherever a track goes, a redo included: see `show`.)
   */
  const deleteTrack = useCallback(
    (trackId: number) => {
      const name = latest.current.whole?.tracks.find((track) => track.id === trackId)?.name ?? "the track";
      showOrSay(bridge.applyCommand({ type: "removeTrack", trackId }), TRACK_NOT_DELETED, () =>
        setNotice(`${TRACK_DELETED}\u201c${name}\u201d. \u2318Z brings it back.`),
      );
    },
    [bridge, showOrSay],
  );

  /**
   * Show the project a setting left: one of those that are saved with the
   * project but are not undo steps (a track's mute, solo and volume, and the
   * switches for other tracks' notes), so nothing is selected or followed.
   */
  const showSetting = useCallback((result: Promise<ProjectView>): Promise<void> => {
    return result
      .then((project) => {
        setWhole(project);
        setNotice((now) => (now?.startsWith(TRACK_NOT_CHANGED) ? null : now));
      })
      .catch((error) => setNotice(`${TRACK_NOT_CHANGED}: ${messageOf(error)}`));
  }, []);

  // The volumes being sent to the core, by track: the latest one asked for, and when the core will have it.
  const volumesOnTheirWay = useRef(new Map<number, { latest: number; caughtUp: Promise<void> }>());

  /**
   * Give a track a volume, one call to the core at a time: a fader being
   * dragged asks far faster than the core answers, so while one volume is
   * with the core only the latest of those asked for since is kept, and it
   * is sent when the answer comes. Settles once the core has the latest.
   */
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

  // A new proposal that changes none of the track showing brings one it does change into view: it is there
  // to be looked at. (One over several tracks leaves the editor where it is if that is one of them.) Only
  // when it is new: a track it gains later, or another of its variations chosen, does not move the editor.
  const proposedTracks = whole?.proposal?.parts.map((part) => part.trackId) ?? NO_TRACKS;
  const proposalId = whole?.proposal?.id;
  useEffect(() => {
    const showing = latest.current.shownTrack;
    if (proposedTracks.length > 0 && (showing === null || !proposedTracks.includes(showing))) setWantedTrack(proposedTracks[0]);
    // The tracks are those the proposal had as it arrived: read here, and deliberately not followed after.
  }, [proposalId]);

  /**
   * Change the view as Claude asks (see `planView`): which track shows, the
   * Grid, the bars in view, the selection, and the switches for other
   * tracks' notes. What cannot be done is refused before anything is
   * changed, in words for Claude; the switches, which the core could still
   * refuse, are set first, so that a refusal there leaves the rest alone.
   */
  const changeView = useCallback(
    async (change: ViewChange): Promise<ViewChanged> => {
      const { whole: now, shownTrack } = latest.current;
      if (!now) throw new Error("nothing was changed: no project is open");
      const plan = planView(change, now, shownTrack, gridLabel);
      // Straight to the core, not by way of the notice the user's own switches use: a refusal is for Claude to hear.
      const settings = [
        ...(plan.othersShown === null ? [] : [() => bridge.setOthersShown(plan.othersShown as boolean)]),
        ...plan.settings.map(({ trackId, setting }) => () => bridge.setTrackSetting(trackId, setting)),
      ];
      for (const set of settings) {
        try {
          setWhole(await set());
        } catch (error) {
          throw new Error(`nothing more was changed: ${messageOf(error)}`);
        }
      }
      // The track before the selection: showing another lets the selection go, and what is to be selected is the new track's.
      if (plan.showTrack !== null) chooseTrack(plan.showTrack);
      if (plan.gridTicks !== null) setGrid(plan.gridTicks);
      const range = plan.range;
      if (range !== null) setViewRequest((last) => ({ serial: last.serial + 1, show: range }));
      if (plan.selection !== null) setSelection(plan.selection);
      return { done: plan.done, selection: plan.selection };
    },
    [bridge, chooseTrack],
  );

  // The same in bars, as Claude is told it.
  const barsInView = useMemo(() => {
    if (!inView || !whole) return null;
    const first = Math.floor(inView.startTick / whole.ticksPerBar) + 1;
    const last = Math.max(first, Math.ceil(inView.endTick / whole.ticksPerBar));
    return first === last ? `bar ${first}` : `bars ${first} to ${last}`;
  }, [inView, whole]);

  /** Undo exactly one step (a settings change Claude made), if nothing has been done since. */
  const undoStep = useCallback((step: number) => show(bridge.undoStep(step)), [bridge, show]);

  /**
   * Add `notes` as one undo step, or none of them: one that would start
   * beyond the end of the project stops them all, and `refused` ("Could not
   * …") then begins the notice saying why. They come back selected; undoing
   * the step selects what is selected now.
   */
  const addAsOneEdit = useCallback(
    (notes: PlacedNote[], refused: string) => {
      if (!project || project.trackId === null) return;
      const { trackId, lengthTicks } = project;
      // All or none: a phrase is not half made.
      if (notes.some((note) => note.startTick >= lengthTicks)) {
        setNotice(`${refused}: a note would start beyond the end of the project. Make the project longer first.`);
        return;
      }
      const result = bridge.applyCommands(notes.map((note) => ({ type: "addNote", trackId, ...note })));
      const remember = (made: EditResult) => {
        const step = made.project.doneSteps.at(-1);
        if (step !== undefined) selectedBefore.current.set(step, selection);
      };
      // A duplicate that works settles a refused paste too, and the other way round.
      showOrSay(result, refused, remember, ADD_REFUSALS);
    },
    [bridge, project, selection, showOrSay],
  );

  /**
   * Copy the selected notes straight after themselves, as one undo step; the
   * copies come back selected, so doing it again repeats the phrase.
   */
  const duplicate = useCallback(() => {
    const originals = chosenNotes;
    if (originals.length === 0) return;
    const shift = duplicateShift(originals, grid);
    addAsOneEdit(
      originals.map(({ pitch, startTick, durationTicks, velocity }) => ({
        pitch,
        startTick: startTick + shift,
        durationTicks,
        velocity,
      })),
      NOT_DUPLICATED,
    );
  }, [chosenNotes, grid, addAsOneEdit]);

  // The notes last copied or cut. Held here, not on the system clipboard, and
  // not reset with the project: they can be carried into another one.
  const copied = useRef<CopiedNote[]>([]);
  // Where the playhead is, for the key handler, which must not be set up again on every tick of it.
  const playhead = useRef(playheadTick);
  playhead.current = playheadTick;

  /** Keep the selected notes for pasting. Returns whether there were any. */
  const copy = useCallback(() => {
    if (chosenNotes.length === 0) return false;
    copied.current = copyOf(chosenNotes, grid);
    return true;
  }, [chosenNotes, grid]);

  /** Put the copied notes at the grid step the playhead is in, as one undo step; they come back selected. */
  const paste = useCallback(
    () => addAsOneEdit(pasteAt(copied.current, playhead.current, grid), NOT_PASTED),
    [addAsOneEdit, grid],
  );

  /** Send an edit to the core. */
  const edit = useCallback((command: EditCommand) => show(bridge.applyCommand(command)), [bridge, show]);
  /** Play a pad of the kit by itself. Nothing rides on it, so a failure is only logged. */
  const auditionPad = useCallback((pitch: number) => void bridge.auditionPad(pitch).catch(console.error), [bridge]);

  /**
   * Give each of these notes the velocity beside it, as one undo step. The
   * one way a velocity changes, whichever notes are meant and whatever asked
   * (the field and the keys, for the selected notes).
   */
  const setVelocities = useCallback(
    (notes: readonly (NoteRef & { velocity: number })[]) =>
      edit({ type: "setVelocities", notes: notes.map(({ clipId, noteId, velocity }) => ({ clipId, noteId, velocity })) }),
    [edit],
  );

  /** Apply the open proposal: one undo step, and its notes come back selected. */
  const acceptProposal = useCallback(() => {
    if (!proposal) return;
    const { id } = proposal;
    const result = bridge.acceptProposal(id);
    // Only a proposal the core really applied is marked accepted, as the
    // variation the core says it applied.
    result
      .then(({ accepted, variation, notes }) => {
        if (accepted) setAcceptedProposals((all) => [...all, { id, variation, added: notes.length }]);
      })
      .catch(() => {});
    show(result);
  }, [bridge, proposal, show]);

  /** Drop the open proposal; the music is untouched. */
  const rejectProposal = useCallback(() => {
    if (!proposal) return;
    bridge
      .rejectProposal()
      .then(setWhole)
      .catch((error) => console.error("reject failed:", error));
  }, [bridge, proposal]);

  /** Play the original or the open proposal (A/B). Changes nothing else. */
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

  /** Show, play and line up for accepting another variation of the open proposal. */
  const selectVariation = useCallback(
    (index: number) => {
      if (!proposal || index >= proposal.variations.length) return;
      // Picking the one already shown still matters while the original plays: it switches back to the proposal.
      if (index === proposal.selected && proposal.hearing === "proposal") return;
      bridge
        .selectVariation(proposal.id, index)
        .then(setWhole)
        .catch((error) => console.error("could not switch variation:", error));
    },
    [bridge, proposal],
  );

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      // ⌘. stops Claude's reply from anywhere (a dialog being up included), as it cancels things elsewhere on a Mac.
      if (event.metaKey && event.key === ".") {
        event.preventDefault();
        chat.current?.stop();
        return;
      }
      // The unsaved-changes prompt has the keyboard while it is up; Escape cancels it.
      if (leaving) {
        if (event.key === "Escape" && !savingToLeave) setLeaving(null);
        return;
      }
      // The New project dialog has the keyboard while it is up; Escape closes it.
      if (creating) {
        // Not while the core is opening one: the project is about to change whatever the dialog does.
        if (event.key === "Escape" && !opening) setCreating(false);
        return;
      }
      if (event.metaKey && !event.shiftKey && event.key.toLowerCase() === "n") {
        event.preventDefault();
        if (!event.repeat) openNewDialog();
        return;
      }
      // ⌘S saves, ⇧⌘S saves under a new name and ⌘O opens, from anywhere.
      if (event.metaKey && event.key.toLowerCase() === "s") {
        event.preventDefault();
        if (!event.repeat) save(event.shiftKey);
        return;
      }
      if (event.metaKey && !event.shiftKey && event.key.toLowerCase() === "o") {
        event.preventDefault();
        if (!event.repeat) open();
        return;
      }
      // ⌘K reaches the chat box from anywhere; / only when not typing.
      const toChat =
        (event.metaKey && event.key.toLowerCase() === "k") ||
        (event.key === "/" && !event.metaKey && !event.ctrlKey && !event.altKey && !isTextEntry(event.target));
      if (toChat) {
        event.preventDefault();
        chatInput.current?.focus();
        return;
      }
      if (isTextEntry(event.target)) return;
      // ⌘D duplicates the selection. Outside a text field the key is kept from
      // the browser even when there is nothing to copy.
      if (event.metaKey && !event.shiftKey && !event.altKey && !event.ctrlKey && event.key.toLowerCase() === "d") {
        event.preventDefault();
        if (!event.repeat) duplicate();
        return;
      }
      // The letter pressed with ⌘ alone, if one was.
      const command = event.metaKey && !event.shiftKey && !event.altKey && !event.ctrlKey ? event.key.toLowerCase() : "";
      // ⌘A selects every note. Kept from the page even with none, where it would select all the
      // text in the window; and text already selected there is let go, so ⌘C then copies the notes.
      if (command === "a") {
        event.preventDefault();
        window.getSelection()?.removeAllRanges();
        setSelection((project?.notes ?? []).map(({ clipId, noteId }) => ({ clipId, noteId })));
        return;
      }
      // ⌘C copies the selected notes, ⌘X cuts them and ⌘V pastes at the playhead.
      if (command === "c" || command === "x") {
        // With no notes selected, or with text selected on the page, the key is the browser's.
        if (selection.length === 0 || textIsSelected()) return;
        event.preventDefault();
        if (event.repeat || !copy()) return;
        if (command === "x") edit({ type: "deleteNotes", notes: selection });
        return;
      }
      if (command === "v") {
        if (copied.current.length === 0) return;
        event.preventDefault();
        if (!event.repeat) paste();
        return;
      }
      // An open proposal is answered first: Enter accepts it, Escape rejects it.
      // Enter on a focused control (a button, the grid menu) keeps its own meaning.
      if (proposal && event.key === "Enter" && !event.repeat && !isControl(event.target)) {
        event.preventDefault();
        acceptProposal();
        return;
      }
      if (proposal && event.key === "Escape") {
        event.preventDefault();
        rejectProposal();
        return;
      }
      // Letters and digits typed at a menu (the Grid choice) are for the menu.
      // A menu, or a slider: a control that takes letters or the arrow keys for itself.
      const onKeyedControl =
        event.target instanceof HTMLSelectElement ||
        (event.target instanceof HTMLElement && event.target.getAttribute("role") === "slider");
      const plain = !event.metaKey && !event.ctrlKey && !event.altKey && !onKeyedControl;
      // Arrows move the selected notes, once for every repeat of a held key. The core
      // refuses a move that would take any of them out of range, and then none move.
      // Not while a proposal is open: any edit discards it, and a stray arrow should not.
      const movable = plain && selection.length > 0 && !proposal;
      const move = movable ? arrowMove(event.key, event.shiftKey, grid) : null;
      if (move) {
        event.preventDefault();
        // On a drum track Up and Down go to the next pad. With Shift they would go an octave, which is never a pad, so it is not asked for.
        const offThePads = onDrumTrack && event.shiftKey && move.deltaPitch !== 0;
        if (!offThePads) edit({ type: "moveNotes", notes: selection, ...move });
        return;
      }
      // Option-Up and Option-Down make the selected notes louder and quieter, a step for
      // every repeat of a held key, each note stopping at its limit. Inert, as the
      // arrows are, while a proposal is open.
      const optionOnly = event.altKey && !event.metaKey && !event.ctrlKey && !event.shiftKey;
      const step = event.key === "ArrowUp" ? VELOCITY_STEP : event.key === "ArrowDown" ? -VELOCITY_STEP : 0;
      if (optionOnly && step !== 0 && !onKeyedControl && chosenNotes.length > 0 && !proposal) {
        event.preventDefault();
        const velocities = louder(chosenNotes, step);
        // With every note already at its limit there is nothing to ask for.
        if (velocities.some((velocity, index) => velocity !== chosenNotes[index].velocity)) {
          setVelocities(chosenNotes.map((note, index) => ({ ...note, velocity: velocities[index] })));
        }
        return;
      }
      // 1 to 9 pick a variation, when the proposal offers a choice and has that many.
      const variation = /^[1-9]$/.test(event.key) ? Number(event.key) - 1 : -1;
      const choices = proposal && proposal.variations.length > 1 ? proposal.variations.length : 0;
      if (plain && variation >= 0 && variation < choices) {
        event.preventDefault();
        if (!event.repeat) selectVariation(variation);
        return;
      }
      // Q quantises the selected notes: their starts go to the grid. Inert, as the
      // arrows are, while a proposal is open.
      if (plain && event.key.toLowerCase() === "q" && selection.length > 0 && !proposal) {
        event.preventDefault();
        if (!event.repeat) edit({ type: "quantiseNotes", notes: selection, stepTicks: grid });
        return;
      }
      // F shows the whole project again.
      if (plain && event.key.toLowerCase() === "f") {
        event.preventDefault();
        if (!event.repeat) fit();
        return;
      }
      // A flips what is playing between the original and the proposal.
      const plainA = plain && event.key.toLowerCase() === "a";
      if (proposal && plainA) {
        event.preventDefault();
        if (!event.repeat) hear(proposal.hearing === "proposal" ? "original" : "proposal");
        return;
      }
      // The Mac delete key reports itself as Backspace.
      if (event.key === "Delete" || event.key === "Backspace") {
        if (selection.length === 0) return;
        event.preventDefault();
        edit({ type: "deleteNotes", notes: selection });
        return;
      }
      if (event.metaKey && event.key.toLowerCase() === "z") {
        event.preventDefault();
        show(event.shiftKey ? bridge.redo() : bridge.undo());
        return;
      }
      if (event.key === "Escape") {
        setSelection([]);
        return;
      }
      if (event.code !== "Space") return;
      // Also stops browsers "clicking" a focused button on Space.
      event.preventDefault();
      if (event.repeat) return;
      toggle();
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    bridge,
    toggle,
    edit,
    show,
    selection,
    project,
    grid,
    duplicate,
    copy,
    paste,
    chosenNotes,
    setVelocities,
    proposal,
    onDrumTrack,
    acceptProposal,
    rejectProposal,
    hear,
    selectVariation,
    fit,
    creating,
    leaving,
    savingToLeave,
    opening,
    openNewDialog,
    save,
    open,
  ]);

  // The selected notes as the readout shows them: where a drag in progress would put them.
  const landedAt = new Map(dragEffect?.landedNotes.map((d) => [noteKey(d), d]));
  const selectedNotes = chosenNotes.map((note) => landedAt.get(noteKey(note)) ?? note);

  // While a dialog is up, nothing behind it takes the pointer or the keyboard.
  const modal = creating || leaving !== null;

  return (
    <main style={{ display: "flex", flexDirection: "column", height: "100%" }}>
      <header
        inert={modal}
        style={{
          display: "flex",
          // In a narrow window the controls go onto a second line, not out of sight.
          flexWrap: "wrap",
          alignItems: "center",
          gap: 12,
          padding: "10px 16px",
          background: "var(--surface)",
          borderBottom: "1px solid var(--border)",
        }}
      >
        <button type="button" className="primary" onClick={toggle}>
          {playing ? "Stop" : "Play"}
        </button>
        <p className="muted" style={{ margin: 0 }}>
          {playing ? "Playing" : "Stopped"}
        </p>
        {selection.length > 0 && (
          <p className="muted" style={{ margin: 0 }}>
            {selection.length} {selection.length === 1 ? "note" : "notes"} selected
          </p>
        )}
        {project && selectedNotes.length > 0 && (
          <p role="status" aria-label="Selected notes" className="readout">
            {selectedNotes.length === 1 ? noteText(selectedNotes[0], project, shown?.pads ?? null) : spanText(selectedNotes, project)}
          </p>
        )}
        {chosenNotes.length > 0 && (
          <VelocityField
            // A field of its own for each selection: what was typed or refused for other notes does not carry over.
            key={chosenNotes.map((note) => `${note.clipId}:${note.noteId}`).join(" ")}
            velocity={chosenNotes.every((note) => note.velocity === chosenNotes[0].velocity) ? chosenNotes[0].velocity : null}
            revision={answers}
            onChange={(velocity) => setVelocities(chosenNotes.map((note) => ({ ...note, velocity })))}
          />
        )}
        {proposal && (
          <p role="status" aria-label="Now hearing" className={`hearing is-${proposal.hearing}`}>
            {playing ? "Hearing" : "Stopped on"} the <strong>{proposal.hearing}</strong>
            <span className="muted"> · A switches{playing ? "" : " · Space plays"}</span>
          </p>
        )}
        <button type="button" className="quiet" style={{ marginLeft: "auto" }} title="Show the whole project (F)" onClick={fit}>
          Fit
        </button>
        <label className="muted">
          Grid{" "}
          <select aria-label="Grid" value={grid} onChange={(e) => setGrid(Number(e.target.value))}>
            {GRID_OPTIONS.map((o) => (
              <option key={o.ticks} value={o.ticks}>
                {o.label}
              </option>
            ))}
          </select>
        </label>
        {project && (
          <KeyPicker projectKey={project.key} scales={scales} onChange={(key) => edit({ type: "setKey", key })} />
        )}
        {project && (
          <p className="muted" style={{ margin: 0 }} aria-label="Time signature" title="The meter is fixed for the project">
            {project.timeSignature.numerator}/{project.timeSignature.denominator}
          </p>
        )}
        {project && (
          <BarsField
            bars={project.lengthBars}
            revision={answers}
            onChange={(bars) => edit({ type: "setLength", bars })}
          />
        )}
        {project && (
          <TempoField bpm={project.tempoBpm} revision={answers} onChange={(bpm) => edit({ type: "setTempo", bpm })} />
        )}
      </header>
      {notice && (
        <div className="app-notice" inert={modal}>
          <p role="alert">{notice}</p>
          <button type="button" className="quiet" onClick={() => setNotice(null)}>
            Dismiss
          </button>
        </div>
      )}
      <div inert={modal} style={{ display: "flex", flex: 1, minHeight: 0 }}>
        <div style={{ display: "flex", flex: 1, minWidth: 0 }}>
          {shown && whole && (
            <TrackList
              tracks={whole.tracks}
              shown={shown.trackId}
              othersShown={whole.othersShown}
              restVolume={whole.restVolume}
              sounds={whole.sounds}
              proposed={proposedTracks}
              onShow={chooseTrack}
              onAdd={addTrack}
              onRename={renameTrack}
              onDuplicate={duplicateTrack}
              onSound={setTrackSound}
              onDelete={deleteTrack}
              onTrackSetting={setTrackSetting}
              onOthersShown={setOthersShown}
            />
          )}
          {shown && (
            <PianoRoll
              key={projectNumber}
              project={shown.onRoll}
              behind={shown.behind}
              pads={shown.pads}
              home={shown.home}
              playheadTick={playheadTick}
              selection={selection}
              grid={grid}
              onEdit={edit}
              onAudition={auditionPad}
              onSelect={setSelection}
              onSeek={seek}
              playing={playing}
              viewRequest={viewRequest}
              onViewChange={setInView}
              onPreview={setDragEffect}
            />
          )}
        </div>
        <ChatPanel
          ref={chat}
          key={projectNumber}
          onBusy={setClaudeBusy}
          onWaitingForFirstSave={setConversationWaitingForFirstSave}
          bridge={bridge}
          selection={selection}
          showing={shown?.trackId ?? null}
          grid={gridLabel(grid)}
          inView={barsInView}
          onView={changeView}
          sounds={whole?.sounds ?? NO_SOUNDS}
          createProvider={createProvider}
          scales={scales}
          inputRef={chatInput}
          proposal={proposal}
          accepted={acceptedProposals}
          doneSteps={project?.doneSteps ?? NO_STEPS}
          redoStep={project?.redoStep ?? null}
          onUndoStep={undoStep}
          onProject={setWhole}
          onAccept={acceptProposal}
          onReject={rejectProposal}
          onHear={hear}
          onSelectVariation={selectVariation}
        />
      </div>
      {creating && !leaving && (
        <NewProjectDialog
          error={createError}
          blocked={blocked}
          onCreate={(meter) => blocked || replaceProject(() => bridge.newProject(meter))}
          onDemo={() => blocked || replaceProject(() => bridge.newFromDemo())}
          onCancel={() => opening || setCreating(false)}
        />
      )}
      {leaving && (
        <UnsavedChangesDialog
          name={projectName}
          error={leaveError}
          saving={savingToLeave}
          onSave={saveThenLeave}
          onDiscard={leaveWithoutSaving}
          onCancel={() => setLeaving(null)}
        />
      )}
    </main>
  );
}
