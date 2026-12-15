import { useCallback, useRef, useState } from "react";

import { whenStopped } from "../model/chat";
import { answersForModel, askedCard, isFinished, withAnswer, withMessageInstead, withStop, type Answer, type Question, type QuestionCard } from "../model/questions";

interface Waiting {
  place: number;
  answered: (result: string) => void;
}

export interface QuestionCards {
  asked: readonly QuestionCard[];
  waiting: boolean;
  ask(questions: readonly Question[], signal?: AbortSignal): Promise<string>;
  answer(answer: Answer): void;
  answerWithMessage(text: string): void;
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
    (change: (card: QuestionCard) => QuestionCard) => {
      const now = waiting.current;
      if (!now) return;
      const card = change(askedNow.current[now.place]);
      show(replaced(askedNow.current, now.place, card));
      if (!isFinished(card)) return;
      waiting.current = null;
      now.answered(answersForModel(card));
    },
    [show],
  );

  const ask = useCallback(
    (questions: readonly Question[], signal?: AbortSignal) =>
      new Promise<string>((answered) => {
        waiting.current = { place: askedNow.current.length, answered };
        show([...askedNow.current, askedCard(questions)]);
        if (signal) void whenStopped(signal).then(() => settle(withStop));
      }),
    [settle, show],
  );

  const unclaimed = useCallback(() => [...askedNow.current], []);

  return {
    asked,
    waiting: asked.some((card) => !isFinished(card)),
    ask,
    answer: (answer) => settle((card) => withAnswer(card, answer)),
    answerWithMessage: (text) => settle((card) => withMessageInstead(card, text)),
    unclaimed,
    leave: show,
  };
}
