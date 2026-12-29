import { useCallback, useMemo, type RefObject } from "react";

import type { ClipId, CrossfadeClips, DuplicateClip, FadeClip, FadesEdit, LoopClip, MoveClip, ProjectView, ResizeClip, TrackId } from "../bridge";
import { clipCopied, type Clipboard } from "../clipboard";
import { clipOnTrack, clipsOf, emptyClipOver, splitAtThePlayhead } from "../clipCommands";
import { commandStep, commandsStep } from "../handStep";
import { copyMade, duplicateAfter, pasteOf } from "../pianoRoll/clipDuplicate";
import { clipNudge, type NudgeWay } from "../pianoRoll/clipMove";
import type { Span } from "../pianoRoll/clipRoom";
import { tracksToSendTo } from "../pianoRoll/clipToTrack";
import type { LatestRef } from "./latest";
import { cleared, refusal, said, type Tell } from "../notice";
import type { EditResults } from "./useEditResults";

const CLIP_NOT_SPLIT = "Could not split the clip";
const CLIP_NOT_RENAMED = "Could not rename the clip";
const CLIP_NOT_DELETED = "Could not delete the clip";
const CLIP_NOT_MOVED = "Could not move the clip";
const CLIP_LOOP = "clip loop";
const CLIP_NOT_COPIED = "Could not copy the clip";
const CLIP_NOT_DUPLICATED = "Could not duplicate the clip";
const CLIP_NOT_PASTED = "Could not paste the clip";
const CLIP_NOT_RESIZED = "Could not resize the clip";
const CLIP_NOT_MADE = "Could not make the clip";
const CLIP_NOT_LOOPED = "Could not loop the clip";
const CLIP_NOT_FADED = "Could not fade the clip";
const CLIPS_NOT_CROSSFADED = "Could not crossfade the clips";

export interface ClipActionsShell {
  readonly whole: ProjectView | null;
  readonly shownTrack: TrackId | null;
  readonly selectedClip: ClipId | null;
  readonly latest: LatestRef;
  readonly playheadNow: RefObject<number>;
  readonly clipboard: RefObject<Clipboard>;
  readonly handStep: EditResults["handStep"];
  readonly showOrSay: EditResults["showOrSay"];
  readonly editOrSay: EditResults["editOrSay"];
  readonly selectClip: (clip: ClipId) => void;
  readonly tell: Tell;
}

export function useClipActions({ whole, shownTrack, selectedClip, latest, playheadNow, clipboard, handStep, showOrSay, editOrSay, selectClip, tell }: ClipActionsShell) {
  const renameClip = useCallback(
    (clipId: number, name: string) => editOrSay({ type: "renameClip", clipId, name }, CLIP_NOT_RENAMED),
    [editOrSay],
  );

  const splitClip = useCallback(() => {
    const ticksPerBar = latest.current.whole?.ticksPerBar;
    if (selectedClip === null || ticksPerBar === undefined) return;
    const split = splitAtThePlayhead(selectedClip, playheadNow.current, ticksPerBar);
    void editOrSay(split, CLIP_NOT_SPLIT);
  }, [editOrSay, selectedClip]);

  const dropClip = useCallback((move: MoveClip) => editOrSay(move, CLIP_NOT_MOVED), [editOrSay]);

  const copyClipToTrack = useCallback((copy: DuplicateClip) => editOrSay(copy, CLIP_NOT_COPIED), [editOrSay]);

  const clipSendTargets = useMemo(() => tracksToSendTo(whole?.tracks ?? [], shownTrack), [whole, shownTrack]);

  const resizeClip = useCallback((resize: ResizeClip) => editOrSay(resize, CLIP_NOT_RESIZED), [editOrSay]);

  const loopClip = useCallback(
    (loop: LoopClip, stopped: string | null) => {
      void editOrSay(loop, CLIP_NOT_LOOPED).then((done) => {
        if (done && stopped) tell(said(CLIP_LOOP, stopped));
      });
    },
    [editOrSay],
  );

  const fadeClip = useCallback((fade: FadeClip) => editOrSay(fade, CLIP_NOT_FADED), [editOrSay]);
  const setClipFades = useCallback((edits: FadesEdit[]) => showOrSay(handStep(commandsStep(edits)), CLIP_NOT_FADED, () => {}), [handStep, showOrSay]);
  const crossfadeClip = useCallback((crossfade: CrossfadeClips) => editOrSay(crossfade, CLIPS_NOT_CROSSFADED), [editOrSay]);

  const nudgeClip = useCallback(
    (way: NudgeWay) => {
      const { whole, shownTrack: onTrack } = latest.current;
      const clip = clipOnTrack(whole, onTrack, selectedClip);
      if (!whole || !clip) return;
      const nudge = clipNudge(clip, way, whole);
      if (nudge.type === "held") return tell(said(refusal(CLIP_NOT_MOVED), `${CLIP_NOT_MOVED}: ${nudge.why}`));
      tell(cleared(refusal(CLIP_NOT_MOVED)));
      void editOrSay(nudge, CLIP_NOT_MOVED);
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
    const copy = pasteOf(whole, held.clipId, playheadNow.current, onTrack);
    if (copy.type === "refused") return tell(said(refusal(CLIP_NOT_PASTED), `${CLIP_NOT_PASTED}: ${copy.why}`));
    const clipsBefore = clipsOf(whole, onTrack);
    void showOrSay(handStep(commandStep(copy)), CLIP_NOT_PASTED, (made) => {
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
    void showOrSay(handStep(commandStep(copy)), CLIP_NOT_DUPLICATED, (made) => {
      const copyOnTrack = copyMade(clipsBefore, clipsOf(made.project, onTrack), copy.startTick);
      if (copyOnTrack) selectClip(copyOnTrack.id);
    });
  }, [handStep, selectClip, selectedClip, showOrSay]);

  const drawClip = useCallback(
    (drawn: Span) => {
      if (shownTrack !== null) void editOrSay(emptyClipOver(shownTrack, drawn), CLIP_NOT_MADE);
    },
    [editOrSay, shownTrack],
  );

  const deleteClip = useCallback(() => {
    if (selectedClip !== null) void editOrSay({ type: "deleteClip", clipId: selectedClip }, CLIP_NOT_DELETED);
  }, [editOrSay, selectedClip]);

  return { renameClip, splitClip, dropClip, copyClipToTrack, clipSendTargets, resizeClip, loopClip, fadeClip, crossfadeClip, setClipFades, nudgeClip, copyClip, pasteClip, duplicateClip, drawClip, deleteClip };
}
