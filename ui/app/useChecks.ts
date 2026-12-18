import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { Bridge, NoteRef, NoteView, ProjectView, TrackId } from "../bridge";
import { findingsStillTrue, NO_FINDINGS, type Finding, type OnFindings } from "../model/findings";
import { LYRIC_STRESS } from "../model/lyricStress";
import { isJudgedWith, markCycled, rechecked, stressMarksOnRoll, type KeptStressCheck, type StressMark } from "../model/stressMarks";
import { WORD_STRESS } from "../model/wordStress/chain";
import { NO_OVERRIDES, overridesKey, overridesOf } from "../model/wordStress/overrides";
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

type Rechecked = readonly (readonly [KeptStressCheck, KeptStressCheck | null])[];

export const stressChecksAfter = (checks: StressChecks, again: Rechecked): StressChecks => {
  const after = new Map(checks);
  for (const [was, check] of again) {
    if (after.get(was.trackId) !== was) continue;
    if (check) after.set(was.trackId, check);
    else after.delete(was.trackId);
  }
  return after;
};

export const stillKept = (checks: StressChecks, again: Rechecked): Rechecked => again.filter(([was]) => checks.get(was.trackId) === was);

const NO_MARKS: NoteRef[] = [];
const NO_STRESS_MARKS: StressMark[] = [];
const NO_STRESS_CHECKS: StressChecks = new Map();

export interface ChecksShell {
  shown: ProjectView | null;
  whole: ProjectView | null;
  projectsOpened: number;
  bridge: Pick<Bridge, "setStressOverride">;
  onProject(project: ProjectView): void;
  onRefused(why: string): void;
}

export function useChecks({ shown, whole, projectsOpened, bridge, onProject, onRefused }: ChecksShell) {
  const [findings, setFindings] = useState<readonly Finding[]>(NO_FINDINGS);
  const [stressChecks, setStressChecks] = useState<StressChecks>(NO_STRESS_CHECKS);
  const wholeNow = useLatest(whole);
  const checksNow = useLatest(stressChecks);
  const shell = useLatest({ bridge, onProject, onRefused });
  const marking = useRef(false);

  const onFindings: OnFindings = useCallback((checker, trackIds, fresh) => {
    setFindings((kept) => withFindingsFor(kept, checker, trackIds, fresh));
  }, []);
  const stressSource = useCallback((): StressBatch => thenAskingTheRest(overridesOf(wholeNow.current?.stressOverrides ?? NO_OVERRIDES), WORD_STRESS), [wholeNow]);
  const onStressChecked = useCallback((kept: KeptStressCheck) => setStressChecks((checks) => new Map(checks).set(kept.trackId, kept)), []);

  useEffect(() => {
    setStressChecks(NO_STRESS_CHECKS);
    setFindings(NO_FINDINGS);
  }, [projectsOpened]);

  const marksNow = overridesKey(whole?.stressOverrides ?? NO_OVERRIDES);
  useEffect(() => {
    const project = wholeNow.current;
    if (!project) return;
    const judgedWithOthers = [...stressChecks.values()].filter((check) => !isJudgedWith(check, project.stressOverrides));
    if (judgedWithOthers.length === 0) return;
    Promise.all(judgedWithOthers.map(async (check) => [check, await rechecked(project, check, WORD_STRESS)] as const)).then(
      (again) => {
        const applied = stillKept(checksNow.current, again);
        setStressChecks((checks) => stressChecksAfter(checks, applied));
        for (const [was, check] of applied) if (check) onFindings(LYRIC_STRESS, [was.trackId], check.findings);
      },
      (error: unknown) => shell.current.onRefused(`The words' stress was not checked again: ${messageOf(error)}`),
    );
  }, [marksNow, stressChecks, wholeNow, checksNow, shell, onFindings]);

  const setMark = useCallback(
    (language: string, word: string, stresses: string, refused: string) => {
      if (marking.current) return;
      marking.current = true;
      const { bridge: now, onProject: show, onRefused: say } = shell.current;
      now
        .setStressOverride(language, word, stresses)
        .then(show, (error: unknown) => say(`${refused}: ${messageOf(error)}`))
        .finally(() => (marking.current = false));
    },
    [shell],
  );
  const onStressMark = useCallback((mark: StressMark) => setMark(mark.language, mark.word, markCycled(mark), `The stress of "${mark.word}" was not marked`), [setMark]);
  const onClearMark = useCallback((language: string, word: string) => setMark(language, word, "", `The mark on "${word}" was not cleared`), [setMark]);

  const marked = useMemo(() => (shown ? markedNotes(findings, shown.trackId, shown.notes) : NO_MARKS), [findings, shown]);
  const stressMarks = useMemo(() => (shown ? stressMarksOnRoll(stressChecks, shown.trackId, shown.notes) : NO_STRESS_MARKS), [stressChecks, shown]);
  return { onFindings, stressSource, onStressChecked, marked, stressMarks, onStressMark, onClearMark };
}
