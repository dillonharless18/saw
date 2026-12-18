import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { Bridge, NoteRef, NoteView, ProjectView, TrackId } from "../bridge";
import { findingsStillTrue, NO_FINDINGS, type Finding, type OnFindings } from "../model/findings";
import { LYRIC_STRESS } from "../model/lyricStress";
import { markCycled, rechecked, stressMarksOnRoll, type KeptStressCheck, type StressMark } from "../model/stressMarks";
import { WORD_STRESS } from "../model/wordStress/chain";
import { NO_OVERRIDES, overridesOf } from "../model/wordStress/overrides";
import { thenAskingTheRest, type StressBatch } from "../model/wordStress/port";
import { messageOf } from "../errors";
import { useLatest } from "../useLatest";

export const withFindingsFor = (kept: readonly Finding[], checker: string, trackIds: readonly TrackId[], found: readonly Finding[]): Finding[] => [
  ...kept.filter((finding) => finding.checker !== checker || !trackIds.includes(finding.trackId)),
  ...found,
];

export const markedNotes = (findings: readonly Finding[], trackId: TrackId | null, notes: readonly NoteView[]): NoteRef[] =>
  findingsStillTrue(findings, trackId, notes).flatMap((finding) => finding.notes.map(({ clipId, noteId }) => ({ clipId, noteId })));

type StressChecks = ReadonlyMap<TrackId, KeptStressCheck>;

type Rechecked = readonly (readonly [TrackId, KeptStressCheck | null])[];

export const stressChecksAfter = (checks: StressChecks, again: Rechecked): StressChecks => {
  const after = new Map(checks);
  for (const [trackId, check] of again) {
    if (check) after.set(trackId, check);
    else after.delete(trackId);
  }
  return after;
};

const NO_MARKS: NoteRef[] = [];
const NO_STRESS_MARKS: StressMark[] = [];
const NO_STRESS_CHECKS: StressChecks = new Map();

export interface ChecksShell {
  shown: ProjectView | null;
  whole: ProjectView | null;
  bridge: Pick<Bridge, "setStressOverride">;
  onProject(project: ProjectView): void;
  onRefused(why: string): void;
}

export function useChecks({ shown, whole, bridge, onProject, onRefused }: ChecksShell) {
  const [findings, setFindings] = useState<readonly Finding[]>(NO_FINDINGS);
  const [stressChecks, setStressChecks] = useState<StressChecks>(NO_STRESS_CHECKS);
  const wholeNow = useLatest(whole);
  const checksNow = useLatest(stressChecks);
  const shell = useLatest({ bridge, onProject, onRefused });
  const rechecking = useRef(0);

  const onFindings: OnFindings = useCallback((checker, trackIds, fresh) => {
    setFindings((kept) => withFindingsFor(kept, checker, trackIds, fresh));
  }, []);
  const stressSource = useCallback((): StressBatch => thenAskingTheRest(overridesOf(wholeNow.current?.stressOverrides ?? NO_OVERRIDES), WORD_STRESS), [wholeNow]);
  const onStressChecked = useCallback((kept: KeptStressCheck) => {
    rechecking.current++;
    setStressChecks((checks) => new Map(checks).set(kept.trackId, kept));
  }, []);

  const overridesNow = JSON.stringify(whole?.stressOverrides ?? NO_OVERRIDES);
  useEffect(() => {
    const project = wholeNow.current;
    const kept = [...checksNow.current.values()];
    if (!project || kept.length === 0) return;
    const run = ++rechecking.current;
    void Promise.all(kept.map(async (check) => [check.trackId, await rechecked(project, check, WORD_STRESS)] as const)).then((again) => {
      if (run !== rechecking.current) return;
      setStressChecks((checks) => stressChecksAfter(checks, again));
      for (const [trackId, check] of again) if (check) onFindings(LYRIC_STRESS, [trackId], check.findings);
    });
  }, [overridesNow, wholeNow, checksNow, onFindings]);

  const onStressMark = useCallback(
    (mark: StressMark) => {
      const { bridge: now, onProject: show, onRefused: say } = shell.current;
      now.setStressOverride(mark.language, mark.word, markCycled(mark)).then(show, (error: unknown) => say(`The stress of "${mark.word}" was not marked: ${messageOf(error)}`));
    },
    [shell],
  );

  const marked = useMemo(() => (shown ? markedNotes(findings, shown.trackId, shown.notes) : NO_MARKS), [findings, shown]);
  const stressMarks = useMemo(() => (shown ? stressMarksOnRoll(stressChecks, shown.trackId, shown.notes) : NO_STRESS_MARKS), [stressChecks, shown]);
  return { onFindings, stressSource, onStressChecked, marked, stressMarks, onStressMark };
}
