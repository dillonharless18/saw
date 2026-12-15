import { useCallback, useRef, useState } from "react";

import { whenStopped } from "../model/chat";
import { answersForModel, askedCard, isFinished, withAnswer, withMessageInstead, withNoAnswer, withStop, type Answer, type Question, type QuestionCard } from "../model/questions";

interface Waiting {
  place: number;
  answered: (result: string) => void;
}

export interface QuestionCards {
  asked: readonly QuestionCard[];
  waiting: boolean;
  ask(questions: readonly Question[], signal?: AbortSignal): Promise<string>;
  answer(answer: Answer): void;
  answerWithMessage(text: string): boolean;
  passOver(): void;
  unclaimed(): QuestionCard[];
  leave(cards: readonly QuestionCard[]): void;
}

const replaced = (cards: readonly QuestionCard[], place: number, card: QuestionCard) => cards.map((each, at) => (at === place ? card : each));

export function useQuestionCards(): QuestionCards {
  const [asked, setAsked] = useState<readonly QuestionCard[]>([]);
  const askedNow = useRef<readonly QuestionCard[]>([]);
  const waiting = useRef<Waiting | null>(null);

  const show = useCallback((cards: readonly QuestionCard[]) => {
    askedNow.current = cards;
    setAsked(cards);
  }, []);

  const settle = useCallback(
    (mine: Waiting, change: (card: QuestionCard) => QuestionCard): boolean => {
      if (waiting.current !== mine) return false;
      const shown = askedNow.current[mine.place];
      const card = shown ? change(shown) : withStop(askedCard([]));
      if (shown) show(replaced(askedNow.current, mine.place, card));
      if (isFinished(card)) {
        waiting.current = null;
        mine.answered(answersForModel(card));
      }
      return true;
    },
    [show],
  );

  const settleWaiting = (change: (card: QuestionCard) => QuestionCard) => (waiting.current ? settle(waiting.current, change) : false);

  const ask = useCallback(
    (questions: readonly Question[], signal?: AbortSignal) =>
      new Promise<string>((answered) => {
        const mine: Waiting = { place: askedNow.current.length, answered };
        waiting.current = mine;
        show([...askedNow.current, askedCard(questions)]);
        if (signal) void whenStopped(signal).then(() => settle(mine, withStop));
      }),
    [settle, show],
  );

  const unclaimed = useCallback(() => [...askedNow.current], []);

  return {
    asked,
    waiting: asked.some((card) => !isFinished(card)),
    ask,
    answer: (answer) => void settleWaiting((card) => withAnswer(card, answer)),
    answerWithMessage: (text) => settleWaiting((card) => withMessageInstead(card, text)),
    passOver: () => void settleWaiting(withNoAnswer),
    unclaimed,
    leave: show,
  };
}
