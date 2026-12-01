import { useCallback, useState } from "react";

export function useDiscardQuestion() {
  const [discardAnswer, setDiscardAnswer] = useState<((discard: boolean) => void) | null>(null);
  const askToDiscard = useCallback(
    () =>
      new Promise<boolean>((answer) =>
        setDiscardAnswer(() => (discard: boolean) => {
          setDiscardAnswer(null);
          answer(discard);
        }),
      ),
    [],
  );
  return { discardAnswer, askToDiscard };
}
