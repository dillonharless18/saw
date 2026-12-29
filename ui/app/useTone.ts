import { useCallback, useEffect, useRef, useState } from "react";

import type { Bridge, LensBlend, ProjectView, ToneExample, ToneReading } from "../bridge";
import { messageOf } from "../errors";
import { keptCardAsHeld, NO_TONE_KEPT, TONE_BUSY, TONE_CANCELLED, toneAccepted, toneCard, toneShownWords, type ToneCard, type ToneChoices } from "../model/tone";
import type { ToneOperation } from "../model/tools";
import { ASKING_FOR_A_LENS, CLAUDE_OFF, NO_LENS_ASKED, suggestLens, type LensAsked } from "../model/lensSuggestion";
import type { LensAccepted } from "../model/toneGroove";
import type { AskClaude } from "../model/wordStress/claude";
import type { FileWork } from "./useFileWork";
import { cleared, refusal, said, type Tell } from "../notice";

const MEASURING = "Measuring example";
const MEASURING_EXAMPLES = "measuring examples";
const TONE_NOT_ACCEPTED = "Could not set the tone";
const SWING_NOT_SWITCHED = "Could not switch the tone's swing";

export const measuringWords = (index: number, count: number): string => `${MEASURING} ${index + 1} of ${count}…`;

export interface ToneShell {
  readonly bridge: Pick<Bridge, "pickExamples" | "measureToneExample" | "toneReading" | "forgetToneExamples" | "acceptTone" | "setToneSwingOn" | "savedLenses">;
  readonly fileWork: Pick<FileWork, "withFile" | "claimingFileWork">;
  readonly wholeNow: () => ProjectView | null;
  readonly showChangeMadeElsewhere: (project: ProjectView) => void;
  readonly tell: Tell;
  readonly projectsOpened: number;
  readonly askerAside: () => AskClaude | null;
}

const forgetQuietly = (bridge: ToneShell["bridge"]): Promise<void> =>
  bridge.forgetToneExamples().catch((error) => console.error("could not forget the examples picked:", error));

const savedQuietly = (bridge: ToneShell["bridge"]): Promise<readonly LensBlend[]> =>
  bridge.savedLenses().then(
    (read) => read.lenses,
    (error) => {
      console.error("could not read the saved lenses:", error);
      return [];
    },
  );

interface LensAskedFor {
  readonly serial: number;
  readonly asked: LensAsked;
}

interface SavedFor {
  readonly serial: number;
  readonly lenses: readonly LensBlend[];
}

const NO_SAVED: readonly LensBlend[] = [];

