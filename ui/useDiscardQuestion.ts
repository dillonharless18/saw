import { useQuestion } from "./useQuestion";

export function useDiscardQuestion() {
  const { answer, ask } = useQuestion();
  return { discardAnswer: answer, askToDiscard: ask };
}
