import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { Bridge, NoteRef, NoteView, PlaceMark, ProjectView, SongStresses, TrackId } from "../bridge";
import { findingsStillTrue, NO_FINDINGS, type Finding, type OnFindings } from "../model/findings";
import { LYRIC_STRESS } from "../model/lyricStress";
import { beneathYourMarks, isJudgedWith, markCycledHere, rechecked, stressMarksOnRoll, wholeSongMarkSet, wordMarksKey, wordsWithAChoice, yourMarksThen, type KeptStressCheck, type MarkReach, type StressMark } from "../model/stressMarks";
import { WORD_STRESS } from "../model/wordStress/chain";
import { digitsListed, SHARED_LIST, songsOwn } from "../model/wordStress/listed";
import { NO_PLACES_LISTED, placesListed } from "../model/stressPlaces";
import { placeOf } from "../model/wordStress/places";
import type { StressBatch } from "../model/wordStress/port";
import { wayKeyToSave } from "../model/wordStress/ways";
import { markKeyToSave } from "../model/wordStress/overrides";
import { savedKey } from "../model/wordStress/entryInForce";
import { NO_WORD_MARKS, type WordMarks } from "../model/wordStress/wordsMarked";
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
const NO_SONG_STRESSES: SongStresses = {};
const NO_STRESS_MARKS: StressMark[] = [];
const NO_STRESS_CHECKS: StressChecks = new Map();

const wordMarksOf = (project: ProjectView | null): WordMarks => project ?? NO_WORD_MARKS;

export interface ChecksShell {
  shown: ProjectView | null;
  whole: ProjectView | null;
  projectsOpened: number;
  bridge: Pick<Bridge, "setStressOverride" | "setSyllableSplit" | "setWordWay" | "setPlaceStress" | "wordStressesKept">;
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
  const beneathTheMarks = useCallback(
    (project: ProjectView | null): StressBatch =>
      beneathYourMarks(
        digitsListed(SHARED_LIST, (language) => shell.current.bridge.wordStressesKept(language)),
        WORD_STRESS,
        songsOwn(project?.songStresses ?? NO_SONG_STRESSES),
      ),
    [shell],
  );
  const stressSource = useCallback((): StressBatch => {
    const project = wholeNow.current;
    return yourMarksThen(wordMarksOf(project), beneathTheMarks(project));
  }, [wholeNow, beneathTheMarks]);
  const onStressChecked = useCallback((kept: KeptStressCheck) => setStressChecks((checks) => new Map(checks).set(kept.trackId, kept)), []);

  useEffect(() => {
    setStressChecks(NO_STRESS_CHECKS);
    setFindings(NO_FINDINGS);
  }, [projectsOpened]);

  const marksNow = wordMarksKey(wordMarksOf(whole));
  useEffect(() => {
    const project = wholeNow.current;
    if (!project) return;
    const judgedWithOthers = [...stressChecks.values()].filter((check) => !isJudgedWith(check, project));
    if (judgedWithOthers.length === 0) return;
    Promise.all(judgedWithOthers.map(async (check) => [check, await rechecked(project, check, beneathTheMarks(project))] as const)).then(
      (again) => {
        const applied = stillKept(checksNow.current, again);
        setStressChecks((checks) => stressChecksAfter(checks, applied));
        for (const [was, check] of applied) if (check) onFindings(LYRIC_STRESS, [was.trackId], check.findings);
      },
      (error: unknown) => shell.current.onRefused(`The words' stress was not checked again: ${messageOf(error)}`),
    );
  }, [marksNow, stressChecks, wholeNow, checksNow, shell, onFindings, beneathTheMarks]);

  const setWordMark = useCallback(
    (set: (bridge: ChecksShell["bridge"]) => Promise<ProjectView>, refused: string) => {
      if (marking.current) return;
      marking.current = true;
      const { bridge: now, onProject: show, onRefused: say } = shell.current;
      set(now)
        .then(show, (error: unknown) => say(`${refused}: ${messageOf(error)}`))
        .finally(() => (marking.current = false));
    },
    [shell],
  );
  const onStressMark = useCallback(
    (mark: StressMark, reach: MarkReach) => {
      if (mark.splitNotSung) return;
      if (reach === "here") setWordMark((now) => now.setPlaceStress(mark.place, mark.language, mark.word, markCycledHere(mark)), `The stress of "${mark.word}" was not marked here`);
      else {
        const { word, stresses } = wholeSongMarkSet(mark, wordMarksOf(wholeNow.current).stressOverrides);
        setWordMark((now) => now.setStressOverride(mark.language, word, stresses), `The stress of "${mark.word}" was not marked`);
      }
    },
    [setWordMark, wholeNow],
  );
  const onClearPlace = useCallback(
    (mark: PlaceMark) => setWordMark((now) => now.setPlaceStress(placeOf(mark.trackId, mark), mark.language, mark.word, ""), `The mark on "${mark.word}" here was not cleared`),
    [setWordMark],
  );
  const onClearMark = useCallback(
    (language: string, word: string) =>
      setWordMark((now) => now.setStressOverride(language, markKeyToSave(wordMarksOf(wholeNow.current).stressOverrides, language, word), ""), `The mark on "${word}" was not cleared`),
    [setWordMark, wholeNow],
  );
  const onSplit = useCallback(
    (language: string, word: string, syllables: string) =>
      setWordMark(
        (now) => now.setSyllableSplit(language, savedKey("splits", word), syllables),
        `The syllables of "${word}" were not ${syllables === "" ? "taken from the notes" : "typed"}`,
      ),
    [setWordMark],
  );

  const onWay = useCallback(
    (language: string, word: string, sounds: string) =>
      setWordMark(
        (now) => now.setWordWay(language, wayKeyToSave(wordMarksOf(wholeNow.current).wordWays, language, word), sounds),
        sounds === "" ? `The way "${word}" is said was not forgotten` : `The way "${word}" is said was not chosen`,
      ),
    [setWordMark, wholeNow],
  );
  const wordsToChoose = useMemo(() => wordsWithAChoice(stressChecks.values()), [stressChecks]);
  const placesShown = useMemo(() => (whole ? placesListed(whole) : NO_PLACES_LISTED), [whole]);

  const marked = useMemo(() => (shown ? markedNotes(findings, shown.trackId, shown.notes) : NO_MARKS), [findings, shown]);
  const stressMarks = useMemo(() => (shown ? stressMarksOnRoll(stressChecks, shown.trackId, shown.notes) : NO_STRESS_MARKS), [stressChecks, shown]);
  return { onFindings, stressSource, onStressChecked, marked, stressMarks, onStressMark, onClearMark, onClearPlace, placesShown, onSplit, onWay, wordsToChoose };
}
