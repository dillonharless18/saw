import { useCallback, useMemo, useRef, useState } from "react";
import type { NoteRef, NoteView, ProjectView, TrackId } from "../bridge";
import { findingsStillTrue, NO_FINDINGS, type Finding } from "../model/findings";
import { LYRIC_STRESS } from "../model/lyricStress";
import { checkLyricStress as lyricStressChecked } from "../model/lyricStressRun";
import { VOICE_LEADING, voiceLeadingChecked } from "../model/counterpoint/checkRun";
import { requested } from "../model/toolRequests";
import type { CheckLyricStress, CheckVoiceLeading, FindSchemata } from "../model/tools";
import { GALANT_SCHEMATA, schemataFound } from "../model/galant/run";
import { WORD_STRESS } from "../model/wordStress/chain";

export const withFindingsFor = (kept: readonly Finding[], checker: string, trackIds: readonly TrackId[], found: readonly Finding[]): Finding[] => [
  ...kept.filter((finding) => finding.checker !== checker || !trackIds.includes(finding.trackId)),
  ...found,
];

export const markedNotes = (findings: readonly Finding[], trackId: TrackId | null, notes: readonly NoteView[]): NoteRef[] =>
  findingsStillTrue(findings, trackId, notes).flatMap((finding) => finding.notes.map(({ clipId, noteId }) => ({ clipId, noteId })));

const NO_MARKS: NoteRef[] = [];

function projectOpen(project: ProjectView | null): ProjectView {
  if (!project) throw new Error("No project is open.");
  return project;
}

export function useChecks(whole: ProjectView | null, shown: ProjectView | null) {
  const [findings, setFindings] = useState<readonly Finding[]>(NO_FINDINGS);
  const wholeNow = useRef(whole);
  wholeNow.current = whole;
  const found = useCallback((checker: string, trackIds: readonly TrackId[], fresh: readonly Finding[]) => {
    setFindings((kept) => withFindingsFor(kept, checker, trackIds, fresh));
  }, []);
  const checkLyricStress: CheckLyricStress = useCallback(
    async (asked) => {
      const checked = await lyricStressChecked(projectOpen(wholeNow.current), asked, WORD_STRESS);
      found(LYRIC_STRESS, [checked.trackId], checked.findings);
      return checked.told;
    },
    [found],
  );
  const checkVoiceLeading: CheckVoiceLeading = useCallback(
    async (asked) => {
      const checked = requested(voiceLeadingChecked(projectOpen(wholeNow.current), asked));
      found(VOICE_LEADING, checked.trackIds, checked.findings);
      return checked.told;
    },
    [found],
  );
  const findSchemata: FindSchemata = useCallback(
    async (asked) => {
      const checked = requested(schemataFound(projectOpen(wholeNow.current), asked));
      found(GALANT_SCHEMATA, checked.trackIds, checked.findings);
      return checked.told;
    },
    [found],
  );
  const marked = useMemo(() => (shown ? markedNotes(findings, shown.trackId, shown.notes) : NO_MARKS), [findings, shown]);
  return { checkLyricStress, checkVoiceLeading, findSchemata, marked };
}
