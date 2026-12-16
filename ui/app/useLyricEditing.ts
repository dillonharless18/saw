import { useCallback, useEffect, useState } from "react";

import { sameNote, type EditCommand, type NoteRef, type NoteView, type ProjectView } from "../bridge";
import { refOf } from "../pianoRoll/editing";
import type { Shown } from "../pianoRoll/frameState";
import type { LyricThen } from "../pianoRoll/LyricBox";
import { firstInTime, lyricChange, neighbourNote } from "../pianoRoll/lyricEditing";
import { viewBringing, type View } from "../pianoRoll/view";
import type { LatestRef } from "./appShell";

export interface LyricShell {
  readonly project: ProjectView | null;
  readonly chosenNotes: NoteView[];
  readonly inView: View | null;
  readonly latest: LatestRef;
  readonly selectNotes: (notes: NoteRef[]) => void;
  readonly requestView: (show: Shown) => void;
  readonly edit: (command: EditCommand) => void;
}

export function useLyricEditing({ project, chosenNotes, inView, latest, selectNotes, requestView, edit }: LyricShell) {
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

  return { lyricOf, openLyric, lyricDone, editLyric };
}
