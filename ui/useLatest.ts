import { useRef, type RefObject } from "react";

type Calls<T> = { [Name in keyof T]: (...args: never[]) => unknown };

export function useLatest<T>(value: T): RefObject<T> {
  const latest = useRef(value);
  latest.current = value;
  return latest;
}

export function callsThrough<T extends Calls<T>>(latest: RefObject<T>): T {
  const names = Object.keys(latest.current) as (keyof T)[];
  return Object.fromEntries(names.map((name) => [name, (...args: never[]) => latest.current[name](...args)])) as T;
}
