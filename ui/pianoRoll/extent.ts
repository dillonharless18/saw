export function lowest(values: readonly number[]): number {
  let low = Infinity;
  for (const value of values) if (value < low) low = value;
  return low;
}

export function highest(values: readonly number[]): number {
  let high = -Infinity;
  for (const value of values) if (value > high) high = value;
  return high;
}

export function clamp(value: number, low: number, high: number): number {
  return Math.min(Math.max(value, low), high);
}
