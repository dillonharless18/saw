export function snapDown(tick: number, grid: number): number {
  return Math.floor(tick / grid) * grid;
}

export function snapUp(tick: number, grid: number): number {
  return Math.ceil(tick / grid) * grid;
}

export function snapNearest(tick: number, grid: number): number {
  return Math.round(tick / grid) * grid;
}
