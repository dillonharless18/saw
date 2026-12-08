import { useCallback, useState } from "react";

export function useQuestion() {
  const [answer, setAnswer] = useState<((yes: boolean) => void) | null>(null);
  const ask = useCallback(
    () =>
      new Promise<boolean>((answered) =>
        setAnswer(() => (yes: boolean) => {
          setAnswer(null);
          answered(yes);
        }),
      ),
    [],
  );
  return { answer, ask };
}
