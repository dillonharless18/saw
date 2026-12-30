import type { CSSProperties } from "react";

import type { SectionKind } from "../bridge";
import { WORDS_RATIO, type ContrastRule, type Paint, type Stack } from "../themeContrast";

export const SECTION_FILL = 0.26;
export const SECTION_GROUND = "--surface";

const solid = (token: string): Paint => ({ token });
const half = (token: string): Paint => ({ token, strength: 0.5 });

export const SECTION_COLOURS: Record<SectionKind, readonly [Paint] | readonly [Paint, Paint]> = {
  intro: [solid("--track-teal")],
  verse: [solid("--track-blue")],
  preChorus: [solid("--track-blue"), half("--track-purple")],
  chorus: [solid("--track-orange")],
  bridge: [solid("--track-purple")],
  break: [solid("--track-yellow")],
  tag: [solid("--track-orange"), half("--track-yellow")],
  outro: [solid("--track-teal"), half("--text-muted")],
  other: [solid("--text-muted")],
};

export const SECTION_KINDS = Object.keys(SECTION_COLOURS) as SectionKind[];

const percent = (strength: number) => `${Math.round(strength * 1000) / 10}%`;

export function colourCss(paints: readonly Paint[]): string {
  const [bottom, ...above] = paints;
  return above.reduce((under, { token, strength = 1 }) => `color-mix(in srgb, var(${token}) ${percent(strength)}, ${under})`, `var(${bottom.token})`);
}

export function laidAt(paints: readonly [Paint] | readonly [Paint, Paint], strength: number): Stack {
  const [bottom, top] = paints;
  if (!top) return [{ token: bottom.token, strength }];
  const share = top.strength ?? 1;
  const topLaid = strength * share;
  return [
    { token: bottom.token, strength: (strength * (1 - share)) / (1 - topLaid) },
    { token: top.token, strength: topLaid },
  ];
}

export const sectionColourStyle = (kind: SectionKind) => ({ "--section-colour": colourCss(SECTION_COLOURS[kind]) }) as CSSProperties;

export const SECTION_NAME_RULES: readonly ContrastRule[] = SECTION_KINDS.map((kind) => ({
  what: `a section's name on the fill of ${kind}`,
  ink: [{ token: "--text" }],
  grounds: [[{ token: SECTION_GROUND }, ...laidAt(SECTION_COLOURS[kind], SECTION_FILL)]],
  atLeast: WORDS_RATIO,
}));
