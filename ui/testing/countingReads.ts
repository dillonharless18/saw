export interface CountingReads {
  watch: <T extends object>(value: T) => T;
  reads: () => number;
}

export function countingReads(): CountingReads {
  let count = 0;
  const watch = <T extends object>(value: T): T =>
    new Proxy<T>(value, {
      get(target, key, receiver) {
        count += 1;
        return Reflect.get(target, key, receiver);
      },
    });
  return { watch, reads: () => count };
}
