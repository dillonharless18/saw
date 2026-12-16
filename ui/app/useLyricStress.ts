import { useCallback, useMemo, useRef, useState } from "react";
import type { NoteRef, NoteView, ProjectView, TrackId } from "../bridge";
import { findingsStillTrue, NO_FINDINGS, type Finding } from "../model/findings";
import { LYRIC_STRESS } from "../model/lyricStress";
import { checkLyricStress } from "../model/lyricStressRun";
import type { CheckLyricStress } from "../model/tools";
import { WORD_STRESS } from "../model/wordStress/chain";

export const withFindingsFor = (kept: readonly Finding[], checker: string, trackId: TrackId, found: readonly Finding[]): Finding[] => [
  ...kept.filter((finding) => finding.checker !== checker || finding.trackId !== trackId),
  ...found,
];

export const markedNotes = (findings: readonly Finding[], trackId: TrackId | null, notes: readonly NoteView[]): NoteRef[] =>
  findingsStillTrue(findings, trackId, notes).flatMap((finding) => finding.notes.map(({ clipId, noteId }) => ({ clipId, noteId })));

const NO_MARKS: NoteRef[] = [];

export function useLyricStress(whole: ProjectView | null, shown: ProjectView | null) {
  const [findings, setFindings] = useState<readonly Finding[]>(NO_FINDINGS);
  const wholeNow = useRef(whole);
  wholeNow.current = whole;
  const check: CheckLyricStress = useCallback(async (asked) => {
    const project = wholeNow.current;
    if (!project) throw new Error("No project is open.");
    const checked = await checkLyricStress(project, asked, WORD_STRESS);
    setFindings((kept) => withFindingsFor(kept, LYRIC_STRESS, checked.trackId, checked.findings));
    return checked.told;
  }, []);
  const marked = useMemo(() => (shown ? markedNotes(findings, shown.trackId, shown.notes) : NO_MARKS), [findings, shown]);
  return { check, marked };
}
