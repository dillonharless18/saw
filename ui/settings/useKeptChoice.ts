import { useEffect, useState } from "react";

import { messageOf } from "../errors";

export interface KeptChoice<T> {
  read(): Promise<T>;
  write(choice: T): Promise<void>;
}

export function useKeptChoice<T>(kept: KeptChoice<T>) {
  const [choice, setChoice] = useState<T | null>(null);
  const [failed, setFailed] = useState<string | null>(null);

  useEffect(() => {
    kept.read().then(setChoice, (why: unknown) => setFailed(messageOf(why)));
  }, [kept]);

  const pick = (before: T, picked: T) => {
    setChoice(picked);
    kept.write(picked).then(
      () => setFailed(null),
      (why: unknown) => {
        setFailed(messageOf(why));
        setChoice(before);
      },
    );
  };

  return { choice, failed, pick };
}
