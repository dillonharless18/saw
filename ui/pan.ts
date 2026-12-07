export const PAN_CENTRE = 0;
export const HARD_SIDE = 100;

export function panInWords(towardsTheRight: number): string {
  if (towardsTheRight === PAN_CENTRE) return "C";
  return towardsTheRight < PAN_CENTRE ? `L${-towardsTheRight}` : `R${towardsTheRight}`;
}
