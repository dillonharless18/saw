export interface CountingReads {
  watch: <T extends object>(value: T) => T;
  reads: () => number;
}

export function countingReads(): CountingReads {
  let reads = 0;
  const counting: ProxyHandler<object> = {
    get(target, key, receiver) {
      reads += 1;
      return Reflect.get(target, key, receiver);
    },
  };
  return {
    watch: (value) => new Proxy(value, counting) as typeof value,
    reads: () => reads,
  };
}
