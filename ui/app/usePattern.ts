import { useEffect, useState, type RefObject } from "react";

import type { HandStep, TrackId } from "../bridge";
import { patternHandStep } from "../model/drumPatterns/patternRun";
import { PATTERN_IDS, type PatternId } from "../model/drumPatterns/patterns";
import { barsAtFirst, type BarsChosen } from "../pianoRoll/patternBars";
import type { PatternChosen } from "../pianoRoll/PatternBox";
import type { LatestRef } from "./latest";
import { refusal, said, type Tell } from "../notice";

const NOT_WRITTEN = "Could not write the pattern";

export interface PatternShell {
  readonly latest: LatestRef;
  readonly shownTrack: TrackId | null;
  readonly onDrumTrack: boolean;
  readonly playheadNow: RefObject<number>;
  readonly stepOrSay: (step: HandStep, refused: string) => Promise<boolean>;
  readonly tell: Tell;
}

export function usePattern({ latest, shownTrack, onDrumTrack, playheadNow, stepOrSay, tell }: PatternShell) {
  const [bars, setBars] = useState<BarsChosen | null>(null);
  const [pattern, setPattern] = useState<PatternId>(PATTERN_IDS[0]);
  useEffect(() => {
    if (!onDrumTrack) setBars(null);
  }, [onDrumTrack]);

  const openPattern = () => {
    const { whole } = latest.current;
    if (whole && onDrumTrack) setBars(barsAtFirst(playheadNow.current, whole.ticksPerBar, whole.lengthBars));
  };

  const write = (chosen: PatternChosen) => {
    setPattern(chosen.pattern);
    setBars(null);
    const { whole } = latest.current;
    if (!whole || shownTrack === null) return;
    const step = patternHandStep(whole, shownTrack, chosen);
    if ("refusal" in step) tell(said(refusal(NOT_WRITTEN), `${NOT_WRITTEN}: ${step.refusal}`));
    else void stepOrSay(step.request, NOT_WRITTEN);
  };

  const shown = onDrumTrack && bars !== null ? { bars, pattern, songBars: latest.current.whole?.lengthBars ?? bars.endBar } : null;
  return { shown, openPattern, write, closePattern: () => setBars(null) };
}
