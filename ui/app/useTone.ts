import { useCallback, useEffect, useRef, useState } from "react";

import { clearedIfStartsWith } from "../appView";
import type { Bridge, ProjectView, ToneExample } from "../bridge";
import { messageOf } from "../errors";
import { cardAsHeld, NO_TONE_KEPT, TONE_BUSY, TONE_CANCELLED, toneAccepted, toneCard, toneShownWords, type ToneCard, type ToneChoices } from "../model/tone";
import type { ToneOperation } from "../model/tools";
import type { FileWork } from "./useFileWork";
import type { SetNotice } from "./setNotice";

export const MEASURING = "Measuring example";
const TONE_NOT_ACCEPTED = "Could not set the tone";

export const measuringWords = (index: number, count: number): string => `${MEASURING} ${index + 1} of ${count}…`;


export interface ToneShell {
  readonly bridge: Pick<Bridge, "pickExamples" | "measureToneExample" | "toneReading" | "forgetToneExamples" | "acceptTone">;
  readonly fileWork: Pick<FileWork, "withFile" | "claimingFileWork">;
  readonly wholeNow: () => ProjectView | null;
  readonly showChangeMadeElsewhere: (project: ProjectView) => void;
  readonly setNotice: SetNotice;
  readonly projectsOpened: number;
}

export function useTone({ bridge, fileWork, wholeNow, showChangeMadeElsewhere, setNotice, projectsOpened }: ToneShell) {
  const [shown, setShown] = useState<{ readonly card: ToneCard; readonly serial: number } | null>(null);
  const cardsShown = useRef(0);
  const card = shown?.card ?? null;
  const setCard = useCallback((next: ToneCard | null) => {
    if (next !== null) cardsShown.current += 1;
    setShown(next === null ? null : { card: next, serial: cardsShown.current });
  }, []);

  const measured = useCallback(async (): Promise<ToneCard | null> => {
    setShown(null);
    const picked = await bridge.pickExamples();
    if (picked === null) return null;
    const examples: ToneExample[] = [];
    try {
      for (let index = 0; index < picked.names.length; index += 1) {
        setNotice(measuringWords(index, picked.names.length));
        examples.push(await bridge.measureToneExample(picked.pick, index));
      }
      return toneCard(await bridge.toneReading(examples), examples, picked.names);
    } catch (error) {
      await bridge.forgetToneExamples().catch((forgetting) => console.error("could not forget the examples picked:", forgetting));
      throw error;
    } finally {
      setNotice(clearedIfStartsWith(MEASURING));
    }
  }, [bridge, setNotice]);

  const startByHand = useCallback(
    () =>
      fileWork.withFile(async () => {
        const shown = await measured();
        if (shown !== null) setCard(shown);
      }),
    [fileWork, measured, setCard],
  );

  const forClaude = useCallback(
    async (operation: ToneOperation): Promise<string> => {
      if (operation === "again") {
        const kept = wholeNow()?.tone ?? null;
        if (kept === null) throw new Error(NO_TONE_KEPT);
        const whole = wholeNow();
        const shown = cardAsHeld(toneCard(kept.reading, kept.examples, []), { tempoBpm: whole?.tempoBpm ?? 0, key: whole?.key ?? null, swing: kept.swing });
        setCard(shown);
        return toneShownWords(shown);
      }
      return fileWork.claimingFileWork(
        async () => TONE_BUSY,
        async () => {
          const shown = await measured();
          if (shown === null) return TONE_CANCELLED;
          setCard(shown);
          return toneShownWords(shown);
        },
      );
    },
    [fileWork, measured, wholeNow, setCard],
  );

  const [accepting, setAccepting] = useState(false);
  const acceptingNow = useRef(false);
  const accept = useCallback(
    async (choices: ToneChoices) => {
      if (shown === null || acceptingNow.current) return;
      acceptingNow.current = true;
      setAccepting(true);
      try {
        const result = await bridge.acceptTone(toneAccepted(shown.card, choices));
        setShown((now) => (now?.serial === shown.serial ? null : now));
        setNotice(clearedIfStartsWith(TONE_NOT_ACCEPTED));
        showChangeMadeElsewhere(result.project);
      } catch (error) {
        setNotice(`${TONE_NOT_ACCEPTED}: ${messageOf(error)}`);
      } finally {
        acceptingNow.current = false;
        setAccepting(false);
      }
    },
    [bridge, shown, setNotice, showChangeMadeElsewhere],
  );

  const dismiss = useCallback(() => {
    setCard(null);
    bridge.forgetToneExamples().catch((error) => console.error("could not forget the examples picked:", error));
  }, [bridge, setCard]);

  const cardOpen = useRef(false);
  cardOpen.current = shown !== null;
  useEffect(() => {
    if (!cardOpen.current) return;
    setShown(null);
    bridge.forgetToneExamples().catch((error) => console.error("could not forget the examples picked:", error));
  }, [bridge, projectsOpened]);

  return { card, serial: shown?.serial ?? 0, accepting, startByHand, forClaude, accept, dismiss };
}
