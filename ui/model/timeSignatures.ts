import OFFERED from "../../crates/saw-core/src/time_signatures.json";
import type { TimeSignature } from "../bridge";

export const OFFERED_TIME_SIGNATURES: readonly string[] = OFFERED;

export const timeSignatureText = ({ numerator, denominator }: TimeSignature): string => `${numerator}/${denominator}`;

export function timeSignatureOf(text: string): TimeSignature {
  const [numerator, denominator] = text.split("/").map(Number);
  return { numerator, denominator };
}

export const timeSignaturesFor = (current: TimeSignature): readonly string[] => {
  const shown = timeSignatureText(current);
  return OFFERED_TIME_SIGNATURES.includes(shown) ? OFFERED_TIME_SIGNATURES : [...OFFERED_TIME_SIGNATURES, shown];
};
