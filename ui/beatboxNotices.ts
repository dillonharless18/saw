import type { HitsCounted } from "./bridge";

export function unclearHitsLine(unclear: number): string | null {
  if (unclear <= 0) return null;
  if (unclear === 1) return "1 hit didn't clearly match a sound: it went on the nearest pad";
  return `${unclear} hits didn't clearly match a sound: they went on the nearest pad`;
}

export function afterTheTake(leftOut: string, beatbox: HitsCounted | null): string | null {
  const said = [leftOut, beatbox && unclearHitsLine(beatbox.unclear)].filter((line): line is string => Boolean(line));
  return said.length === 0 ? null : said.join(" ");
}