export function useTone({ bridge, fileWork, wholeNow, showChangeMadeElsewhere, tell, projectsOpened, askerAside }: ToneShell) {
  const [shown, setShown] = useState<{ readonly card: ToneCard; readonly serial: number } | null>(null);
  const cardsShown = useRef(0);
  const card = shown?.card ?? null;
  const [saved, setSaved] = useState<SavedFor>({ serial: 0, lenses: NO_SAVED });
  const savedRead = useRef<Promise<readonly LensBlend[]>>(Promise.resolve(NO_SAVED));
  const setCard = useCallback(
    (next: ToneCard | null): number => {
      if (next !== null) {
        cardsShown.current += 1;
        const serial = cardsShown.current;
        savedRead.current = savedQuietly(bridge);
        void savedRead.current.then((lenses) => setSaved((now) => (now.serial < serial ? { serial, lenses } : now)));
      }
      setShown(next === null ? null : { card: next, serial: cardsShown.current });
      return cardsShown.current;
    },
    [bridge],
  );

  const [lensAsked, setLensAsked] = useState<LensAskedFor>({ serial: 0, asked: NO_LENS_ASKED });
  const askForALens = useCallback(
    (serial: number, reading: ToneReading) => {
      const ask = askerAside();
      setLensAsked({ serial, asked: ask === null ? CLAUDE_OFF : ASKING_FOR_A_LENS });
      if (ask === null) return;
      void savedRead.current.then((lenses) => suggestLens(ask, reading, lenses)).then((asked) => setLensAsked((now) => (now.serial === serial ? { serial, asked } : now)));
    },
    [askerAside],
  );
  const showPicked = useCallback((picked: ToneCard) => askForALens(setCard(picked), picked.reading), [askForALens, setCard]);

  const measured = useCallback(async (): Promise<ToneCard | null> => {
    setShown(null);
    const picked = await bridge.pickExamples();
    if (picked === null) return null;
    const examples: ToneExample[] = [];
    try {
      for (let index = 0; index < picked.names.length; index += 1) {
        tell(said(MEASURING_EXAMPLES, measuringWords(index, picked.names.length)));
        examples.push(await bridge.measureToneExample(picked.pick, index));
      }
      return toneCard(await bridge.toneReading(examples), examples, picked.names);
    } catch (error) {
      await forgetQuietly(bridge);
      throw error;
    } finally {
      tell(cleared(MEASURING_EXAMPLES));
    }
  }, [bridge, tell]);

  const startByHand = useCallback(
    () =>
      fileWork.withFile(async () => {
        const shown = await measured();
        if (shown !== null) showPicked(shown);
      }),
    [fileWork, measured, showPicked],
  );

  const swingSwitched = useCallback(
    async (on: boolean): Promise<string> => {
      const result = await bridge.setToneSwingOn(on);
      showChangeMadeElsewhere(result.project);
      return result.summary;
    },
    [bridge, showChangeMadeElsewhere],
  );

  const switchSwing = useCallback(
    (on: boolean) => {
      swingSwitched(on).then(
        () => tell(cleared(refusal(SWING_NOT_SWITCHED))),
        (error) => tell(said(refusal(SWING_NOT_SWITCHED), `${SWING_NOT_SWITCHED}: ${messageOf(error)}`)),
      );
    },
    [swingSwitched, tell],
  );

  const forClaude = useCallback(
    async (operation: ToneOperation): Promise<string> => {
      if (operation === "swing_on" || operation === "swing_off") return swingSwitched(operation === "swing_on");
      if (operation === "again") {
        const shown = keptCardAsHeld(wholeNow());
        if (shown === null) throw new Error(NO_TONE_KEPT);
        setCard(shown);
        return toneShownWords(shown);
      }
      return fileWork.claimingFileWork(
        async () => TONE_BUSY,
        async () => {
          const shown = await measured();
          if (shown === null) return TONE_CANCELLED;
          showPicked(shown);
          return toneShownWords(shown);
        },
      );
    },
    [fileWork, measured, wholeNow, setCard, showPicked, swingSwitched],
  );

  const [accepting, setAccepting] = useState(false);
  const acceptingNow = useRef(false);
  const accept = useCallback(
    async (choices: ToneChoices, lens: LensAccepted) => {
      if (shown === null || acceptingNow.current) return;
      acceptingNow.current = true;
      setAccepting(true);
      try {
        const result = await bridge.acceptTone(toneAccepted(shown.card, choices, lens));
        setShown((now) => (now?.serial === shown.serial ? null : now));
        tell(cleared(refusal(TONE_NOT_ACCEPTED)));
        showChangeMadeElsewhere(result.project);
      } catch (error) {
        tell(said(refusal(TONE_NOT_ACCEPTED), `${TONE_NOT_ACCEPTED}: ${messageOf(error)}`));
      } finally {
        acceptingNow.current = false;
        setAccepting(false);
      }
    },
    [bridge, shown, tell, showChangeMadeElsewhere],
  );

  const dismiss = useCallback(() => {
    setCard(null);
    void forgetQuietly(bridge);
  }, [bridge, setCard]);

  const cardOpen = useRef(false);
  cardOpen.current = shown !== null;
  useEffect(() => {
    if (!cardOpen.current) return;
    setShown(null);
    void forgetQuietly(bridge);
  }, [bridge, projectsOpened]);

  const serial = shown?.serial ?? 0;
  const lens = lensAsked.serial === serial ? lensAsked.asked : NO_LENS_ASKED;
  const savedNow = saved.serial === serial ? saved.lenses : NO_SAVED;
  return { card, serial, lens, saved: savedNow, accepting, startByHand, forClaude, accept, dismiss, switchSwing };
}
