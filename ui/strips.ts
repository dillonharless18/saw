import type { EffectStrip } from "./bridge";

const stripKey = (strip: EffectStrip): string => {
  if (strip.strip === "track") return `track ${strip.track}`;
  if (strip.strip === "bus") return `bus ${strip.bus}`;
  return "master";
};

export const sameStrip = (one: EffectStrip, other: EffectStrip): boolean => stripKey(one) === stripKey(other);
