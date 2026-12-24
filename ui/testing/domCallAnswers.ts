import { vi } from "vitest";

type DomCall = (this: unknown, ...given: unknown[]) => unknown;

export function answersWithAPromise<Owner extends object>(owner: Owner, call: keyof Owner & string) {
  const asBefore = owner[call] as DomCall;
  return vi.spyOn(owner as Record<string, DomCall>, call).mockImplementation(function callThenPromise(this: unknown, ...given) {
    asBefore.apply(this, given);
    return Promise.resolve();
  });
}
