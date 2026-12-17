type Plain = Record<string, unknown>;

const isPlain = (value: unknown): value is Plain => typeof value === "object" && value !== null && Object.getPrototypeOf(value) === Object.prototype;

const sameItems = (before: readonly unknown[], after: readonly unknown[]) => before.length === after.length && after.every((item, index) => item === before[index]);

function sharedArray(before: readonly unknown[], after: readonly unknown[]): readonly unknown[] {
  const shared = after.map((item, index) => sharedWhereEqual(before[index], item));
  return sameItems(before, shared) ? before : shared;
}

const sameKeys = (before: Plain, after: Plain) => {
  const keys = Object.keys(after);
  return keys.length === Object.keys(before).length && keys.every((key) => Object.hasOwn(before, key));
};

function sharedPlain(before: Plain, after: Plain): Plain {
  const shared = Object.fromEntries(Object.entries(after).map(([key, value]) => [key, sharedWhereEqual(before[key], value)]));
  return sameKeys(before, after) && Object.keys(shared).every((key) => shared[key] === before[key]) ? before : shared;
}

export function sharedWhereEqual<T>(before: unknown, after: T): T {
  if (Object.is(before, after)) return after;
  if (Array.isArray(before) && Array.isArray(after)) return sharedArray(before, after) as T;
  if (isPlain(before) && isPlain(after)) return sharedPlain(before, after) as T;
  return after;
}
