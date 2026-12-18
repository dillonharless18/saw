import { useCallback, useMemo, useState } from "react";
import type { NoteRef, NoteView, ProjectView, TrackId } from "../bridge";
import { findingsStillTrue, NO_FINDINGS, type Finding, type OnFindings } from "../model/findings";
import type { StressSource } from "../model/wordStress/port";
import { WORD_STRESS } from "../model/wordStress/chain";

export const withFindingsFor = (kept: readonly Finding[], checker: string, trackIds: readonly TrackId[], found: readonly Finding[]): Finding[] => [
  ...kept.filter((finding) => finding.checker !== checker || !trackIds.includes(finding.trackId)),
  ...found,
];

export const markedNotes = (findings: readonly Finding[], trackId: TrackId | null, notes: readonly NoteView[]): NoteRef[] =>
  findingsStillTrue(findings, trackId, notes).flatMap((finding) => finding.notes.map(({ clipId, noteId }) => ({ clipId, noteId })));

const NO_MARKS: NoteRef[] = [];

const stressSource = (): StressSource => WORD_STRESS;

export function useChecks(shown: ProjectView | null) {
  const [findings, setFindings] = useState<readonly Finding[]>(NO_FINDINGS);
  const onFindings: OnFindings = useCallback((checker, trackIds, fresh) => {
    setFindings((kept) => withFindingsFor(kept, checker, trackIds, fresh));
  }, []);
  const marked = useMemo(() => (shown ? markedNotes(findings, shown.trackId, shown.notes) : NO_MARKS), [findings, shown]);
  return { onFindings, stressSource, marked };
}
