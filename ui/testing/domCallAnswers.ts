import { vi } from "vitest";

type DomCall = (this: unknown, ...given: unknown[]) => unknown;
type CallsOf<Owner> = { [Name in keyof Owner]: Owner[Name] extends (...given: never[]) => unknown ? Name : never }[keyof Owner] & string;

export function answersWithAPromise<Owner extends object>(owner: Owner, call: CallsOf<Owner>) {
  const asBefore = owner[call] as DomCall;
  return vi.spyOn(owner as Record<string, DomCall>, call).mockImplementation(function callThenPromise(this: unknown, ...given) {
    asBefore.apply(this, given);
    return Promise.resolve();
  });
}
